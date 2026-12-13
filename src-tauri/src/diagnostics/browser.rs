use crate::{
    models::{BrowserCheck, Diagnostic, Finding},
    security,
};
#[cfg(any(windows, target_os = "macos"))]
mod remote;
#[cfg(target_os = "macos")]
mod safari;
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
        d.ech=Some(crate::models::Assessment {
            support: Finding::unknown("ECH使用状況不明"),
            configuration: Finding::unknown("普段のプロファイル・DNS・組織ポリシーのECH設定は自動判定しません"),
            connection: Finding::untested(),
        });
        d.notes.push("ECHは接続先名を隠す機能です。耐量子暗号とは独立に判定します。自動確認は専用環境のDNS条件で行い、普段の利用環境を再現しません。Firefoxの専用環境では外部DoH通信を無効化しています。普段の設定は手動確認をご利用ください".into());
        d.configuration=Finding::unknown("プロファイル・組織ポリシーを変更せず、設定状況の自動判定は行いません");
        d.notes.push(if b.id == "safari" {
            "Safariの自動確認には開発者設定の「リモートオートメーションを許可」が必要です。アプリは設定を変更しません。無効な場合は手動確認をご利用ください"
        } else if automatic_supported(b.id) {
            "Cloudflareのチェッカーを使い、このブラウザの一時環境で鍵交換方式とECHをまとめて自動確認します。コピーや入力は不要です"
        } else {
            "手動確認では、このブラウザで開いたCloudflareページのkex行を入力してください。他アプリの結果とは区別します"
        }.into()); d
    })).collect()
}

pub fn automatic_supported(id: &str) -> bool {
    (cfg!(any(windows, target_os = "macos"))
        && matches!(id, "chrome" | "edge" | "brave" | "firefox"))
        || (cfg!(target_os = "macos") && id == "safari")
}

#[derive(Clone, Copy)]
pub(super) enum TraceKind {
    Pqc,
    Ech,
}
impl TraceKind {
    pub(super) fn destination(self) -> &'static str {
        match self {
            Self::Pqc => super::tls::TRACE,
            Self::Ech => super::ech::TRACE,
        }
    }
    #[cfg(any(windows, target_os = "macos"))]
    pub(super) fn resolver_rules(self) -> &'static str {
        match self {
            Self::Pqc => "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE www.cloudflare.com",
            Self::Ech => "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE www.cloudflare.com",
        }
    }
    #[cfg(test)]
    pub(super) fn field(self) -> &'static str {
        match self {
            Self::Pqc => "kex=",
            Self::Ech => "sni=",
        }
    }
    pub(super) fn parse(self, text: &str) -> Finding {
        match self {
            Self::Pqc => super::tls::parse_trace(text),
            Self::Ech => super::ech::parse_trace(text),
        }
    }
}
impl BrowserCheck {
    pub fn parse_trace(text: &str) -> Self {
        Self {
            pqc: super::tls::parse_trace(text),
            ech: super::ech::parse_trace(text),
        }
    }
    pub(super) fn failure(finding: Finding) -> Self {
        Self {
            pqc: finding.clone(),
            ech: finding,
        }
    }
    pub(super) fn context(mut self, description: &str) -> Self {
        for finding in [&mut self.pqc, &mut self.ech] {
            finding.detail = format!("{description}：{}", finding.detail);
        }
        self
    }
}
#[cfg(any(windows, test))]
fn parse_dom_checks(html: &str) -> BrowserCheck {
    BrowserCheck {
        pqc: parse_dom_kind(html, TraceKind::Pqc),
        ech: parse_dom_kind(html, TraceKind::Ech),
    }
}
pub fn parse_dom(html: &str) -> Finding {
    parse_dom_kind(html, TraceKind::Pqc)
}
fn parse_dom_kind(html: &str, kind: TraceKind) -> Finding {
    let unknown =
        || Finding::unknown("チェック結果の形式を読み取れませんでした。手動確認をお試しください");
    if html.trim().is_empty() {
        return Finding::unknown("ブラウザからページの内容が返されませんでした。自動取得の失敗であり、暗号機能の未対応を意味しません。手動確認をお試しください");
    }
    if html.len() > 65536 {
        return Finding::unknown(
            "取得したページが大きすぎるため判定を中止しました。手動確認をお試しください",
        );
    }
    if html.contains("Opening in existing browser session") {
        return Finding::unknown("起動中のブラウザに処理が渡され、診断用環境の結果を取得できませんでした。手動確認をお試しください");
    }
    if let Some(error) = page_load_error(html) {
        return error;
    }
    if html.matches("<pre").count() != 1 {
        return unknown();
    }
    let Some((_, rest)) = html.split_once("<pre") else {
        return unknown();
    };
    let Some((_, rest)) = rest.split_once('>') else {
        return unknown();
    };
    let Some((text, _)) = rest.split_once("</pre>") else {
        return unknown();
    };
    if text.contains(['<', '>']) {
        return unknown();
    }
    let mut result = kind.parse(text);
    result.detail = format!(
        "自動確認（一時環境）：{}。普段のプロファイル・拡張機能は使用していません",
        result.detail
    );
    result
}

