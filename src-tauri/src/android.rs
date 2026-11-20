//! Android native bridge. Background statistics use a private lifecycle journal, never an Activity.
use serde_json::{Value, json};
use std::sync::{
    OnceLock,
    atomic::{AtomicBool, Ordering},
};
use tauri_plugin_vpn::VpnExt;
static APP: OnceLock<tauri::AppHandle> = OnceLock::new();
static FOREGROUND: AtomicBool = AtomicBool::new(true);
pub fn initialize(app: tauri::AppHandle) -> Result<(), std::io::Error> {
    // Tao owns these JVM/application global references for the process lifetime.
    // Initialize Android's system trust verifier before any background HTTP task.
    let context = ndk_context::android_context();
    let vm = unsafe { jni::JavaVM::from_raw(context.vm().cast()) };
    vm.attach_current_thread(|env| {
        let application = unsafe { jni::objects::JObject::from_raw(env, context.context().cast()) };
        rustls_platform_verifier::android::init_with_env(env, application)
    })
    .map_err(|_| std::io::Error::other("Android certificate verifier initialization failed"))?;
    let _ = APP.set(app);
    Ok(())
}
pub fn set_active(active: bool) {
    FOREGROUND.store(active, Ordering::Release);
}
pub fn active() -> bool {
    FOREGROUND.load(Ordering::Acquire)
}
/// Blocking workers only. If Android destroys an Activity during a request, fail with a deadline.
pub fn call(command: &str, payload: Value) -> Result<Value, String> {
    let app = APP.get().ok_or("Android 引擎尚未就绪")?;
    tauri::async_runtime::block_on(async {
        tokio::time::timeout(
            std::time::Duration::from_secs(15),
            app.vpn().handle().run_mobile_plugin_async(command, payload),
        )
        .await
        .map_err(|_| "Android 系统操作超时，请重新打开应用")?
        .map_err(|_| "Android 系统操作未完成".into())
    })
}
pub fn validate(config: &Value) -> Result<(), String> {
    call(
        "validateConfig",
        json!({"configJson":serde_json::to_string(config).map_err(|_|"配置生成失败")?}),
    )
    .map_err(|_| "官方 Xray 配置校验未通过，请检查节点、DNS 与路由规则；当前配置未改变")?;
    Ok(())
}

static RESTORING: AtomicBool = AtomicBool::new(false);
/// Tauri's Android runtime does not emit a global resume with zero windows.
/// A tiny host callback claims the newly created Activity and rebuilds only its WebView.
#[unsafe(no_mangle)]
pub extern "system" fn Java_ai_opengod_freevpn_MainActivity_restoreUi(
    _env: *mut std::ffi::c_void,
    _activity: *mut std::ffi::c_void,
) {
    use tauri::Manager;
    set_active(true);
    let Some(app) = APP.get().cloned() else {
        return;
    };
    if !app.webview_windows().is_empty() || RESTORING.swap(true, Ordering::AcqRel) {
        return;
    }
    tauri::async_runtime::spawn_blocking(move || {
        if app.webview_windows().is_empty() {
            if let Some(config) = app.config().app.windows.iter().find(|w| w.label == "main") {
                let result = tauri::WebviewWindowBuilder::from_config(&app, config)
                    .and_then(|builder| builder.build());
                if result.is_err() {
                    eprintln!("Android UI restoration failed");
                }
            }
        }
        RESTORING.store(false, Ordering::Release);
    });
}

/// Keystore-backed configuration keys use the application context directly.
/// Calling an asynchronous mobile plugin here would deadlock synchronous setup.
pub(crate) fn credential_read(account: &str) -> Result<Option<String>, String> {
    credential(account, None)
}
pub(crate) fn credential_write(account: &str, value: &str) -> Result<(), String> {
    credential(account, Some(value)).map(|_| ())
}
fn credential(account: &str, value: Option<&str>) -> Result<Option<String>, String> {
    let context = ndk_context::android_context();
    let vm = unsafe { jni::JavaVM::from_raw(context.vm().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<Option<String>> {
        let result = (|| -> jni::errors::Result<Option<String>> {
            use jni::objects::{JClass, JObject, JString, JValue};
            let application = unsafe { JObject::from_raw(env, context.context().cast()) };
            let loader = env
                .call_method(
                    &application,
                    jni::jni_str!("getClassLoader"),
                    jni::jni_sig!("()Ljava/lang/ClassLoader;"),
                    &[],
                )?
                .l()?;
            let name = env.new_string("ai.freevpn.engine.StorageKey")?;
            let class = env
                .call_method(
                    &loader,
                    jni::jni_str!("loadClass"),
                    jni::jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
                    &[JValue::Object(&name)],
                )?
                .l()?;
            let class = env.cast_local::<JClass>(class)?;
            let account = env.new_string(account)?;
            if let Some(value) = value {
                let value = env.new_string(value)?;
                env.call_static_method(
                    &class,
                    jni::jni_str!("save"),
                    jni::jni_sig!(
                        "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)V"
                    ),
                    &[
                        JValue::Object(&application),
                        JValue::Object(&account),
                        JValue::Object(&value),
                    ],
                )?;
                Ok(None)
            } else {
                let result = env
                    .call_static_method(
                        &class,
                        jni::jni_str!("load"),
                        jni::jni_sig!(
                            "(Landroid/content/Context;Ljava/lang/String;)Ljava/lang/String;"
                        ),
                        &[JValue::Object(&application), JValue::Object(&account)],
                    )?
                    .l()?;
                if result.is_null() {
                    Ok(None)
                } else {
                    let result = env.cast_local::<JString>(result)?;
                    Ok(Some(env.get_string(&result)?.into()))
                }
            }
        })();
        if result.is_err() {
            let _ = env.exception_clear();
        }
        result
    })
    .map_err(|_| "E_STORE_KEY_SERVICE".to_owned())
}
