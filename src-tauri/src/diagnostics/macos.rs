#[cfg(target_os = "macos")]
pub fn system() -> crate::models::System {
    use crate::security::run;
    let read = |arg| {
        run("/usr/bin/sw_vers", &[arg], 3, false)
            .ok()
            .filter(|o| o.success)
            .map(|o| o.stdout.trim().to_owned())
            .unwrap_or_else(|| "取得失敗".into())
    };
    crate::models::System {
        os: "macOS".into(),
        version: read("-productVersion"),
        build: read("-buildVersion"),
        arch: if run("/usr/sbin/sysctl", &["-n", "hw.optional.arm64"], 3, false)
            .ok()
            .is_some_and(|o| o.success && o.stdout.trim() == "1")
        {
            "arm64".into()
        } else {
            std::env::consts::ARCH.into()
        },
        administrator: "不要（読み取り専用）".into(),
    }
}
