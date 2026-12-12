use crate::{
    models::{Diagnostic, Finding, State},
    security,
};
use std::path::PathBuf;
pub fn family(name: &str) -> Option<&'static str> {
    match name {
        "mlkem768x25519-sha256" => Some("ML-KEMハイブリッド"),
        "sntrup761x25519-sha512" | "sntrup761x25519-sha512@openssh.com" => {
            Some("NTRU Primeハイブリッド")
        }
        _ => None,
    }
}
fn classical(name: &str) -> bool {
    matches!(
        name,
        "curve25519-sha256"
            | "curve25519-sha256@libssh.org"
            | "ecdh-sha2-nistp256"
            | "ecdh-sha2-nistp384"
            | "ecdh-sha2-nistp521"
            | "diffie-hellman-group1-sha1"
            | "diffie-hellman-group14-sha1"
            | "diffie-hellman-group14-sha256"
            | "diffie-hellman-group16-sha512"
            | "diffie-hellman-group18-sha512"
            | "diffie-hellman-group-exchange-sha1"
            | "diffie-hellman-group-exchange-sha256"
    )
}
pub fn capability(list: &str) -> Finding {
    let all: Vec<String> = list
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    let pq: Vec<String> = all
        .iter()
        .filter(|s| family(s).is_some())
        .cloned()
        .collect();
    if !pq.is_empty() {
        Finding::new(State::Supported, "実行中のOpenSSHがPQC鍵交換に対応", pq)
    } else if !all.is_empty() && all.iter().all(|s| classical(s)) {
        Finding::new(
            State::Unsupported,
            "このOpenSSHの利用可能な方式にPQCはありません",
            all,
        )
    } else {
        Finding::unknown("方式一覧が空または未知の方式を含むため判定できません")
    }
}
pub fn configuration(text: &str) -> Finding {
    let Some(line) = text.lines().find_map(|l| l.strip_prefix("kexalgorithms ")) else {
        return Finding::unknown("ssh -Gにkexalgorithmsがありません");
    };
    let all: Vec<String> = line.split(',').map(str::to_owned).collect();
    let first = all.first().map(String::as_str).unwrap_or("");
    if family(first).is_some() {
        Finding::new(State::Supported, "PQC対応・設定済み：PQCが最優先", all)
    } else if all.iter().any(|s| family(s).is_some()) {
        Finding::new(
            State::Recommended,
            "PQC対応・設定推奨：PQCは有効ですが最優先ではありません",
            all,
        )
    } else {
        Finding::new(
            State::Unknown,
            "有効な設定に既知のPQC方式がありません。対応状況は別欄を確認してください",
            all,
        )
    }
}
fn config_paths() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        let mut v = vec![PathBuf::from(
            std::env::var("PROGRAMDATA").unwrap_or_else(|_| "C:\\ProgramData".into()),
        )
        .join("ssh/ssh_config")];
        if let Some(h) = std::env::var_os("USERPROFILE") {
            v.push(PathBuf::from(h).join(".ssh/config"));
        }
        v
    }
    #[cfg(not(windows))]
    {
        let mut v = vec![PathBuf::from("/etc/ssh/ssh_config")];
        if let Some(h) = std::env::var_os("HOME") {
            v.push(PathBuf::from(h).join(".ssh/config"));
        }
        v
    }
}
pub fn simple_config(text: &str) -> bool {
    text.lines().all(|line| {
        let key = line
            .trim()
            .split([' ', '\t', '='])
            .next()
            .unwrap_or("")
            .trim_matches(['\'', '"'])
            .to_ascii_lowercase();
        !matches!(
            key.as_str(),
            "include"
                | "match"
                | "canonicalizehostname"
                | "knownhostscommand"
                | "proxycommand"
                | "localcommand"
                | "remotecommand"
                | "permitlocalcommand"
        ) && !line.contains('\\')
    })
}
struct Snapshot(PathBuf);
impl Drop for Snapshot {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
fn safe_config() -> Result<Snapshot, String> {
    use std::io::{Read, Write};
    let mut sections = vec![];
    // User config wins over system config. -F disables implicit system reads.
    for path in config_paths().iter().rev() {
        let mut content = String::new();
        match std::fs::File::open(path) {
            Ok(file) => {
                file.take(65537)
                    .read_to_string(&mut content)
                    .map_err(|_| "設定を読み取れません")?;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err("設定を読み取れません".into()),
        }
        if content.len() > 65536 || !simple_config(&content) {
            return Err("複雑な設定のため自動評価を保留します".into());
        }
        sections.push(content);
    }
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "時刻取得失敗")?
        .as_nanos();
    let path = crate::portable::temporary_directory()
        .map_err(|_| "アプリ内の一時フォルダを使用できません")?
        .join(format!("quantum-check-{}-{nonce}.conf", std::process::id()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&path)
        .map_err(|_| "一時設定を作成できません")?;
    let snapshot = Snapshot(path);
    file.write_all(sections.join("\nHost *\n").as_bytes())
        .map_err(|_| "一時設定を書き込めません")?;
    Ok(snapshot)
}
pub fn diagnose(host: &str) -> Diagnostic {
    let mut d = Diagnostic::new("ssh", "OpenSSH");
    let exe = security::ssh_path();
    let version = security::run(&exe, &["-V"], 3, false);
    match version {
        Ok(o) if o.success => {
            d.version = o.stderr.lines().next().unwrap_or("").to_owned();
        }
        _ => {
            d.support = Finding::unknown("OpenSSHが未導入、または実行できません");
            d.configuration = Finding::unknown("OpenSSHを利用できません");
            return d;
        }
    }
    d.support = match security::run(&exe, &["-Q", "kex"], 3, false) {
        Ok(o) if o.success => capability(&o.stdout),
        _ => Finding::unknown("ssh -Q kexに失敗しました"),
    };
    d.configuration = if host.is_empty() {
        Finding::unknown("対象ホストを入力して個別診断すると、そのホストの設定を確認できます")
    } else if security::host(host).is_err() {
        Finding::unknown("ホスト名の形式が不正です")
    } else {
        match safe_config() {
        Ok(snapshot)=>match security::run(&exe,&["-G","-F",&snapshot.0.to_string_lossy(),"-o","CanonicalizeHostname=no",host],4,false) { Ok(o) if o.success => configuration(&o.stdout), _ => Finding::unknown("ssh -Gで有効設定を取得できません") },
        Err(_)=>Finding::unknown("Include / Match等を含む複雑なSSH設定、または読み取り失敗があります。副作用を避けるためssh -Gの自動実行を控えました。手動確認が必要です"),
    }
    };
    d.notes
        .push("ML-KEMとNTRU Primeは別のPQCハイブリッド方式です。設定を変更しません".into());
    d
}
pub fn negotiated(log: &str) -> Finding {
    if !log.contains("SSH2_MSG_NEWKEYS received")
        || log.contains("Host key verification failed")
        || log.contains("REMOTE HOST IDENTIFICATION HAS CHANGED")
    {
        return Finding::unknown("ホスト鍵検証済みの鍵交換を確認できません。既知のホスト鍵・接続先・ネットワークを確認してください");
    }
    let Some(kex) = log
        .lines()
        .find_map(|l| l.strip_prefix("debug1: kex: algorithm: "))
    else {
        return Finding::unknown("実通信ログの形式が未知です");
    };
    let kex = kex.trim();
    if let Some(f) = family(kex) {
        Finding::new(
            State::Confirmed,
            format!("PQCハイブリッド通信確認済み（{f}）"),
            vec![kex.into()],
        )
    } else if classical(kex) {
        Finding::new(
            State::Classical,
            "この接続は従来型の鍵交換を使用",
            vec![kex.into()],
        )
    } else {
        Finding::unknown("未知のSSH鍵交換方式です")
    }
}
pub fn test(host: &str, port: u16, consent: bool) -> Result<Finding, String> {
    if !consent {
        return Err("接続先の許可と通信への同意が必要です".into());
    }
    let host = security::host(host)?;
    if port == 0 {
        return Err("ポートは1〜65535で指定してください".into());
    }
    #[cfg(windows)]
    let null = "NUL";
    #[cfg(not(windows))]
    let null = "/dev/null";
    let port = port.to_string();
    let args = [
        "-vv",
        "-F",
        null,
        "-N",
        "-T",
        "-p",
        &port,
        "-o",
        "BatchMode=yes",
        "-o",
        "StrictHostKeyChecking=yes",
        "-o",
        "UpdateHostKeys=no",
        "-o",
        "VerifyHostKeyDNS=no",
        "-o",
        "ConnectTimeout=6",
        "-o",
        "ConnectionAttempts=1",
        "-o",
        "ForwardAgent=no",
        "-o",
        "ClearAllForwardings=yes",
        "-o",
        "PermitLocalCommand=no",
        "-o",
        "ProxyCommand=none",
        "-o",
        "ProxyJump=none",
        "-o",
        "KnownHostsCommand=none",
        "-o",
        "IdentityAgent=none",
        "-o",
        "IdentityFile=none",
        "-o",
        "CertificateFile=none",
        "-o",
        "PubkeyAuthentication=no",
        "-o",
        "PasswordAuthentication=no",
        "-o",
        "KbdInteractiveAuthentication=no",
        "-o",
        "HostbasedAuthentication=no",
        "-o",
        "GSSAPIAuthentication=no",
        "-o",
        "PreferredAuthentications=none",
        host,
    ];
    let o = security::run(&security::ssh_path(), &args, 10, true)?;
    Ok(negotiated(&o.stderr))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn algorithms_and_config() {
        assert_eq!(
            capability("sntrup761x25519-sha512@openssh.com\ncurve25519-sha256").state,
            State::Supported
        );
        assert_eq!(capability("curve25519-sha256").state, State::Unsupported);
        assert_eq!(capability("future-kex").state, State::Unknown);
        assert_eq!(
            configuration(include_str!("../../../tests/fixtures/ssh-effective.txt")).state,
            State::Supported
        );
        assert_eq!(
            configuration("kexalgorithms curve25519-sha256,mlkem768x25519-sha256").state,
            State::Recommended
        );
    }
    #[test]
    fn host_key_gate() {
        let s = "debug1: kex: algorithm: mlkem768x25519-sha256\n";
        assert_eq!(negotiated(s).state, State::Unknown);
        assert_eq!(
            negotiated(&format!("{s}debug1: SSH2_MSG_NEWKEYS received")).state,
            State::Confirmed
        );
        assert_eq!(
            negotiated(&format!("{s}Host key verification failed")).state,
            State::Unknown
        );
    }
    #[test]
    fn complex_configuration() {
        for s in [
            "Match exec evil",
            "Include ~/.ssh/*",
            "include=x",
            "ProxyCommand nc x 22",
            "CanonicalizeHostname yes",
        ] {
            assert!(!simple_config(s));
        }
        assert!(simple_config(
            "# Include comment\nHost example.com\n KexAlgorithms curve25519-sha256"
        ));
    }
    #[test]
    fn no_connection_without_consent() {
        assert!(test("example.com", 22, false).is_err());
    }
}
