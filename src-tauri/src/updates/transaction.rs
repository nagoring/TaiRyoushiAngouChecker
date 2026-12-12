//! A second copy of this executable applies the update after the original exits.
//! The helper verifies the signed package again; no shell command is constructed.
use super::*;
use std::{
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
const HELPER: &str = "--quantum-apply-update";
const ACK: &str = "--quantum-update-ready";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    version: String,
    signature: String,
    parent_pid: u32,
    target_name: String,
}

pub fn application(executable: &Path) -> Result<PathBuf, String> {
    #[cfg(windows)]
    {
        return Ok(executable.to_owned());
    }
    #[cfg(target_os = "macos")]
    {
        let app = executable
            .ancestors()
            .nth(3)
            .ok_or("アプリの配置先を確認できません")?;
        if app.extension().is_none_or(|e| e != "app")
            || executable != app.join("Contents/MacOS/quantum-check")
        {
            return Err("通常の.appから実行してください".into());
        }
        return Ok(app.to_owned());
    }
    #[allow(unreachable_code)]
    Err("このOSの自動更新は対象外です".into())
}
fn exe_of(app: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        app.to_owned()
    }
    #[cfg(not(windows))]
    {
        app.join("Contents/MacOS/quantum-check")
    }
}
fn update_root(target: &Path) -> Result<PathBuf, String> {
    let parent = target.parent().ok_or("更新先のフォルダを確認できません")?;
    #[cfg(windows)]
    {
        let data =
            crate::portable::prepare_at(parent).map_err(|_| "dataフォルダを利用できません")?;
        crate::portable::contained_directory(&data, "updates")
            .map_err(|_| "data/updatesを利用できません".into())
    }
    #[cfg(not(windows))]
    {
        Ok(parent.to_owned())
    }
}
fn transaction_name(value: &str) -> bool {
    basename(value) && value.starts_with(".qc-update-") && value.len() <= 80
}
#[cfg(not(windows))]
fn copy_tree(source: &Path, destination: &Path) -> io::Result<()> {
    let meta = ordinary(source)?;
    if meta.is_file() {
        std::fs::copy(source, destination)?;
        return Ok(());
    }
    if !meta.is_dir() {
        return Err(io::Error::other("Unsupported application file"));
    }
    std::fs::create_dir(destination)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        copy_tree(&entry.path(), &destination.join(entry.file_name()))?;
    }
    std::fs::set_permissions(destination, meta.permissions())
}
fn helper_executable(dir: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        dir.join("helper.exe")
    }
    #[cfg(not(windows))]
    {
        dir.join("helper.app/Contents/MacOS/quantum-check")
    }
}
fn from_helper() -> Result<(PathBuf, PathBuf, Plan), String> {
    let exe = std::env::current_exe().map_err(|_| "更新ヘルパーの位置を確認できません")?;
    resolve_helper(&exe)
}
fn resolve_helper(exe: &Path) -> Result<(PathBuf, PathBuf, Plan), String> {
    #[cfg(windows)]
    let dir = exe.parent().ok_or("更新位置が不正です")?.to_owned();
    #[cfg(not(windows))]
    let dir = exe
        .ancestors()
        .nth(4)
        .ok_or("更新位置が不正です")?
        .to_owned();
    if helper_executable(&dir) != exe
        || !transaction_name(dir.file_name().and_then(|n| n.to_str()).unwrap_or(""))
    {
        return Err("更新ヘルパーの配置が不正です".into());
    }
    ordinary(&dir).map_err(|_| "更新フォルダが不正です")?;
    let plan: Plan = serde_json::from_slice(
        &read_bounded(&dir.join("plan.json"), 8192).map_err(|_| "更新計画を読み取れません")?,
    )
    .map_err(|_| "更新計画が不正です")?;
    if !basename(&plan.target_name) || version(&plan.version)? <= version(CURRENT)? {
        return Err("更新先またはバージョンが不正です".into());
    }
    #[cfg(windows)]
    let parent = {
        let updates = dir.parent().ok_or("更新先が不正です")?;
        let data = updates.parent().ok_or("更新先が不正です")?;
        if updates.file_name().is_none_or(|n| n != "updates")
            || data.file_name().is_none_or(|n| n != "data")
        {
            return Err("data外への更新はできません".into());
        }
        ordinary(updates).map_err(|_| "更新先が不正です")?;
        ordinary(data).map_err(|_| "更新先が不正です")?;
        data.parent().ok_or("更新先が不正です")?
    };
    #[cfg(not(windows))]
    let parent = dir.parent().ok_or("更新先が不正です")?;
    let target = parent.join(&plan.target_name);
    ordinary(&target).map_err(|_| "更新対象が不正です")?;
    // Windows may return a regular path for a process launched with a verbatim
    // path. Compare filesystem identities after the link checks above.
    let expected_root = update_root(&target)?
        .canonicalize()
        .map_err(|_| "更新先を確認できません")?;
    let actual_root = dir
        .parent()
        .unwrap()
        .canonicalize()
        .map_err(|_| "更新先を確認できません")?;
    if expected_root != actual_root {
        return Err("更新先の範囲が不正です".into());
    }
    Ok((dir, target, plan))
}
fn launch(
    executable: &Path,
    arguments: &[&std::ffi::OsStr],
    data_root: Option<&Path>,
) -> io::Result<Child> {
    let mut command = Command::new(executable);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(root) = data_root {
        command
            .env("TEMP", root.join("data/tmp"))
            .env("TMP", root.join("data/tmp"));
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command.spawn()
}
/// Prepare a private transaction and wait until the helper has a handle to its parent.
pub fn prepare(pending: &Pending, bytes: &[u8]) -> Result<(), String> {
    verify(
        bytes,
        &pending.asset.signature,
        &pending.info.version,
        PUBLIC_KEY,
    )?;
    let executable = std::env::current_exe().map_err(|_| "実行ファイルを確認できません")?;
    let target = application(&executable)?;
    ordinary(&target).map_err(|_| "リンクされたアプリは更新できません")?;
    let root = update_root(&target)?;
    let temp = tempfile::Builder::new()
        .prefix(".qc-update-")
        .tempdir_in(&root)
        .map_err(|_| "配置先に書き込めません。手動で更新してください（権限昇格は行いません）")?;
    let dir = temp.path();
    let plan = Plan {
        version: pending.info.version.clone(),
        signature: pending.asset.signature.clone(),
        parent_pid: std::process::id(),
        target_name: target
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("アプリ名を確認できません")?
            .into(),
    };
    write_new(&dir.join("package"), bytes).map_err(|_| "更新ファイルを保存できません")?;
    write_new(
        &dir.join("plan.json"),
        &serde_json::to_vec(&plan).map_err(|_| "更新計画を作成できません")?,
    )
    .map_err(|_| "更新計画を保存できません")?;
    #[cfg(windows)]
    std::fs::copy(&executable, helper_executable(dir))
        .map_err(|_| "更新ヘルパーを準備できません")?;
    #[cfg(not(windows))]
    copy_tree(&target, &dir.join("helper.app")).map_err(|_| "更新ヘルパーを準備できません")?;
    let dir = temp.keep();
    let mut helper = launch(
        &helper_executable(&dir),
        &[std::ffi::OsStr::new(HELPER)],
        target.parent(),
    )
    .map_err(|_| "更新ヘルパーを起動できません")?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(30) {
        if read_bounded(&dir.join("ready"), 32).is_ok() {
            return Ok(());
        }
        if helper
            .try_wait()
            .map_err(|_| "更新ヘルパーを確認できません")?
            .is_some()
        {
            return Err("更新を準備できません。現在のアプリは変更していません".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = helper.kill();
    let _ = helper.wait();
    Err("更新準備がタイムアウトしました。現在のアプリは変更していません".into())
}
/// Replace on one volume while preserving the original as a backup.
pub fn replace(target: &Path, staged: &Path, backup: &Path) -> io::Result<()> {
    ordinary(target)?;
    ordinary(staged)?;
    if std::fs::symlink_metadata(backup).is_ok() {
        return Err(io::Error::other("Backup already exists"));
    }
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::ffi::OsStrExt;
        let target_c =
            std::ffi::CString::new(target.as_os_str().as_bytes()).map_err(io::Error::other)?;
        let staged_c =
            std::ffi::CString::new(staged.as_os_str().as_bytes()).map_err(io::Error::other)?;
        // An atomic exchange keeps a complete application at the install path.
        if unsafe { libc::renamex_np(target_c.as_ptr(), staged_c.as_ptr(), libc::RENAME_SWAP) } != 0
        {
            return Err(io::Error::last_os_error());
        }
        if let Err(error) = std::fs::rename(staged, backup) {
            if unsafe { libc::renamex_np(target_c.as_ptr(), staged_c.as_ptr(), libc::RENAME_SWAP) }
                != 0
            {
                return Err(io::Error::last_os_error());
            }
            return Err(error);
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let wide = |path: &Path| {
            path.as_os_str()
                .encode_wide()
                .chain(Some(0))
                .collect::<Vec<u16>>()
        };
        let target_w = wide(target);
        let staged_w = wide(staged);
        let backup_w = wide(backup);
        let result = unsafe {
            windows_sys::Win32::Storage::FileSystem::ReplaceFileW(
                target_w.as_ptr(),
                staged_w.as_ptr(),
                backup_w.as_ptr(),
                0,
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        if result == 0 {
            let error = io::Error::last_os_error();
            if !target.exists() && backup.exists() {
                std::fs::rename(backup, target)?;
            }
            return Err(error);
        }
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        std::fs::rename(target, backup)?;
        if let Err(error) = std::fs::rename(staged, target) {
            std::fs::rename(backup, target)?;
            return Err(error);
        }
        Ok(())
    }
}
fn execute(dir: &Path, target: &Path, plan: &Plan, public_key: &str) -> Result<(), String> {
    let lock_path = update_root(target)?.join(".quantum-check-update.lock");
    if std::fs::symlink_metadata(&lock_path).is_ok() {
        ordinary(&lock_path).map_err(|_| "更新ロックのリンクは利用できません")?;
    }
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
        .map_err(|_| "更新ロックを取得できません")?;
    lock.try_lock().map_err(|_| "別の更新が実行中です")?;
    let package = read_bounded(&dir.join("package"), MAX_PACKAGE)
        .map_err(|_| "更新ファイルを読み取れません")?;
    verify(&package, &plan.signature, &plan.version, public_key)?;
    #[cfg(windows)]
    let staged = package::windows(&package, dir, &plan.version)?;
    #[cfg(not(windows))]
    let staged = {
        let staged = package::macos(&package, dir)?;
        let output = crate::security::run(
            "/usr/bin/codesign",
            &[
                "--verify",
                "--deep",
                "--strict",
                staged.to_str().ok_or("更新パスが不正です")?,
            ],
            15,
            false,
        )?;
        if !output.success {
            return Err("更新アプリのコード署名検証に失敗しました".into());
        }
        staged
    };
    let parent = Parent::open(plan.parent_pid, &exe_of(target))?;
    write_new(&dir.join("ready"), b"ready").map_err(|_| "更新開始を通知できません")?;
    if !parent.wait(Duration::from_secs(60)) {
        return Err("元のアプリが終了しなかったため更新を中止しました".into());
    }
    let backup = dir.join("previous");
    replace(target, &staged, &backup)
        .map_err(|_| "本体を更新できませんでした。元の本体またはpreviousを確認してください")?;
    let token = dir.file_name().ok_or("更新フォルダ名が不正です")?;
    let mut child = match launch(
        &exe_of(target),
        &[std::ffi::OsStr::new(ACK), token],
        target.parent(),
    ) {
        Ok(child) => child,
        Err(_) => {
            rollback(dir, target, &backup)?;
            return Err("更新後の起動に失敗し、元の版へ戻しました".into());
        }
    };
    let deadline = Instant::now() + Duration::from_secs(45);
    while Instant::now() < deadline {
        if read_bounded(&dir.join("booted"), 32).is_ok() {
            write_new(&dir.join("result"), b"success").map_err(|_| "更新結果を保存できません")?;
            if backup.is_dir() {
                let _ = std::fs::remove_dir_all(&backup);
            } else {
                let _ = std::fs::remove_file(&backup);
            }
            let _ = std::fs::remove_file(dir.join("package"));
            return Ok(());
        }
        if !matches!(child.try_wait(), Ok(None)) {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = child.kill();
    let _ = child.wait();
    rollback(dir, target, &backup)?;
    Err("更新後の画面を確認できず、元の版へ戻しました".into())
}
fn rollback(dir: &Path, target: &Path, backup: &Path) -> Result<(), String> {
    std::fs::rename(target, dir.join("failed"))
        .map_err(|_| "復元できません。previousに元の本体を保持しています")?;
    std::fs::rename(backup, target)
        .map_err(|_| "復元できません。previousに元の本体を保持しています")?;
    write_new(&dir.join("result"), b"rolled-back").map_err(|_| "復元結果を保存できません")?;
    let _ = launch(&exe_of(target), &[], target.parent());
    Ok(())
}
/// Called before Tauri/WebView initialization, so the Windows helper touches no AppData.
pub fn run_helper_if_requested() -> bool {
    if std::env::args_os().nth(1).is_none_or(|a| a != HELPER) {
        return false;
    }
    if let Ok((dir, target, plan)) = from_helper() {
        if execute(&dir, &target, &plan, PUBLIC_KEY).is_err() && !dir.join("result").exists() {
            let _ = write_new(&dir.join("result"), b"failed");
        }
        let _ = write_new(&dir.join("finished"), b"finished");
    }
    true
}
pub fn acknowledge() {
    let args: Vec<_> = std::env::args_os().collect();
    if args.get(1).is_none_or(|a| a != ACK) {
        return;
    }
    let Some(token) = args
        .get(2)
        .and_then(|a| a.to_str())
        .filter(|s| transaction_name(s))
    else {
        return;
    };
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Ok(target) = application(&exe) else {
        return;
    };
    let Ok(root) = update_root(&target) else {
        return;
    };
    let dir = root.join(token);
    if ordinary(&dir).is_err() {
        return;
    }
    let Ok(bytes) = read_bounded(&dir.join("plan.json"), 8192) else {
        return;
    };
    let Ok(plan) = serde_json::from_slice::<Plan>(&bytes) else {
        return;
    };
    if plan.version == CURRENT
        && target.file_name().and_then(|n| n.to_str()) == Some(&plan.target_name)
    {
        let _ = write_new(&dir.join("booted"), b"ready");
    }
}

/// Return only a fixed outcome from this app's own transactions, never paths or logs.
pub fn last_result() -> Option<&'static str> {
    let executable = std::env::current_exe().ok()?;
    let target = application(&executable).ok()?;
    let root = update_root(&target).ok()?;
    let mut latest = None;
    for entry in std::fs::read_dir(root).ok()?.take(2048).flatten() {
        let name = entry.file_name();
        if !name.to_str().is_some_and(transaction_name) || ordinary(&entry.path()).is_err() {
            continue;
        }
        let Ok(bytes) = read_bounded(&entry.path().join("plan.json"), 8192) else {
            continue;
        };
        let Ok(plan) = serde_json::from_slice::<Plan>(&bytes) else {
            continue;
        };
        if target.file_name().and_then(|n| n.to_str()) != Some(&plan.target_name) {
            continue;
        }
        let file = entry.path().join("result");
        let Ok(bytes) = read_bounded(&file, 32) else {
            continue;
        };
        let result = match bytes.as_slice() {
            b"success" => "success",
            b"rolled-back" => "rolled-back",
            b"failed" => "failed",
            _ => continue,
        };
        let Ok(modified) = std::fs::metadata(file).and_then(|meta| meta.modified()) else {
            continue;
        };
        if latest.as_ref().is_none_or(|(time, _)| modified > *time) {
            latest = Some((modified, result));
        }
    }
    latest.map(|(_, result)| result)
}

#[cfg(windows)]
struct Parent(std::os::windows::io::OwnedHandle);
#[cfg(windows)]
impl Parent {
    fn open(pid: u32, expected: &Path) -> Result<Self, String> {
        use std::os::windows::io::{AsRawHandle, FromRawHandle};
        use windows_sys::Win32::System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | 0x00100000, 0, pid);
            if handle.is_null() {
                return Err("元のアプリを確認できません".into());
            }
            let owned = std::os::windows::io::OwnedHandle::from_raw_handle(handle);
            let mut path = vec![0u16; 32768];
            let mut len = path.len() as u32;
            if QueryFullProcessImageNameW(owned.as_raw_handle(), 0, path.as_mut_ptr(), &mut len)
                == 0
            {
                return Err("元のアプリを確認できません".into());
            }
            let actual = PathBuf::from(String::from_utf16_lossy(&path[..len as usize]))
                .canonicalize()
                .map_err(|_| "元のアプリを確認できません")?;
            if actual
                != expected
                    .canonicalize()
                    .map_err(|_| "元のアプリを確認できません")?
            {
                return Err("更新元のプロセスが一致しません".into());
            }
            Ok(Self(owned))
        }
    }
    fn wait(&self, timeout: Duration) -> bool {
        use std::os::windows::io::AsRawHandle;
        unsafe {
            windows_sys::Win32::System::Threading::WaitForSingleObject(
                self.0.as_raw_handle(),
                timeout.as_millis() as u32,
            ) == 0
        }
    }
}
#[cfg(target_os = "macos")]
struct Parent(u32);
#[cfg(target_os = "macos")]
impl Parent {
    fn open(pid: u32, expected: &Path) -> Result<Self, String> {
        let mut buffer = [0u8; 4096];
        let n = unsafe {
            libc::proc_pidpath(pid as i32, buffer.as_mut_ptr().cast(), buffer.len() as u32)
        };
        if n <= 0 {
            return Err("元のアプリを確認できません".into());
        }
        let path = std::ffi::CStr::from_bytes_until_nul(&buffer)
            .map_err(|_| "元のアプリを確認できません")?;
        let actual = PathBuf::from(path.to_str().map_err(|_| "元のアプリを確認できません")?)
            .canonicalize()
            .map_err(|_| "元のアプリを確認できません")?;
        if actual
            != expected
                .canonicalize()
                .map_err(|_| "元のアプリを確認できません")?
        {
            return Err("更新元のプロセスが一致しません".into());
        }
        Ok(Self(pid))
    }
    fn wait(&self, timeout: Duration) -> bool {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if unsafe { libc::kill(self.0 as i32, 0) } != 0 {
                return std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    }
}
#[cfg(not(any(windows, target_os = "macos")))]
struct Parent;
#[cfg(not(any(windows, target_os = "macos")))]
impl Parent {
    fn open(_: u32, _: &Path) -> Result<Self, String> {
        Err("Unsupported OS".into())
    }
    fn wait(&self, _: Duration) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::updates::tests::sign;
    #[cfg(windows)]
    use crate::updates::tests::windows_zip;

    fn fixture(dir: &Path, name: &str, boots: bool) -> PathBuf {
        #[cfg(windows)]
        let target = dir.join(format!("{name}.exe"));
        #[cfg(not(windows))]
        let target = {
            let app = dir.join(format!("{name}.app"));
            std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
            std::fs::write(app.join("Contents/Info.plist"), r#"<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>app.nago.quantumcheck</string><key>CFBundleExecutable</key><string>quantum-check</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleShortVersionString</key><string>1.0.0</string></dict></plist>"#).unwrap();
            app
        };
        let source = dir.join(format!("{name}.rs"));
        let body = r#"
use std::{path::PathBuf, time::Duration};
fn main() {
 let args: Vec<_> = std::env::args().collect();
 if args.get(1).map(String::as_str) == Some("--stay") { std::thread::sleep(Duration::from_secs(120)); return; }
 if args.get(1).map(String::as_str) == Some("--quantum-update-ready") {
  if !BOOTS { std::process::exit(1); }
  let exe = std::env::current_exe().unwrap();
  #[cfg(windows)] let root = exe.parent().unwrap().join("data/updates");
  #[cfg(not(windows))] let root = exe.ancestors().nth(4).unwrap().to_owned();
  let token = args.get(2).unwrap();
  std::fs::write(PathBuf::from(root).join(token).join("booted"), b"ready").unwrap();
  std::thread::sleep(Duration::from_secs(2));
 }
}
"#;
        std::fs::write(&source, format!("const BOOTS: bool = {boots};\n{body}")).unwrap();
        let result = Command::new("rustc")
            .args(["--edition=2021", "--crate-name", "qc_update_fixture", "-o"])
            .arg(exe_of(&target))
            .arg(source)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "fixture compilation: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        #[cfg(not(windows))]
        {
            let result = Command::new("/usr/bin/codesign")
                .args(["--force", "--sign", "-"])
                .arg(&target)
                .output()
                .unwrap();
            assert!(result.status.success(), "fixture signing failed");
        }
        target
    }
    fn package(app: &Path) -> Vec<u8> {
        #[cfg(windows)]
        {
            windows_zip(&std::fs::read(app).unwrap(), "1.0.0")
        }
        #[cfg(not(windows))]
        {
            let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            let mut tar = tar::Builder::new(encoder);
            tar.append_dir_all("Quantum Check.app", app).unwrap();
            tar.into_inner().unwrap().finish().unwrap()
        }
    }
    #[test]
    fn helper_layout_checks_real_storage_and_rejects_changed_targets() {
        let root = tempfile::tempdir().unwrap();
        #[cfg(windows)]
        let target = root.path().join("current.exe");
        #[cfg(not(windows))]
        let target = root.path().join("current.app");
        #[cfg(windows)]
        std::fs::write(&target, b"fixture").unwrap();
        #[cfg(not(windows))]
        std::fs::create_dir(&target).unwrap();
        let updates = update_root(&target).unwrap();
        let dir = tempfile::Builder::new()
            .prefix(".qc-update-")
            .tempdir_in(&updates)
            .unwrap();
        let current = version(CURRENT).unwrap();
        let mut plan = Plan {
            version: format!("{}.{}.{}", current.major, current.minor, current.patch + 1),
            signature: "fixture".into(),
            parent_pid: std::process::id(),
            target_name: target.file_name().unwrap().to_string_lossy().into(),
        };
        let file = dir.path().join("plan.json");
        std::fs::write(&file, serde_json::to_vec(&plan).unwrap()).unwrap();
        let helper = helper_executable(dir.path());
        let (_, resolved, _) = resolve_helper(&helper).unwrap();
        assert_eq!(
            resolved.canonicalize().unwrap(),
            target.canonicalize().unwrap()
        );
        #[cfg(windows)]
        {
            let text = helper.to_str().unwrap();
            let regular = PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(text));
            let (_, resolved, _) = resolve_helper(&regular).unwrap();
            assert_eq!(
                resolved.canonicalize().unwrap(),
                target.canonicalize().unwrap()
            );
        }
        #[cfg(unix)]
        {
            let linked = updates.join(".qc-update-linked");
            std::os::unix::fs::symlink(dir.path(), &linked).unwrap();
            assert!(resolve_helper(&helper_executable(&linked)).is_err());
        }
        plan.target_name = "../outside".into();
        std::fs::write(&file, serde_json::to_vec(&plan).unwrap()).unwrap();
        assert!(resolve_helper(&helper).is_err());
        plan.target_name = target.file_name().unwrap().to_string_lossy().into();
        plan.version = CURRENT.into();
        std::fs::write(&file, serde_json::to_vec(&plan).unwrap()).unwrap();
        assert!(resolve_helper(&helper).is_err());
    }
    #[test]
    fn signed_update_launches_and_failed_start_restores_original() {
        for boots in [true, false] {
            let root = tempfile::tempdir().unwrap();
            let target = fixture(root.path(), "current", true);
            let original = std::fs::read(exe_of(&target)).unwrap();
            let future = fixture(root.path(), "future", boots);
            let bytes = package(&future);
            let (public, signature) = sign(root.path(), &bytes, "1.0.0");
            let updates = update_root(&target).unwrap();
            let dir = tempfile::Builder::new()
                .prefix(".qc-update-")
                .tempdir_in(updates)
                .unwrap();
            write_new(&dir.path().join("package"), &bytes).unwrap();
            let mut parent = Command::new(exe_of(&target)).arg("--stay").spawn().unwrap();
            let plan = Plan {
                version: "1.0.0".into(),
                signature,
                parent_pid: parent.id(),
                target_name: target.file_name().unwrap().to_string_lossy().into(),
            };
            let path = dir.path().to_owned();
            let target_copy = target.clone();
            let worker = std::thread::spawn(move || execute(&path, &target_copy, &plan, &public));
            let start = Instant::now();
            while !dir.path().join("ready").exists()
                && !worker.is_finished()
                && start.elapsed() < Duration::from_secs(15)
            {
                std::thread::sleep(Duration::from_millis(25));
            }
            let ready = dir.path().join("ready").exists();
            let _ = parent.kill();
            let _ = parent.wait();
            let result = worker.join().unwrap();
            assert!(ready, "helper not ready: {result:?}");
            if boots {
                assert!(result.is_ok(), "{result:?}");
                assert_eq!(
                    std::fs::read(dir.path().join("result")).unwrap(),
                    b"success"
                );
                assert!(!dir.path().join("previous").exists());
                std::thread::sleep(Duration::from_secs(3));
            } else {
                assert!(result.is_err());
                assert_eq!(std::fs::read(exe_of(&target)).unwrap(), original);
                assert_eq!(
                    std::fs::read(dir.path().join("result")).unwrap(),
                    b"rolled-back"
                );
            }
        }
    }
}