// Return only allowlisted codes and fixed descriptions, never raw page/stderr.
fn page_load_error(text: &str) -> Option<Finding> {
    for (code, reason) in [
        (
            "ERR_NAME_NOT_RESOLVED",
            "チェック先の名前解決に失敗しました",
        ),
        (
            "ERR_INTERNET_DISCONNECTED",
            "ブラウザがインターネットに接続できませんでした",
        ),
        (
            "ERR_CONNECTION_TIMED_OUT",
            "チェック先への接続がタイムアウトしました",
        ),
        (
            "ERR_CONNECTION_RESET",
            "チェック先への接続が途中で切断されました",
        ),
        (
            "ERR_CONNECTION_REFUSED",
            "チェック先への接続が拒否されました",
        ),
        ("ERR_EMPTY_RESPONSE", "チェック先から応答がありませんでした"),
        ("ERR_SSL_PROTOCOL_ERROR", "暗号化接続の確立に失敗しました"),
        (
            "ERR_PROXY_CONNECTION_FAILED",
            "ブラウザのプロキシ接続に失敗しました",
        ),
        (
            "ERR_TUNNEL_CONNECTION_FAILED",
            "プロキシ経由の接続に失敗しました",
        ),
        (
            "ERR_CERT_AUTHORITY_INVALID",
            "ブラウザがチェック先の証明書を信頼できませんでした",
        ),
        (
            "ERR_CERT_DATE_INVALID",
            "ブラウザが証明書の有効期間を確認できませんでした",
        ),
        (
            "ERR_BLOCKED_BY_ADMINISTRATOR",
            "管理ポリシーによって接続がブロックされました",
        ),
    ] {
        if text
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .any(|word| word == code)
        {
            return Some(Finding::unknown(format!(
                "{reason}（{code}）。暗号機能の未対応を意味しません。手動確認をお試しください"
            )));
        }
    }
    None
}

#[cfg(any(windows, test))]
fn headless_page_error(stderr: &str) -> Option<Finding> {
    stderr.lines().find_map(|line| {
        let (source, error) = line.split_once("Page load failed:")?;
        if !source.contains("headless_command_handler.cc") {
            return None;
        }
        page_load_error(error)
    })
}

