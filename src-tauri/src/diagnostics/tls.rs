use crate::models::{Diagnostic, Finding, State};
pub const TRACE: &str = "https://www.cloudflare.com/cdn-cgi/trace";
#[cfg(windows)]
const SCHANNEL_CONFIGURATION_SCRIPT: &str = r#"$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[Text.Encoding]::UTF8; $g=@(Get-TlsEccCurve | ForEach-Object { foreach ($curve in $_) { if ($curve -isnot [string]) { throw 'Unexpected curve type' }; $curve } }); $p=Get-ItemProperty 'HKLM:\SOFTWARE\Policies\Microsoft\Cryptography\Configuration\SSL\00010002' -ErrorAction SilentlyContinue; @{groups=$g;managed=($null -ne $p.EccCurves)} | ConvertTo-Json -Compress"#;
pub fn is_schannel(version: &str) -> bool {
    let first = version.lines().next().unwrap_or("");
    first.split_whitespace().any(|s| s == "Schannel")
        && !version.contains("MultiSSL")
        && ![
            "OpenSSL",
            "LibreSSL",
            "BoringSSL",
            "GnuTLS",
            "wolfSSL",
            "SecureTransport",
        ]
        .iter()
        .any(|s| first.contains(s))
}
pub fn classify_kex(value: &str) -> Finding {
    match value {
        "X25519MLKEM768" | "SecP256r1MLKEM768" | "SecP384r1MLKEM1024" => Finding::new(
            State::Confirmed,
            "PQCハイブリッド通信確認済み（ML-KEM）",
            vec![value.into()],
        ),
        "X25519Kyber768Draft00" => Finding::new(
            State::Confirmed,
            "PQCハイブリッド通信確認済み（旧Kyberドラフト。ML-KEMとは区別）",
            vec![value.into()],
        ),
        "X25519" | "P-256" | "P-384" | "P-521" => Finding::new(
            State::Classical,
            "この通信では従来型の鍵交換を使用",
            vec![value.into()],
        ),
        _ => Finding::unknown("未知の鍵交換方式です。対応・非対応を断定できません"),
    }
}
pub fn parse_trace(text: &str) -> Finding {
    if text.len() > 65536 {
        return Finding::unknown("入力が長すぎます。kexの行だけ入力してください");
    }
    let values: Vec<_> = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix("kex="))
        .collect();
    if values.len() != 1 {
        return Finding::unknown("kexフィールドがないか重複しています。kexの行を確認してください");
    }
    classify_kex(values[0].trim())
}
pub fn schannel_groups(groups: &[String], managed: bool) -> (Finding, Finding) {
    let pos = groups
        .iter()
        .position(|s| s.eq_ignore_ascii_case("x25519_mlkem768"));
    let support = if pos.is_some() {
        Finding::new(
            State::Supported,
            "有効グループにML-KEMハイブリッドを検出",
            vec!["x25519_mlkem768".into()],
        )
    } else {
        Finding::unknown(
            "有効一覧にPQCがありません。無効化中かOS非対応かはこの一覧だけでは判別できません",
        )
    };
    let configuration = Finding::new(
        if pos.is_some() {
            State::Supported
        } else {
            State::Unknown
        },
        format!(
            "{}{}",
            match pos {
                Some(0) => "PQC対応・設定済み：最優先",
                Some(_) => "PQC対応・設定済み：最優先ではありません",
                None => "PQCは有効一覧にありません",
            },
            if managed {
                "。グループポリシー検出：管理者に相談してください"
            } else {
                "。既知のECCポリシー未検出（管理外の保証ではありません）"
            }
        ),
        groups.to_vec(),
    );
    (support, configuration)
}
pub fn parse_schannel(text: &str) -> (Finding, Finding) {
    let unknown = || {
        let f = Finding::unknown(
            "Windowsの暗号設定情報を読み取れませんでした。実通信による対応確認とは別の情報です",
        );
        (f.clone(), f)
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
        return unknown();
    };
    let (Some(groups), Some(managed)) = (v["groups"].as_array(), v["managed"].as_bool()) else {
        return unknown();
    };
    let Some(groups) = groups
        .iter()
        .map(|v| v.as_str().map(str::to_owned))
        .collect::<Option<Vec<_>>>()
    else {
        return unknown();
    };
    if groups.is_empty() || groups.iter().any(|s| s.is_empty()) {
        return unknown();
    }
    schannel_groups(&groups, managed)
}
pub fn diagnose() -> Diagnostic {
    #[cfg(windows)]
    {
        let mut d = Diagnostic::new("tls", "Windows標準TLS / Schannel");
        let result = crate::security::powershell(SCHANNEL_CONFIGURATION_SCRIPT);
        match result {
            Ok(o) if o.success => (d.support, d.configuration) = parse_schannel(&o.stdout),
            _ => {
                d.support = Finding::unknown("Get-TlsEccCurveを利用できないか実行に失敗しました");
                d.configuration = d.support.clone();
            }
        }
        d.notes
            .push("有効な方式の一覧は設定上の確認です。実際の通信で使われるかは、カードの「チェックする」で別に確認できます".into());
        d
    }
    #[cfg(not(windows))]
    {
        let mut d = Diagnostic::new("tls", "macOS標準TLS / URLSession");
        d.support = Finding::unknown(
            "公開されたOS全体のグループ列挙機能を利用できないため、実機のPQC対応を断定できません",
        );
        d.configuration=Finding::unknown("AppleのURLSession / Network.frameworkと従来のTLS APIは別です。OS全体の設定変更は提供しません");
        d.notes.push("通信チェックはURLSessionの一時セッションを使用します。Safariや他のAPI・アプリ全体の結果ではありません".into());
        d.notes.push("AppleはmacOS 26の推奨APIでPQC TLSを案内していますが、本アプリはバージョンのみで対応判定しません".into());
        d
    }
}
pub fn test_schannel() -> Result<Finding, String> {
    #[cfg(windows)]
    {
        let exe = format!(
            "{}\\System32\\curl.exe",
            std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into())
        );
        let v = crate::security::run(&exe, &["-q", "-V"], 3, false)?;
        if !v.success || !is_schannel(&v.stdout) {
            return Err("OS標準curlのTLSバックエンドがSchannelと確認できません".into());
        }
        let o = crate::security::run(
            &exe,
            &[
                "-q",
                "--silent",
                "--show-error",
                "--fail",
                "--proto",
                "=https",
                "--connect-timeout",
                "5",
                "--max-time",
                "12",
                "--max-filesize",
                "65536",
                TRACE,
            ],
            15,
            false,
        )?;
        if !o.success {
            return Err(
                "Schannel通信に失敗しました。ネットワーク・プロキシ・証明書を確認してください"
                    .into(),
            );
        }
        Ok(parse_trace(&o.stdout))
    }
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn qc_urlsession_trace(output: *mut std::ffi::c_char, capacity: usize) -> i32;
        }
        let mut buffer = [0u8; 1024];
        // Native code writes at most capacity bytes and returns only the kex line.
        let status = unsafe { qc_urlsession_trace(buffer.as_mut_ptr().cast(), buffer.len()) };
        match status {
            0 => {
                let end = buffer.iter().position(|b| *b == 0).ok_or("URLSessionの応答形式が不明です")?;
                let trace = std::str::from_utf8(&buffer[..end]).map_err(|_| "URLSessionの応答形式が不明です")?;
                let mut finding = parse_trace(trace);
                finding.detail = format!("URLSession（一時セッション）の実通信：{}。OS全体やSafariの判定ではありません", finding.detail);
                Ok(finding)
            }
            2 => Err("URLSession通信がタイムアウトしました。ネットワークを確認してください".into()),
            3 => Ok(Finding::unknown("URLSessionの通信結果に有効なkexがありません。非対応とは断定できません")),
            _ => Err("URLSession通信に失敗しました。接続先・証明書・プロキシ・認証要求を確認してください".into()),
        }
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        Err("このOSの標準通信チェックは対象外です".into())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    #[test]
    fn windows_configuration_query_accepts_native_string_lists() {
        for source in [
            "function Get-TlsEccCurve { $curves = [System.Collections.Generic.List[string]]::new(); $curves.Add('x25519_mlkem768'); $curves.Add('curve25519'); Write-Output -NoEnumerate $curves };",
            "function Get-TlsEccCurve { 'x25519_mlkem768'; 'curve25519' };",
        ] {
            let script = format!(
                "{source} function Get-ItemProperty {{ $null }}; {SCHANNEL_CONFIGURATION_SCRIPT}"
            );
            let output = crate::security::powershell(&script).unwrap();
            assert!(output.success);
            let (support, configuration) = parse_schannel(&output.stdout);
            assert_eq!(support.state, State::Supported);
            assert_eq!(configuration.state, State::Supported);
            assert_eq!(configuration.algorithms, ["x25519_mlkem768", "curve25519"]);
        }
    }

    #[test]
    fn backend_must_be_schannel() {
        assert!(is_schannel(
            "curl 8.0 libcurl/8.0 Schannel zlib/1.2\nFeatures: SSL"
        ));
        for s in [
            "curl 8.0 libcurl/8.0 OpenSSL/3\nSchannel",
            "curl 8.0 Schannel OpenSSL/3\nFeatures: MultiSSL",
            "curl 8.0 SecureTransport",
        ] {
            assert!(!is_schannel(s));
        }
    }
    #[test]
    fn schannel_json_fixtures() {
        let (s, c) = parse_schannel(include_str!(
            "../../../tests/fixtures/schannel-enabled.json"
        ));
        assert_eq!(s.state, State::Supported);
        assert!(c.detail.contains("グループポリシー検出"));
        assert_eq!(c.algorithms[0], "x25519_mlkem768");
        assert_eq!(
            parse_schannel(include_str!(
                "../../../tests/fixtures/schannel-classical.json"
            ))
            .0
            .state,
            State::Unknown
        );
        for value in [
            "invalid",
            "{}",
            r#"{"groups":[],"managed":false}"#,
            r#"{"groups":[null],"managed":false}"#,
            r#"{"groups":["x25519_mlkem768"]}"#,
        ] {
            assert_eq!(parse_schannel(value).0.state, State::Unknown);
        }
    }
    #[test]
    fn trace_cases() {
        assert_eq!(
            parse_trace(include_str!("../../../tests/fixtures/trace-pqc.txt")).state,
            State::Confirmed
        );
        assert_eq!(parse_trace("kex=X25519").state, State::Classical);
        for s in [
            "tls=TLSv1.3",
            "kex=Unknown",
            "kex=X25519\nkex=X25519MLKEM768",
        ] {
            assert_eq!(parse_trace(s).state, State::Unknown);
        }
    }
    #[test]
    fn absent_is_not_unsupported() {
        assert_eq!(
            schannel_groups(&["curve25519".into()], false).0.state,
            State::Unknown
        );
        assert_eq!(
            schannel_groups(&["x25519_mlkem768".into()], true).0.state,
            State::Supported
        );
    }
}
