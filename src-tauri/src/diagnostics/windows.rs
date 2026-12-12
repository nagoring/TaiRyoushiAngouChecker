#[cfg(windows)]
pub fn system() -> crate::models::System {
    use crate::{models::System, security::powershell};
    let value = powershell(r#"$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[Text.Encoding]::UTF8; $v=Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'; $p=New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent()); @{version=$v.DisplayVersion;build="$($v.CurrentBuild).$($v.UBR)";admin=$p.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)} | ConvertTo-Json -Compress"#).ok().filter(|o| o.success).and_then(|o| serde_json::from_str::<serde_json::Value>(&o.stdout).ok());
    System {
        os: "Windows".into(),
        version: value
            .as_ref()
            .and_then(|v| v["version"].as_str())
            .unwrap_or("取得失敗")
            .into(),
        build: value
            .as_ref()
            .and_then(|v| v["build"].as_str())
            .unwrap_or("取得失敗")
            .into(),
        arch: std::env::var("PROCESSOR_ARCHITEW6432")
            .or_else(|_| std::env::var("PROCESSOR_ARCHITECTURE"))
            .unwrap_or_else(|_| std::env::consts::ARCH.into()),
        administrator: value
            .as_ref()
            .and_then(|v| v["admin"].as_bool())
            .map(|a| if a { "昇格あり" } else { "昇格なし" })
            .unwrap_or("判定不能")
            .into(),
    }
}