pub fn test(id: &str, consent: bool) -> Result<Finding, String> {
    test_kind(id, consent, TraceKind::Pqc).map(|checks| checks.pqc)
}
pub fn test_ech(id: &str, consent: bool) -> Result<Finding, String> {
    let mut finding = test_kind(id, consent, TraceKind::Ech)?.ech;
    finding.detail = format!("{}（接続先：{}）", finding.detail, super::ech::TRACE);
    Ok(finding)
}
pub fn test_both(id: &str, consent: bool) -> Result<BrowserCheck, String> {
    test_kind(id, consent, TraceKind::Pqc).map(|checks| {
        checks.context(&format!(
            "接続先：{}（同じ応答のkexとsniを判定）",
            super::tls::TRACE
        ))
    })
}
fn test_kind(id: &str, consent: bool, kind: TraceKind) -> Result<BrowserCheck, String> {
    if !consent {
        return Err("Cloudflareへの通信に同意してください".into());
    }
    if !automatic_supported(id) {
        return Err("このブラウザ・OSは自動確認の対象外です。手動確認をご利用ください".into());
    }
    #[cfg(windows)]
    {
        let browser = BROWSERS
            .iter()
            .find(|b| b.id == id)
            .ok_or("不明なブラウザです")?;
        let path = location(browser).ok_or("ブラウザが見つかりません")?;
        if matches!(id, "edge" | "firefox") {
            remote::run(&path, kind.destination(), id == "firefox", true, kind)
        } else {
            run_isolated(&path, kind.destination(), true, kind)
        }
    }
    #[cfg(target_os = "macos")]
    {
        if id == "safari" {
            return safari::run(kind);
        }
        let browser = BROWSERS
            .iter()
            .find(|b| b.id == id)
            .ok_or("不明なブラウザです")?;
        let bundle = location(browser).ok_or("ブラウザが見つかりません")?;
        let executable = match id {
            "chrome" => "Google Chrome",
            "edge" => "Microsoft Edge",
            "brave" => "Brave Browser",
            "firefox" => "firefox",
            _ => return Err("自動確認の対象外です".into()),
        };
        remote::run(
            &bundle.join("Contents/MacOS").join(executable),
            kind.destination(),
            id == "firefox",
            true,
            kind,
        )
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    Err("自動確認は現在WindowsのChrome・Edge・Brave・Firefoxに対応しています".into())
}

#[cfg(windows)]
fn run_isolated(
    path: &std::path::Path,
    destination: &str,
    cloudflare: bool,
    kind: TraceKind,
) -> Result<BrowserCheck, String> {
    let profile = PrivateProfile::create()?;
    let profile_arg = format!("--user-data-dir={}", profile.path.display());
    let output = security::run_browser(
        &path.to_string_lossy(),
        &[
            "--headless",
            "--dump-dom",
            if path
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("msedge.exe"))
            {
                "--inprivate"
            } else {
                "--incognito"
            },
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-background-networking",
            "--disable-component-update",
            "--disable-sync",
            "--disable-extensions",
            "--disable-breakpad",
            "--disable-crash-reporter",
            "--metrics-recording-only",
            "--disable-features=OptimizationHints,MediaRouter",
            if cloudflare {
                kind.resolver_rules()
            } else {
                "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"
            },
            "--timeout=15000",
            &profile_arg,
            destination,
        ],
    );
    profile.cleanup()?;
    let output = output?;
    if output.stdout.trim().is_empty() {
        if let Some(error) = headless_page_error(&output.stderr) {
            return Ok(BrowserCheck::failure(error));
        }
    }
    if !output.success {
        return Err("ブラウザの自動確認に失敗しました。手動確認をお試しください".into());
    }
    let result = parse_dom_checks(&output.stdout);
    Ok(result)
}

/// Offline GUI-parent regression probe; never compiled into release builds.
#[cfg(all(windows, debug_assertions))]
pub fn probe_local_fixture(id: &str) -> Result<Finding, String> {
    if !matches!(id, "chrome" | "edge" | "brave" | "firefox") || !automatic_supported(id) {
        return Err("Unsupported local fixture browser".into());
    }
    let browser = BROWSERS
        .iter()
        .find(|b| b.id == id)
        .ok_or("Unknown browser")?;
    let path = location(browser).ok_or("Browser not installed")?;
    run_isolated(
        &path,
        "data:text/plain,kex=X25519MLKEM768",
        false,
        TraceKind::Pqc,
    )
    .map(|checks| checks.pqc)
}

