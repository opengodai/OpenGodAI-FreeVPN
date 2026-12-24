use crate::i18n::tr;
use crate::rpc;
use ai_free_vpn_model::{Snapshot, VirtualProfile};
use leptos::prelude::*;
use serde_json::{Value, json};
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn VirtualPane(snapshot: RwSignal<Snapshot>, error: RwSignal<String>) -> impl IntoView {
    let profile = RwSignal::new(VirtualProfile::default());
    let saved = RwSignal::new(VirtualProfile::default());
    crate::navigation::track_draft("virtual", move || {
        serde_json::to_value(profile.get()).ok() != serde_json::to_value(saved.get()).ok()
    });
    let busy = RwSignal::new(false);
    let message = RwSignal::new(String::new());
    spawn_local(async move {
        match rpc::<VirtualProfile>("get_virtual_profile", json!({})).await {
            Ok(v) => {
                saved.set(v.clone());
                profile.set(v);
            }
            Err(e) => error.set(e),
        }
    });
    let save = move |_| {
        busy.set(true);
        error.set(String::new());
        message.set(String::new());
        spawn_local(async move {
            match rpc::<VirtualProfile>(
                "save_virtual_profile",
                json!({"profile":profile.get_untracked()}),
            )
            .await
            {
                Ok(v) => {
                    saved.set(v.clone());
                    profile.set(v);
                    message.set(tr("虚拟设备配置已保存，重新启动虚拟会话后生效").into())
                }
                Err(e) => error.set(e),
            }
            busy.set(false);
        });
    };
    let cities = crate::globe::cities();
    let use_city = move |_| {
        let s = snapshot.get_untracked();
        let exit = s.final_exit.as_ref().filter(|exit| exit.behind);
        let seen = exit.map(|exit| &exit.id).or(s.selected_id.as_ref());
        let chosen = cities.map(|cities| cities.get_untracked());
        let node = s.profiles.iter().find(|p| Some(&p.id) == seen);
        let place = node.and_then(|p| crate::globe::place(p, &chosen.unwrap_or_default()));
        let Some((latitude, longitude, zone)) = place else {
            error.set("无法识别此节点的城市，请手动填写位置和时区".into());
            return;
        };
        error.set(String::new());
        profile.update(|v| {
            (v.latitude, v.longitude) = (latitude, longitude);
            v.timezone = zone.into();
            v.location_enabled = true;
        });
    };
    let command = move |cmd: &'static str, args: Value| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(String::new());
        message.set(String::new());
        spawn_local(async move {
            match rpc::<String>(cmd, args).await {
                Ok(v) => message.set(v),
                Err(e) => error.set(e),
            }
            busy.set(false);
        });
    };
    view! {<section class="feature-pane"><details class="page-help"><summary>{move || tr("功能说明")}</summary><p>{move || tr("配置应用启动的独立浏览器会话：设备型号、系统标识、浏览器标识、屏幕、语言、时区和定位。")}</p></details>
      <details class="disclosure"><summary>{move || tr("设备与系统")}</summary><div class="form-grid"><label>{move || tr("设备预设")}<select on:change=move|e|{let value=event_target_value(&e);profile.update(|p|match value.as_str(){"iphone"=>{p.device="mobile".into();p.model="iPhone".into();p.os="ios".into();p.os_version="27.0".into();p.browser_identity="safari".into();p.width=390;p.height=844;p.scale=3.},"android"=>{p.device="mobile".into();p.model="Pixel".into();p.os="android".into();p.os_version="17".into();p.browser_identity="chrome".into();p.width=412;p.height=915;p.scale=2.625;},"windows"=>{p.device="desktop".into();p.model="Desktop".into();p.os="windows".into();p.os_version="10.0".into();p.browser_identity="chrome".into();p.width=1920;p.height=1080;p.scale=1.},_=>{p.device="desktop".into();p.model="Desktop".into();p.os="macos".into();p.os_version="26.0".into();p.browser_identity="chrome".into();p.width=1440;p.height=900;p.scale=2.}})}><option value="macos">{move || tr("Mac 桌面")}</option><option value="windows">{move || tr("Windows 桌面")}</option><option value="iphone">"iPhone"</option><option value="android">{move || tr("Android 手机")}</option></select></label><label>{move || tr("设备型号声明")}<input prop:value=move||profile.get().model on:input=move|e|profile.update(|p|p.model=event_target_value(&e))/></label><label>{move || tr("操作系统标识")}<select prop:value=move||profile.get().os on:change=move|e|profile.update(|p|p.os=event_target_value(&e))><option value="macos">"macOS"</option><option value="windows">"Windows"</option><option value="linux">"Linux"</option><option value="android">"Android"</option><option value="ios">"iOS"</option></select></label><label>{move || tr("系统版本声明")}<input prop:value=move||profile.get().os_version on:input=move|e|profile.update(|p|p.os_version=event_target_value(&e))/></label><label>{move || tr("浏览器标识 / UA")}<select prop:value=move||profile.get().browser_identity on:change=move|e|profile.update(|p|p.browser_identity=event_target_value(&e))><option value="chrome">"Chrome"</option><option value="safari">"Safari"</option><option value="firefox">"Firefox"</option></select></label><label>{move || tr("设备类型")}<select prop:value=move||profile.get().device on:change=move|e|profile.update(|p|p.device=event_target_value(&e))><option value="desktop">{move || tr("桌面")}</option><option value="mobile">{move || tr("移动设备")}</option></select></label></div><p class="field-help">{move || tr("会话使用本机 Chromium 引擎。系统与浏览器选项只改变会话声明，不安装虚拟操作系统，也不更改设备硬件。")}</p></details>
      <details class="disclosure"><summary>{move || tr("屏幕与区域")}</summary><div class="form-grid"><label>{move || tr("屏幕宽度")}<input type="number" prop:value=move||profile.get().width on:input=move|e|if let Ok(v)=event_target_value(&e).parse(){profile.update(|p|p.width=v)}/></label><label>{move || tr("屏幕高度")}<input type="number" prop:value=move||profile.get().height on:input=move|e|if let Ok(v)=event_target_value(&e).parse(){profile.update(|p|p.height=v)}/></label><label>{move || tr("像素倍率")}<input type="number" step="0.1" prop:value=move||profile.get().scale on:input=move|e|if let Ok(v)=event_target_value(&e).parse(){profile.update(|p|p.scale=v)}/></label><label>{move || tr("浏览器语言")}<input placeholder="en-US / zh-CN" prop:value=move||profile.get().locale on:input=move|e|profile.update(|p|p.locale=event_target_value(&e))/></label><label>{move || tr("时区 / IANA")}<input prop:value=move||profile.get().timezone on:input=move|e|profile.update(|p|p.timezone=event_target_value(&e))/></label></div></details>
      <details class="disclosure"><summary>{move || tr("虚拟位置")}</summary><label class="check-row"><input type="checkbox" prop:checked=move||profile.get().location_enabled on:change=move|e|profile.update(|p|p.location_enabled=event_target_checked(&e))/><span>{move || tr("启用浏览器定位覆盖")}</span></label><div class="form-grid"><label>{move || tr("纬度")}<input type="number" step="0.0001" prop:value=move||profile.get().latitude on:input=move|e|if let Ok(v)=event_target_value(&e).parse(){profile.update(|p|p.latitude=v)}/></label><label>{move || tr("经度")}<input type="number" step="0.0001" prop:value=move||profile.get().longitude on:input=move|e|if let Ok(v)=event_target_value(&e).parse(){profile.update(|p|p.longitude=v)}/></label></div><button class="secondary-button" on:click=use_city>{move || tr("使用出口节点城市位置")}</button><p class="field-help">{move || tr("位置覆盖作用于浏览器 Geolocation。公网 IP 位置由当前出口节点决定，可在网络诊断中核对。")}</p></details>
      <Show when=move || profile.get()!=saved.get()><p class="field-help">{move || tr("请先保存修改，再启动浏览器。")}</p></Show><div class="card-actions browser-actions"><Show when=move || profile.get()!=saved.get()><button class="primary-button" disabled=move||busy.get() on:click=save>{move || tr("保存虚拟配置")}</button></Show><Show when=move || profile.get()==saved.get()><button class="primary-button" disabled=move||busy.get() on:click=move |_|command("launch_virtual_browser",json!({}))>{move || tr("启动虚拟浏览器")}</button></Show><details class="session-actions"><summary>{move || tr("会话管理")}</summary><button class="danger-button" disabled=move||busy.get() on:click=move |_|command("close_virtual_browser",json!({}))>{move || tr("关闭虚拟会话")}</button></details></div><Show when=move||!message.get().is_empty()><p class="success-message">{move||crate::i18n::status(&message.get())}</p></Show>
    </section>}
}
