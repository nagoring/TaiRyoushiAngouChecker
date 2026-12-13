pub mod browser;
pub mod ech;
pub mod macos;
pub mod ssh;
pub mod tls;
pub mod windows;
use crate::models::{DesktopReport, Report, System};
pub fn diagnose_desktop() -> DesktopReport {
    DesktopReport {
        system: system(),
        tls: tls::diagnose(),
        browsers: browser::detect(),
    }
}
pub fn diagnose(host: &str) -> Report {
    Report {
        system: system(),
        tls: tls::diagnose(),
        ssh: ssh::diagnose(host),
        browsers: browser::detect(),
    }
}
pub fn system() -> System {
    #[cfg(target_os = "macos")]
    {
        macos::system()
    }
    #[cfg(windows)]
    {
        windows::system()
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        System {
            os: std::env::consts::OS.into(),
            version: "対象外".into(),
            build: String::new(),
            arch: std::env::consts::ARCH.into(),
            administrator: "未取得".into(),
        }
    }
}
