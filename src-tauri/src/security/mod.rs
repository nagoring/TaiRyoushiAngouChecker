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
#[cfg(target_os = "macos")]
static BROWSER_GROUPS: OnceLock<Mutex<Vec<i32>>> = OnceLock::new();
static EXITING: AtomicBool = AtomicBool::new(false);
const LIMIT: usize = 64 * 1024;
#[cfg(target_os = "macos")]
mod macos_app;
#[cfg(windows)]
mod process_tree;
pub struct Output {
    pub stdout: String,
    pub stderr: String,
    pub success: bool,
}
pub fn shutdown() {
    EXITING.store(true, Ordering::SeqCst);
    #[cfg(target_os = "macos")]
    macos_app::shutdown();
    #[cfg(target_os = "macos")]
    if let Ok(groups) = BROWSER_GROUPS.get_or_init(Default::default).lock() {
        for group in groups.iter() {
            // Only groups created by BrowserSession are registered here.
            unsafe {
                libc::kill(-*group, libc::SIGKILL);
            }
        }
    }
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
    run_inner(program, args, seconds, stop_on_newkeys, false)
}

#[cfg(windows)]
pub(crate) fn run_browser(program: &str, args: &[&str]) -> Result<Output, String> {
    run_inner(program, args, 25, false, true)
}

#[cfg(windows)]
pub(crate) struct BrowserSession {
    child: Arc<Mutex<Child>>,
    tree: Option<process_tree::Tree>,
}

#[cfg(windows)]
impl BrowserSession {
    pub(crate) fn start(program: &std::path::Path, args: &[&str]) -> Result<Self, String> {
        use std::os::windows::process::CommandExt;
        let temp =
            crate::portable::temporary_directory().map_err(|_| "一時フォルダを使用できません")?;
        let mut registry = CHILDREN
            .get_or_init(Default::default)
            .lock()
            .map_err(|_| "プロセス管理エラー")?;
        if EXITING.load(Ordering::SeqCst) {
            return Err("アプリ終了中".into());
        }
        let mut child = Command::new(program)
            .args(args)
            .env("TEMP", &temp)
            .env("TMP", &temp)
            .env("MOZ_CRASHREPORTER_DISABLE", "1")
            .env("MOZ_CRASHREPORTER_NO_REPORT", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x08000000 | 0x00000004)
            .spawn()
            .map_err(|_| "診断用ブラウザを起動できません")?;
        let tree = match process_tree::Tree::attach_and_resume(&child) {
            Ok(tree) => tree,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        };
        let child = Arc::new(Mutex::new(child));
        registry.push(child.clone());
        Ok(Self {
            child,
            tree: Some(tree),
        })
    }

    pub(crate) fn running(&self) -> bool {
        !EXITING.load(Ordering::SeqCst)
            && self
                .child
                .lock()
                .is_ok_and(|mut c| matches!(c.try_wait(), Ok(None)))
    }
}

#[cfg(windows)]
impl BrowserSession {
    pub(crate) fn close(self) -> Result<(), String> {
        drop(self);
        Ok(())
    }
}

#[cfg(windows)]
impl Drop for BrowserSession {
    fn drop(&mut self) {
        self.tree.take();
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Ok(mut registry) = CHILDREN.get_or_init(Default::default).lock() {
            registry.retain(|child| !Arc::ptr_eq(child, &self.child));
        }
    }
}

#[cfg(target_os = "macos")]
pub(crate) struct BrowserSession {
    child: Option<Arc<Mutex<Child>>>,
    group: i32,
    application: Option<macos_app::Application>,
}
#[cfg(target_os = "macos")]
impl BrowserSession {
    pub(crate) fn start(program: &std::path::Path, args: &[&str]) -> Result<Self, String> {
        use std::os::unix::process::CommandExt;
        let mut registry = CHILDREN
            .get_or_init(Default::default)
            .lock()
            .map_err(|_| "プロセス管理エラー")?;
        if EXITING.load(Ordering::SeqCst) {
            return Err("アプリ終了中".into());
        }
        let child = Command::new(program)
            .args(args)
            .process_group(0)
            .env("MOZ_CRASHREPORTER_DISABLE", "1")
            .env("MOZ_CRASHREPORTER_NO_REPORT", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "診断用ブラウザを起動できません")?;
        let group = child.id() as i32;
        match BROWSER_GROUPS.get_or_init(Default::default).lock() {
            Ok(mut groups) => groups.push(group),
            Err(_) => {
                let mut child = child;
                unsafe {
                    libc::kill(-group, libc::SIGKILL);
                }
                let _ = child.wait();
                return Err("プロセス管理エラー".into());
            }
        }
        let child = Arc::new(Mutex::new(child));
        registry.push(child.clone());
        Ok(Self {
            child: Some(child),
            group,
            application: None,
        })
    }
    pub(crate) fn start_application(
        program: &std::path::Path,
        args: &[&str],
    ) -> Result<Self, String> {
        Ok(Self {
            child: None,
            group: 0,
            application: Some(macos_app::Application::start(program, args)?),
        })
    }
    pub(crate) fn running(&self) -> bool {
        if let Some(app) = &self.application {
            return app.running();
        }
        !EXITING.load(Ordering::SeqCst)
            && self.child.as_ref().is_some_and(|child| {
                child
                    .lock()
                    .is_ok_and(|mut c| matches!(c.try_wait(), Ok(None)))
            })
    }
    pub(crate) fn close(self) -> Result<(), String> {
        if let Some(app) = &self.application {
            app.close()?;
        }
        drop(self);
        Ok(())
    }
}

#[cfg(target_os = "macos")]
impl Drop for BrowserSession {
    fn drop(&mut self) {
        // LaunchServices apps are tracked and released by their dedicated owner.
        if self.application.is_some() {
            return;
        }
        // A dedicated process group is created before exec; never target the user's browser.
        if let Ok(mut groups) = BROWSER_GROUPS.get_or_init(Default::default).lock() {
            unsafe {
                libc::kill(-self.group, libc::SIGKILL);
            }
            groups.retain(|group| *group != self.group);
        }
        if let Some(child) = &self.child {
            if let Ok(mut process) = child.lock() {
                let _ = process.wait();
            }
            if let Ok(mut registry) = CHILDREN.get_or_init(Default::default).lock() {
                registry.retain(|entry| !Arc::ptr_eq(entry, child));
            }
        }
    }
}

fn run_inner(
    program: &str,
    args: &[&str],
    seconds: u64,
    stop_on_newkeys: bool,
    browser: bool,
) -> Result<Output, String> {
    #[cfg(not(windows))]
    let _ = browser;
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000 | if browser { 0x00000004 } else { 0 });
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
    #[cfg(windows)]
    let tree = if browser {
        match process_tree::Tree::attach_and_resume(&child) {
            Ok(tree) => Some(tree),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        }
    } else {
        None
    };
    let stdout = child.stdout.take().ok_or("標準出力を取得できません")?;
    let stderr = child.stderr.take().ok_or("標準エラーを取得できません")?;
    let shared = Arc::new(Mutex::new(child));
    registry.push(shared.clone());
    drop(registry);
    let out = thread::spawn(move || {
        let mut bytes = vec![];
        let _ = stdout.take((LIMIT + 1) as u64).read_to_end(&mut bytes);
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
    // Close the job before joining readers: browser descendants can retain pipes.
    #[cfg(windows)]
    drop(tree);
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
