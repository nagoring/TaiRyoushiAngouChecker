//! Windows portable storage. Never fall back to AppData or the system temp folder.
use std::{
    io,
    path::{Path, PathBuf},
};

pub(crate) fn contained_directory(root: &Path, name: &str) -> io::Result<PathBuf> {
    let path = root.join(name);
    match std::fs::symlink_metadata(&path) {
        Ok(meta) => {
            #[cfg(windows)]
            let linked = {
                use std::os::windows::fs::MetadataExt;
                meta.file_attributes() & 0x400 != 0
            };
            #[cfg(not(windows))]
            let linked = meta.file_type().is_symlink();
            if linked || !meta.is_dir() {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "Portable data must be a regular directory",
                ));
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => std::fs::create_dir(&path)?,
        Err(e) => return Err(e),
    }
    let resolved = path.canonicalize()?;
    if !resolved.starts_with(root) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Portable data is outside the application folder",
        ));
    }
    Ok(resolved)
}

pub fn prepare_at(executable_directory: &Path) -> io::Result<PathBuf> {
    use std::io::Write;
    let root = executable_directory.canonicalize()?;
    let data = contained_directory(&root, "data")?;
    let temp = contained_directory(&data, "tmp")?;
    contained_directory(&data, "webview")?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let probe = temp.join(format!("write-check-{}-{nonce}", std::process::id()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&probe)?;
    let result = file.write_all(b"portable write check");
    drop(file);
    std::fs::remove_file(probe)?;
    result?;
    Ok(data)
}

#[cfg(windows)]
pub fn prepare() -> io::Result<PathBuf> {
    let executable = std::env::current_exe()?;
    prepare_at(
        executable
            .parent()
            .ok_or_else(|| io::Error::other("Executable folder unavailable"))?,
    )
}

pub fn temporary_directory() -> io::Result<PathBuf> {
    #[cfg(windows)]
    {
        Ok(prepare()?.join("tmp"))
    }
    #[cfg(not(windows))]
    {
        Ok(std::env::temp_dir())
    }
}

#[cfg(all(windows, feature = "desktop"))]
pub fn show_startup_error() {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(
            hwnd: *mut std::ffi::c_void,
            text: *const u16,
            caption: *const u16,
            flags: u32,
        ) -> i32;
    }
    let text: Vec<u16> = "起動できませんでした。ZIPをすべて展開し、書き込み可能な通常のフォルダから実行してください。dataフォルダがリンクや読み取り専用の場合は起動しません。既存のMicrosoft Edge WebView2 Runtimeも必要です。本アプリはランタイムの自動インストールや別フォルダへの保存を行いません。\0".encode_utf16().collect();
    let title: Vec<u16> = "Quantum Check\0".encode_utf16().collect();
    // Both UTF-16 buffers remain alive and NUL-terminated for this synchronous call.
    unsafe {
        MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), 0x10);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn root() -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("qc-portable-test-{}-{stamp}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        root
    }
    #[test]
    fn contains_storage_and_removes_probe() {
        let root = root();
        let data = prepare_at(&root).unwrap();
        assert_eq!(data, root.canonicalize().unwrap().join("data"));
        assert!(data.join("webview").is_dir());
        assert_eq!(std::fs::read_dir(data.join("tmp")).unwrap().count(), 0);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn invalid_storage_fails_without_fallback() {
        let root = root();
        std::fs::write(root.join("data"), b"not a directory").unwrap();
        assert!(prepare_at(&root).is_err());
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn refuses_data_symlink_without_writing_target() {
        let root = root();
        let outside = std::env::temp_dir().join(format!(
            "qc-outside-{}",
            root.file_name().unwrap().to_string_lossy()
        ));
        std::fs::create_dir(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, root.join("data")).unwrap();
        assert!(prepare_at(&root).is_err());
        assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);
        std::fs::remove_dir_all(root).unwrap();
        std::fs::remove_dir(outside).unwrap();
    }
}
