//! Native OS VPN lifecycle for Android and iOS. Desktop engines live in the host.
use tauri::{
    Runtime,
    plugin::{Builder, TauriPlugin},
};

#[cfg(any(target_os = "android", target_os = "ios"))]
use tauri::{Manager, plugin::PluginHandle};

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_vpn);

#[cfg(any(target_os = "android", target_os = "ios"))]
pub struct Vpn<R: Runtime>(PluginHandle<R>);

#[cfg(any(target_os = "android", target_os = "ios"))]
impl<R: Runtime> Vpn<R> {
    pub fn handle(&self) -> &PluginHandle<R> {
        &self.0
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
pub trait VpnExt<R: Runtime> {
    fn vpn(&self) -> &Vpn<R>;
}

#[cfg(any(target_os = "android", target_os = "ios"))]
impl<R: Runtime, T: Manager<R>> VpnExt<R> for T {
    fn vpn(&self) -> &Vpn<R> {
        self.state::<Vpn<R>>().inner()
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("vpn")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            let handle = _api.register_android_plugin("ai.freevpn.engine", "VpnPlugin")?;
            #[cfg(target_os = "ios")]
            let handle = _api.register_ios_plugin(init_plugin_vpn)?;
            #[cfg(any(target_os = "android", target_os = "ios"))]
            _app.manage(Vpn(handle));
            Ok(())
        })
        .build()
}
