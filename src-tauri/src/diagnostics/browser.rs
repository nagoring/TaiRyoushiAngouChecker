use crate::{
    models::{Diagnostic, Finding},
    security,
};
struct Browser {
    id: &'static str,
    name: &'static str,
    mac: &'static str,
    windows: &'static str,
}
const BROWSERS: &[Browser] = &[
    Browser {
        id: "chrome",
        name: "Google Chrome",
        mac: "Google Chrome.app",
        windows: "Google/Chrome/Application/chrome.exe",
    },
    Browser {
        id: "edge",
        name: "Microsoft Edge",
        mac: "Microsoft Edge.app",
        windows: "Microsoft/Edge/Application/msedge.exe",
    },
    Browser {
        id: "firefox",
        name: "Mozilla Firefox",
        mac: "Firefox.app",
        windows: "Mozilla Firefox/firefox.exe",
    },
    Browser {
        id: "safari",
        name: "Safari",
        mac: "Safari.app",
        windows: "",
    },
    Browser {
        id: "brave",
        name: "Brave",
        mac: "Brave Browser.app",
        windows: "BraveSoftware/Brave-Browser/Application/brave.exe",
    },
];
fn location(b: &Browser) -> Option<std::path::PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let _ = b.windows;
        let mut roots = vec![
            std::path::PathBuf::from("/Applications"),
            std::path::PathBuf::from("/System/Applications"),
        ];
        if let Some(home) = std::env::var_os("HOME") {
            roots.push(std::path::PathBuf::from(home).join("Applications"));
        }
        roots
            .into_iter()
            .map(|r| r.join(b.mac))
            .find(|p| p.join("Contents/Info.plist").is_file())
    }
    #[cfg(windows)]
    {
        let _ = b.mac;
        if b.windows.is_empty() {
            return None;
        }
        ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"]
            .iter()
            .filter_map(std::env::var_os)
            .map(|r| std::path::PathBuf::from(r).join(b.windows))
            .find(|p| p.is_file())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (b.mac, b.windows);
        None
    }
}
fn version(path: &std::path::Path) -> String {
    #[cfg(target_os = "macos")]
    {
        security::run(
            "/usr/libexec/PlistBuddy",
            &[
                "-c",
                "Print :CFBundleShortVersionString",
                &path.join("Contents/Info.plist").to_string_lossy(),
            ],
            3,
            false,
        )
        .ok()
        .filter(|o| o.success)
        .map(|o| o.stdout.trim().into())
        .unwrap_or_else(|| "取得不能".into())
    }
    #[cfg(windows)]
    {
        let literal = path.to_string_lossy().replace('\'', "''");
        let script=format!("$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[Text.Encoding]::UTF8; (Get-Item -LiteralPath '{literal}').VersionInfo.ProductVersion | ConvertTo-Json -Compress");
        security::powershell(&script)
            .ok()
            .filter(|o| o.success)
            .and_then(|o| serde_json::from_str::<String>(&o.stdout).ok())
            .unwrap_or_else(|| "取得不能".into())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = path;
        "取得不能".into()
    }
}
pub fn detect() -> Vec<Diagnostic> {
    BROWSERS.iter().filter_map(|b|location(b).map(|p|{
        let mut d=Diagnostic::new(b.id,b.name); d.version=version(&p);
        d.support=Finding::unknown("バージョンだけではPQC対応を断定しません。ブラウザで実通信を確認してください");
        d.configuration=Finding::unknown("プロファイル・組織ポリシーを変更せず、設定状況の自動判定は行いません");
        d.notes.push("このブラウザで開いたCloudflareページのkex行を入力してください。他アプリの結果とは区別します".into()); d
    })).collect()
}
pub fn open(id: &str, consent: bool) -> Result<(), String> {
    if !consent {
        return Err("Cloudflareへの通信に同意してください".into());
    }
    let b = BROWSERS
        .iter()
        .find(|b| b.id == id)
        .ok_or("不明なブラウザです")?;
    let path = location(b).ok_or("ブラウザが見つかりません")?;
    #[cfg(target_os = "macos")]
    let o = security::run(
        "/usr/bin/open",
        &["-a", &path.to_string_lossy(), super::tls::TRACE],
        5,
        false,
    )?;
    #[cfg(windows)]
    let o = {
        let literal = path.to_string_lossy().replace('\'', "''");
        let script=format!("$ErrorActionPreference='Stop'; Start-Process -FilePath '{literal}' -ArgumentList 'https://www.cloudflare.com/cdn-cgi/trace'");
        security::powershell(&script)?
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = path;
        return Err("対象外のOSです".into());
    }
    #[cfg(any(windows, target_os = "macos"))]
    {
        if o.success {
            Ok(())
        } else {
            Err("ブラウザを開けませんでした。手動で診断URLを開いてください".into())
        }
    }
}
