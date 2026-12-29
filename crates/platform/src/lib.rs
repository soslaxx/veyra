#[cfg(target_os = "android")]
pub mod android;
#[cfg(not(target_os = "android"))]
mod desktop;
pub mod storage;
#[cfg(windows)]
pub mod windows;
#[cfg(not(target_os = "android"))]
pub use desktop::{authorize, awg_path, release};
#[cfg(not(target_os = "android"))]
pub mod system_proxy;
#[cfg(target_os = "android")]
pub use android::awg_path;
pub struct VeyraEngine;
pub struct PlatformCapabilities {
    pub name: &'static str,
    pub vault: &'static str,
    pub tun: &'static str,
    pub process: bool,
    pub kill: bool,
}
pub fn capabilities() -> PlatformCapabilities {
    #[cfg(windows)]
    let info = ("Windows", "Windows DPAPI", "Wintun · UAC");
    #[cfg(target_os = "linux")]
    let info = ("Linux", "Secret Service", "/dev/net/tun · Polkit");
    #[cfg(target_os = "android")]
    let info = ("Android", "Android Keystore", "Android VpnService");
    PlatformCapabilities {
        name: info.0,
        vault: info.1,
        tun: info.2,
        process: !cfg!(target_os = "android"),
        kill: !cfg!(target_os = "android"),
    }
}
