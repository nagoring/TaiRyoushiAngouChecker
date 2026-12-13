//! Fixed diagnostic browser launches through macOS LaunchServices.
use super::{Arc, Mutex, OnceLock, Ordering, EXITING};
use std::{ffi::CString, path::Path};

static APPS: OnceLock<Mutex<Vec<Arc<Mutex<usize>>>>> = OnceLock::new();
unsafe extern "C" {
    fn qc_browser_app_launch(
        bundle: *const std::ffi::c_char,
        executable: *const std::ffi::c_char,
        args: *const std::ffi::c_char,
    ) -> *mut std::ffi::c_void;
    fn qc_browser_app_running(app: *mut std::ffi::c_void) -> i32;
    fn qc_browser_app_stop(app: *mut std::ffi::c_void) -> i32;
    fn qc_browser_app_release(app: *mut std::ffi::c_void);
}
pub(super) struct Application(Arc<Mutex<usize>>);
impl Application {
    pub(super) fn start(executable: &Path, args: &[&str]) -> Result<Self, String> {
        let macos = executable.parent().ok_or("ブラウザの起動パスが不正です")?;
        let contents = macos.parent().ok_or("ブラウザの起動パスが不正です")?;
        let bundle = contents.parent().ok_or("ブラウザの起動パスが不正です")?;
        if macos.file_name() != Some(std::ffi::OsStr::new("MacOS"))
            || contents.file_name() != Some(std::ffi::OsStr::new("Contents"))
            || bundle.extension() != Some(std::ffi::OsStr::new("app"))
        {
            return Err("ブラウザの起動パスが不正です".into());
        }
        let c_path = |p: &Path| {
            CString::new(p.to_string_lossy().as_bytes()).map_err(|_| "ブラウザの起動パスが不正です")
        };
        let bundle = c_path(bundle)?;
        let executable = c_path(executable)?;
        let args = CString::new(serde_json::to_string(args).map_err(|_| "起動引数が不正です")?)
            .map_err(|_| "起動引数が不正です")?;
        if EXITING.load(Ordering::SeqCst) {
            return Err("アプリ終了中".into());
        }
        let raw =
            unsafe { qc_browser_app_launch(bundle.as_ptr(), executable.as_ptr(), args.as_ptr()) };
        if raw.is_null() {
            return Err("macOS標準の方法で診断用ブラウザを安全に起動できませんでした。権限を変更せず手動確認をご利用ください".into());
        }
        let app = Self(Arc::new(Mutex::new(raw as usize)));
        {
            let mut registry = APPS
                .get_or_init(Default::default)
                .lock()
                .map_err(|_| "プロセス管理エラー")?;
            if EXITING.load(Ordering::SeqCst) {
                return Err("アプリ終了中".into());
            }
            registry.push(app.0.clone());
        }
        Ok(app)
    }
    pub(super) fn running(&self) -> bool {
        !EXITING.load(Ordering::SeqCst)
            && self.0.lock().is_ok_and(|raw| {
                *raw != 0 && unsafe { qc_browser_app_running(*raw as *mut _) } != 0
            })
    }
    pub(super) fn close(&self) -> Result<(), String> {
        let raw = self.0.lock().map_err(|_| "プロセス管理エラー")?;
        if *raw == 0 || unsafe { qc_browser_app_stop(*raw as *mut _) } != 0 {
            Ok(())
        } else {
            Err("診断用ブラウザの終了を確認できません。一時データの削除を中止しました".into())
        }
    }
}
impl Drop for Application {
    fn drop(&mut self) {
        if let Ok(mut raw) = self.0.lock() {
            if *raw != 0 {
                unsafe {
                    qc_browser_app_stop(*raw as *mut _);
                    qc_browser_app_release(*raw as *mut _);
                }
                *raw = 0;
            }
        }
        if let Ok(mut registry) = APPS.get_or_init(Default::default).lock() {
            registry.retain(|app| !Arc::ptr_eq(app, &self.0));
        }
    }
}
pub(super) fn shutdown() {
    let apps = APPS
        .get_or_init(Default::default)
        .lock()
        .map(|apps| apps.clone())
        .unwrap_or_default();
    for app in apps {
        if let Ok(raw) = app.lock() {
            if *raw != 0 {
                unsafe {
                    qc_browser_app_stop(*raw as *mut _);
                }
            }
        }
    }
}