#[cfg(all(any(windows, target_os = "macos"), any(debug_assertions, test)))]
pub fn probe_local_http(id: &str) -> Result<Finding, String> {
    probe_local_http_kind(id, TraceKind::Pqc)
}
#[cfg(all(any(windows, target_os = "macos"), any(debug_assertions, test)))]
fn probe_local_http_kind(id: &str, kind: TraceKind) -> Result<Finding, String> {
    probe_local_http_trace(
        id,
        kind,
        "ip=192.0.2.1\nkex=X25519MLKEM768\nsni=encrypted\n",
    )
}
#[cfg(all(any(windows, target_os = "macos"), any(debug_assertions, test)))]
fn probe_local_http_trace(
    id: &str,
    kind: TraceKind,
    trace: &'static str,
) -> Result<Finding, String> {
    let checks = probe_local_http_checks(id, trace)?;
    Ok(match kind {
        TraceKind::Pqc => checks.pqc,
        TraceKind::Ech => checks.ech,
    })
}
#[cfg(all(any(windows, target_os = "macos"), any(debug_assertions, test)))]
fn probe_local_http_checks(id: &str, trace: &'static str) -> Result<BrowserCheck, String> {
    let kind = TraceKind::Pqc;
    use std::io::{Read, Write};
    if !matches!(id, "chrome" | "edge" | "brave" | "firefox") || !automatic_supported(id) {
        return Err("Unsupported local fixture browser".into());
    }
    let browser = BROWSERS
        .iter()
        .find(|b| b.id == id)
        .ok_or("Unknown browser")?;
    let path = location(browser).ok_or("Browser not installed")?;
    #[cfg(target_os = "macos")]
    let path = path.join("Contents/MacOS").join(match id {
        "chrome" => "Google Chrome",
        "edge" => "Microsoft Edge",
        "brave" => "Brave Browser",
        _ => "firefox",
    });
    let listener =
        std::net::TcpListener::bind(("127.0.0.1", 0)).map_err(|_| "Fixture bind failed")?;
    let port = listener
        .local_addr()
        .map_err(|_| "Fixture address failed")?
        .port();
    listener
        .set_nonblocking(true)
        .map_err(|_| "Fixture setup failed")?;
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let server_stop = stop.clone();
    let server = std::thread::spawn(move || {
        let start = std::time::Instant::now();
        // The browser may need its full startup deadline before navigation.
        while !server_stop.load(std::sync::atomic::Ordering::Relaxed)
            && start.elapsed() < std::time::Duration::from_secs(40)
        {
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                let mut request = [0; 4096];
                let count = stream.read(&mut request).unwrap_or(0);
                if !request[..count].starts_with(b"GET /trace ") {
                    continue;
                }
                std::thread::sleep(std::time::Duration::from_millis(800));
                let body = trace;
                let response = format!("HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                return stream.write_all(response.as_bytes()).is_ok();
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        false
    });
    let destination = format!("http://127.0.0.1:{port}/trace");
    #[cfg(windows)]
    let result = if matches!(id, "edge" | "firefox") {
        remote::run(&path, &destination, id == "firefox", false, kind)
    } else {
        run_isolated(&path, &destination, false, kind)
    };
    #[cfg(target_os = "macos")]
    let result = remote::run(&path, &destination, id == "firefox", false, kind);
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let served = server.join().map_err(|_| "Fixture worker failed")?;
    let mut result = result?;
    for finding in [&mut result.pqc, &mut result.ech] {
        finding.detail.push_str(if served {
            "; localFixtureServed=true"
        } else {
            "; localFixtureServed=false"
        });
    }
    Ok(result)
}

#[cfg(any(windows, target_os = "macos"))]
struct PrivateProfile {
    root: std::path::PathBuf,
    path: std::path::PathBuf,
}

#[cfg(any(windows, target_os = "macos"))]
impl PrivateProfile {
    fn create() -> Result<Self, String> {
        #[cfg(windows)]
        let root = crate::portable::temporary_directory()
            .map_err(|_| "アプリ内の一時フォルダを使用できません")?
            .canonicalize()
            .map_err(|_| "一時フォルダを確認できません")?;
        #[cfg(target_os = "macos")]
        let root = std::env::temp_dir()
            .canonicalize()
            .map_err(|_| "一時フォルダを確認できません")?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| "時刻を取得できません")?
            .as_nanos();
        let path = root.join(format!("browser-check-{}-{stamp}", std::process::id()));
        let builder = std::fs::DirBuilder::new();
        #[cfg(target_os = "macos")]
        let builder = {
            use std::os::unix::fs::DirBuilderExt;
            let mut builder = builder;
            builder.mode(0o700);
            builder
        };
        builder
            .create(&path)
            .map_err(|_| "診断用の一時フォルダを作成できません")?;
        Ok(Self { root, path })
    }

    fn cleanup(&self) -> Result<(), String> {
        #[cfg(windows)]
        use std::os::windows::fs::MetadataExt;
        for _ in 0..30 {
            let meta = match std::fs::symlink_metadata(&self.path) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                other => other.map_err(|_| "診断用一時フォルダの削除に失敗しました")?,
            };
            let resolved = self
                .path
                .canonicalize()
                .map_err(|_| "一時フォルダを確認できません")?;
            #[cfg(windows)]
            let linked = meta.file_attributes() & 0x400 != 0;
            #[cfg(target_os = "macos")]
            let linked = meta.file_type().is_symlink();
            if linked || resolved.parent() != Some(self.root.as_path()) {
                return Err("一時フォルダの保存先が変化したため削除を中止しました".into());
            }
            if std::fs::remove_dir_all(&resolved).is_ok() {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        Err("診断用一時フォルダの削除に失敗しました。アプリを終了してから再試行してください".into())
    }
}

#[cfg(any(windows, target_os = "macos"))]
impl Drop for PrivateProfile {
    fn drop(&mut self) {
        let _ = self.cleanup();
    }
}

pub fn open(id: &str, consent: bool) -> Result<(), String> {
    open_kind(id, consent, TraceKind::Pqc)
}
pub fn open_ech(id: &str, consent: bool) -> Result<(), String> {
    open_kind(id, consent, TraceKind::Ech)
}
fn open_kind(id: &str, consent: bool, kind: TraceKind) -> Result<(), String> {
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
        &["-a", &path.to_string_lossy(), kind.destination()],
        5,
        false,
    )?;
    #[cfg(windows)]
    {
        // Browsers outlive this request. Do not capture their output or wait for
        // them through the diagnostic runner: inherited pipes can stay open.
        let mut child = std::process::Command::new(path)
            .arg(kind.destination())
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|_| {
                "ブラウザを起動できませんでした。指定ブラウザで診断URLを手動で開いてください"
            })?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = path;
        return Err("対象外のOSです".into());
    }
    #[cfg(target_os = "macos")]
    {
        if o.success {
            Ok(())
        } else {
            Err("ブラウザを開けませんでした。手動で診断URLを開いてください".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pqc_and_ech_compare_the_same_destination_with_different_fields() {
        assert_eq!(TraceKind::Ech.destination(), TraceKind::Pqc.destination());
        assert_eq!(
            TraceKind::Ech.destination(),
            "https://www.cloudflare.com/cdn-cgi/trace"
        );
        assert_eq!(TraceKind::Ech.field(), "sni=");
        assert_eq!(TraceKind::Pqc.field(), "kex=");
    }

    #[test]
    fn automatic_check_requires_consent_and_supported_browser() {
        assert!(test_both("chrome", false).is_err());
        assert!(test_both("unknown", true).is_err());
        assert!(test("chrome", false).is_err());
        assert!(test_ech("chrome", false).is_err());
        assert!(test_ech("unknown", true).is_err());
        assert!(open_ech("chrome", false).is_err());
        assert!(open_ech("unknown", true).is_err());
        assert_eq!(
            automatic_supported("firefox"),
            cfg!(any(windows, target_os = "macos"))
        );
        assert_eq!(automatic_supported("safari"), cfg!(target_os = "macos"));
        assert!(test("unknown", true).is_err());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn private_profile_is_private_and_refuses_replaced_symlink() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let profile = PrivateProfile::create().unwrap();
        assert_eq!(
            std::fs::metadata(&profile.path)
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
        let target = profile
            .root
            .join(format!("qc-profile-test-{}", std::process::id()));
        std::fs::create_dir(&target).unwrap();
        std::fs::write(target.join("keep"), "fixture").unwrap();
        std::fs::remove_dir(&profile.path).unwrap();
        symlink(&target, &profile.path).unwrap();
        assert!(profile.cleanup().is_err());
        assert!(target.join("keep").exists());
        std::fs::remove_file(&profile.path).unwrap();
        std::fs::create_dir(&profile.path).unwrap();
        profile.cleanup().unwrap();
        assert!(!profile.path.exists());
        std::fs::remove_dir_all(target).unwrap();
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "requires installed browsers and local loopback access; no external network"]
    fn mac_browsers_read_local_fixture() {
        let mut checked = 0;
        for id in ["chrome", "edge", "brave", "firefox"] {
            let browser = BROWSERS.iter().find(|b| b.id == id).unwrap();
            if location(browser).is_none() {
                continue;
            }
            for (trace, pqc, ech) in [
                (
                    "ip=192.0.2.1\nkex=X25519MLKEM768\nsni=encrypted\n",
                    crate::models::State::Confirmed,
                    crate::models::State::Confirmed,
                ),
                (
                    "ip=192.0.2.1\nkex=X25519MLKEM768\nsni=plaintext\n",
                    crate::models::State::Confirmed,
                    crate::models::State::Classical,
                ),
                (
                    "kex=X25519\nsni=encrypted\n",
                    crate::models::State::Classical,
                    crate::models::State::Confirmed,
                ),
                (
                    "kex=X25519MLKEM768\n",
                    crate::models::State::Confirmed,
                    crate::models::State::Unknown,
                ),
                (
                    "sni=plaintext\n",
                    crate::models::State::Unknown,
                    crate::models::State::Classical,
                ),
            ] {
                // The fixture server serves exactly one response, then closes.
                let checks = probe_local_http_checks(id, trace).unwrap();
                assert_eq!(checks.pqc.state, pqc, "{id}: {}", checks.pqc.detail);
                assert_eq!(checks.ech.state, ech, "{id}: {}", checks.ech.detail);
                assert!(checks.pqc.detail.contains("localFixtureServed=true"));
                assert!(checks.ech.detail.contains("localFixtureServed=true"));
                assert!(!serde_json::to_string(&checks)
                    .unwrap()
                    .contains("192.0.2.1"));
            }
            eprintln!("single-response combined PQC/ECH fixtures passed: {id}");
            checked += 1;
        }
        assert!(checked > 0, "No supported browsers installed");
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "requires installed Chromium browsers; uses a local data page, not the network"]
    fn installed_browsers_read_local_fixture() {
        let mut checked = 0;
        for browser in BROWSERS.iter().filter(|b| automatic_supported(b.id)) {
            let Some(path) = location(browser) else {
                continue;
            };
            let result = run_isolated(
                &path,
                "data:text/plain,kex=X25519MLKEM768",
                false,
                TraceKind::Pqc,
            )
            .unwrap()
            .pqc;
            assert_eq!(
                result.state,
                crate::models::State::Confirmed,
                "{}: {}",
                browser.id,
                result.detail
            );
            assert_eq!(result.algorithms, ["X25519MLKEM768"]);
            checked += 1;
        }
        assert!(checked > 0, "No Chromium browsers installed");
        let temp = crate::portable::temporary_directory().unwrap();
        assert!(!std::fs::read_dir(temp).unwrap().any(|e| e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with("browser-check-")));
    }

    #[test]
    fn one_page_yields_independent_pqc_and_ech_results() {
        use crate::models::State;
        for (text, pqc, ech) in [
            (
                "kex=X25519MLKEM768\nsni=plaintext",
                State::Confirmed,
                State::Classical,
            ),
            (
                "kex=X25519\nsni=encrypted",
                State::Classical,
                State::Confirmed,
            ),
            ("kex=X25519MLKEM768", State::Confirmed, State::Unknown),
            ("sni=encrypted", State::Unknown, State::Confirmed),
            (
                "kex=X25519MLKEM768\nsni=encrypted\nsni=plaintext",
                State::Confirmed,
                State::Unknown,
            ),
            (
                "kex=X25519MLKEM768\nkex=X25519\nsni=encrypted",
                State::Unknown,
                State::Confirmed,
            ),
            ("", State::Unknown, State::Unknown),
        ] {
            let checks = parse_dom_checks(&format!("<pre>ip=192.0.2.1\n{text}</pre>"));
            assert_eq!(checks.pqc.state, pqc);
            assert_eq!(checks.ech.state, ech);
            assert!(!serde_json::to_string(&checks)
                .unwrap()
                .contains("192.0.2.1"));
        }
    }

    #[test]
    fn ech_dom_checks_ignore_pqc_and_reject_bad_pages() {
        use crate::models::State;
        let result = parse_dom_kind(
            "<pre>ip=192.0.2.1\nkex=X25519\nsni=encrypted</pre>",
            TraceKind::Ech,
        );
        assert_eq!(result.state, State::Confirmed);
        assert!(!serde_json::to_string(&result)
            .unwrap()
            .contains("192.0.2.1"));
        assert_eq!(
            parse_dom_kind(
                "<pre>kex=X25519MLKEM768\nsni=plaintext</pre>",
                TraceKind::Ech
            )
            .state,
            State::Classical
        );
        for html in [
            "",
            "<pre>kex=X25519MLKEM768</pre>",
            "<pre>sni=encrypted\nsni=plaintext</pre>",
            "<pre>sni=unknown</pre>",
            "<pre>sni=encrypted</pre><pre>sni=encrypted</pre>",
            "<pre><b>sni=encrypted</b></pre>",
            "ERR_NAME_NOT_RESOLVED",
        ] {
            assert_eq!(parse_dom_kind(html, TraceKind::Ech).state, State::Unknown);
        }
    }

    #[test]
    fn reads_only_a_single_trace_block() {
        use crate::models::State;
        let result =
            parse_dom("<html><body><pre>ip=192.0.2.1\nkex=X25519MLKEM768\n</pre></body></html>");
        assert_eq!(result.state, State::Confirmed);
        assert!(!serde_json::to_string(&result)
            .unwrap()
            .contains("192.0.2.1"));
        assert_eq!(parse_dom("<pre>kex=X25519</pre>").state, State::Classical);
        for html in [
            "<pre>kex=NEW</pre>",
            "kex=X25519",
            "<pre>kex=X25519\nkex=X25519MLKEM768</pre>",
            "<pre>kex=X25519</pre><pre>kex=X25519</pre>",
            "<pre><b>kex=X25519</b></pre>",
        ] {
            assert_eq!(parse_dom(html).state, State::Unknown);
        }
    }

    #[test]
    fn explains_acquisition_failures_without_exposing_page_contents() {
        assert!(parse_dom("")
            .detail
            .contains("ページの内容が返されませんでした"));
        assert!(parse_dom("Opening in existing browser session.")
            .detail
            .contains("起動中のブラウザ"));
        let result = parse_dom("<html>ip=192.0.2.1 ERR_CERT_AUTHORITY_INVALID</html>");
        assert_eq!(result.state, crate::models::State::Unknown);
        assert!(result.detail.contains("証明書"));
        assert!(!result.detail.contains("192.0.2.1"));
        assert!(parse_dom(&"x".repeat(65537)).detail.contains("大きすぎる"));
    }

    #[test]
    fn reads_only_headless_navigation_errors_without_exposing_stderr() {
        let stderr = "[ERROR:headless_command_handler.cc:310] Page load failed: net::ERR_NAME_NOT_RESOLVED https://192.0.2.1/secret";
        let finding = headless_page_error(stderr).unwrap();
        assert_eq!(finding.state, crate::models::State::Unknown);
        assert!(finding.detail.contains("名前解決"));
        assert!(!finding.detail.contains("192.0.2.1"));
        assert!(!finding.detail.contains("secret"));
        assert!(headless_page_error("[ERROR:network.cc] ERR_NAME_NOT_RESOLVED").is_none());
        assert!(
            headless_page_error("[ERROR:network.cc] Page load failed: ERR_NAME_NOT_RESOLVED")
                .is_none()
        );
        assert!(headless_page_error(
            "[ERROR:headless_command_handler.cc] Page load failed: ERR_NAME_NOT_RESOLVED_NEW"
        )
        .is_none());
    }
}
