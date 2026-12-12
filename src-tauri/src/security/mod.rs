use std::{
    io::{BufRead, BufReader, Read},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, OnceLock,
    },
    thread,
    time::{Duration, Instant},
};
static CHILDREN: OnceLock<Mutex<Vec<Arc<Mutex<Child>>>>> = OnceLock::new();
static EXITING: AtomicBool = AtomicBool::new(false);
const LIMIT: usize = 64 * 1024;
pub struct Output {
    pub stdout: String,
    pub stderr: String,
    pub success: bool,
}
pub fn shutdown() {
    EXITING.store(true, Ordering::SeqCst);
    if let Ok(children) = CHILDREN.get_or_init(Default::default).lock() {
        for child in children.iter() {
            if let Ok(mut c) = child.lock() {
                let _ = c.kill();
            }
        }
    }
}
pub fn run(
    program: &str,
    args: &[&str],
    seconds: u64,
    stop_on_newkeys: bool,
) -> Result<Output, String> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
        let temp = crate::portable::temporary_directory()
            .map_err(|_| "アプリ内の一時フォルダを使用できません")?;
        command.env("TEMP", &temp).env("TMP", &temp);
    }
    let mut registry = CHILDREN
        .get_or_init(Default::default)
        .lock()
        .map_err(|_| "プロセス管理エラー")?;
    if EXITING.load(Ordering::SeqCst) {
        return Err("アプリ終了中".into());
    }
    let mut child = command.spawn().map_err(|e| -> String {
        if e.kind() == std::io::ErrorKind::NotFound {
            "コマンドが見つかりません".into()
        } else {
            "コマンドを起動できません".into()
        }
    })?;
    let stdout = child.stdout.take().ok_or("標準出力を取得できません")?;
    let stderr = child.stderr.take().ok_or("標準エラーを取得できません")?;
    let shared = Arc::new(Mutex::new(child));
    registry.push(shared.clone());
    drop(registry);
    let out = thread::spawn(move || {
        let mut bytes = vec![];
        let _ = stdout.take(LIMIT as u64).read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    });
    let verified = Arc::new(AtomicBool::new(false));
    let signal = verified.clone();
    let stop_child = shared.clone();
    let err = thread::spawn(move || {
        let mut bytes = Vec::new();
        let mut reader = BufReader::new(stderr.take(LIMIT as u64));
        loop {
            let mut line = Vec::new();
            match reader.read_until(b'\n', &mut line) {
                Ok(0) | Err(_) => break,
                _ => {}
            }
            if stop_on_newkeys
                && line
                    .windows(b"SSH2_MSG_NEWKEYS received".len())
                    .any(|s| s == b"SSH2_MSG_NEWKEYS received")
            {
                signal.store(true, Ordering::SeqCst);
                if let Ok(mut c) = stop_child.lock() {
                    let _ = c.kill();
                }
            }
            bytes.extend(line);
        }
        String::from_utf8_lossy(&bytes).into_owned()
    });
    let start = Instant::now();
    let mut timed_out = false;
    let success = loop {
        let mut c = shared.lock().map_err(|_| "プロセス管理エラー")?;
        if verified.load(Ordering::SeqCst)
            || start.elapsed() > Duration::from_secs(seconds)
            || EXITING.load(Ordering::SeqCst)
        {
            timed_out = start.elapsed() > Duration::from_secs(seconds);
            let _ = c.kill();
            let _ = c.wait();
            break verified.load(Ordering::SeqCst);
        }
        match c.try_wait() {
            Ok(Some(s)) => break s.success(),
            Ok(None) => {}
            Err(_) => {
                let _ = c.kill();
                let _ = c.wait();
                break false;
            }
        }
        drop(c);
        thread::sleep(Duration::from_millis(10));
    };
    if let Ok(mut registry) = CHILDREN.get_or_init(Default::default).lock() {
        registry.retain(|c| !Arc::ptr_eq(c, &shared));
    }
    let stdout = out.join().unwrap_or_default();
    let stderr = err.join().unwrap_or_default();
    if timed_out {
        return Err("タイムアウトしました。接続先・ネットワークを確認してください".into());
    }
    Ok(Output {
        stdout,
        stderr,
        success,
    })
}
pub fn host(input: &str) -> Result<&str, String> {
    if input.is_empty()
        || input.len() > 253
        || input.starts_with('-')
        || !input.is_ascii()
        || !input
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-:".contains(&b))
    {
        return Err(
            "ホスト名またはIPアドレスのみ入力してください（ユーザー名・URL・オプション不可）"
                .into(),
        );
    }
    Ok(input)
}
#[cfg(target_os = "macos")]
pub fn ssh_path() -> String {
    "/usr/bin/ssh".into()
}
#[cfg(windows)]
pub fn ssh_path() -> String {
    format!(
        "{}\\System32\\OpenSSH\\ssh.exe",
        std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into())
    )
}
#[cfg(not(any(windows, target_os = "macos")))]
pub fn ssh_path() -> String {
    "/usr/bin/ssh".into()
}
#[cfg(windows)]
pub fn powershell(script: &str) -> Result<Output, String> {
    let exe = format!(
        "{}\\System32\\WindowsPowerShell\\v1.0\\powershell.exe",
        std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into())
    );
    run(
        &exe,
        &[
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            script,
        ],
        15,
        false,
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_injection() {
        for s in [
            "-oProxyCommand=evil",
            "foo;whoami",
            "x@y",
            "https://host",
            "a b",
            "",
            "$(id)",
        ] {
            assert!(host(s).is_err());
        }
        for s in ["example.com", "::1", "192.0.2.1"] {
            assert!(host(s).is_ok());
        }
    }
    #[cfg(unix)]
    #[test]
    fn runner_timeout_and_failure() {
        assert!(run("/bin/sleep", &["2"], 0, false).is_err());
        assert!(!run("/usr/bin/false", &[], 1, false).unwrap().success);
        assert!(run("/does/not/exist", &[], 1, false).is_err());
    }
}
