pub mod diagnostics;
pub mod journal;
pub mod models;
pub mod portable;
pub mod security;
pub mod updates;
#[cfg(feature = "desktop")]
mod app {
    use crate::{
        diagnostics,
        models::{DesktopReport, Finding},
    };
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    #[tauri::command]
    fn log_action(
        journal: tauri::State<'_, Result<Option<crate::journal::Journal>, String>>,
        action: crate::journal::Action,
        outcome: crate::journal::Outcome,
        states: Vec<crate::models::State>,
    ) -> Result<bool, String> {
        match journal.inner() {
            Ok(Some(journal)) => {
                journal.record(action, outcome, states)?;
                Ok(true)
            }
            Ok(None) => Ok(false),
            Err(error) => Err(error.clone()),
        }
    }
    #[tauri::command]
    fn frontend_ready() {
        crate::updates::transaction::acknowledge();
        if std::env::var("QUANTUM_CHECK_MEASURE").as_deref() == Ok("1") {
            if let Some(start) = START.get() {
                println!("QUANTUM_CHECK_UI_READY {}", start.elapsed().as_millis());
            }
        }
    }
    struct Busy;
    impl Busy {
        fn acquire() -> Result<Self, String> {
            if BUSY.swap(true, std::sync::atomic::Ordering::SeqCst) {
                return Err("ほかの処理が実行中です".into());
            }
            Ok(Self)
        }
    }
    impl Drop for Busy {
        fn drop(&mut self) {
            BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
        }
    }
    async fn work<T: Send + 'static>(
        f: impl FnOnce() -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let guard = Busy::acquire()?;
        tauri::async_runtime::spawn_blocking(move || {
            let _guard = guard;
            f()
        })
        .await
        .map_err(|_| "診断ワーカーが終了しました".to_string())?
    }
    #[tauri::command]
    async fn diagnose() -> Result<DesktopReport, String> {
        work(|| Ok(diagnostics::diagnose_desktop())).await
    }
    #[tauri::command]
    async fn test_schannel(consent: bool) -> Result<Finding, String> {
        if !consent {
            return Err("通信への同意が必要です".into());
        }
        work(diagnostics::tls::test_schannel).await
    }
    #[tauri::command]
    async fn open_browser_trace(id: String, consent: bool) -> Result<(), String> {
        work(move || diagnostics::browser::open(&id, consent)).await
    }
    #[tauri::command]
    async fn test_browser(id: String, consent: bool) -> Result<Finding, String> {
        work(move || diagnostics::browser::test(&id, consent)).await
    }
    #[tauri::command]
    async fn open_browser_ech(id: String, consent: bool) -> Result<(), String> {
        work(move || diagnostics::browser::open_ech(&id, consent)).await
    }
    #[tauri::command]
    async fn test_browser_ech(id: String, consent: bool) -> Result<Finding, String> {
        work(move || diagnostics::browser::test_ech(&id, consent)).await
    }
    #[tauri::command]
    fn update_preferences() -> Result<crate::updates::Settings, String> {
        let prefs = crate::updates::preferences()?;
        Ok(crate::updates::Settings {
            check_on_startup: prefs.check_on_startup,
            last_result: crate::updates::transaction::last_result(),
        })
    }
    #[tauri::command]
    fn set_update_preferences(check_on_startup: bool) -> Result<(), String> {
        let _guard = Busy::acquire()?;
        crate::updates::save_preferences(check_on_startup)
    }
    #[tauri::command]
    async fn check_update(
        consent: bool,
        state: tauri::State<'_, crate::updates::runtime::Runtime>,
    ) -> Result<Option<crate::updates::Info>, String> {
        if !consent {
            return Err("GitHubへの更新確認に同意してください".into());
        }
        let _guard = Busy::acquire()?;
        crate::updates::runtime::check(&state).await
    }
    #[tauri::command]
    async fn install_update(
        consent: bool,
        app: tauri::AppHandle,
        state: tauri::State<'_, crate::updates::runtime::Runtime>,
        progress: tauri::ipc::Channel<crate::updates::runtime::Progress>,
    ) -> Result<(), String> {
        if !consent {
            return Err("アプリの更新と再起動に同意してください".into());
        }
        let _guard = Busy::acquire()?;
        crate::updates::runtime::install(&state, progress).await?;
        app.exit(0);
        Ok(())
    }
    pub fn run() {
        START.get_or_init(std::time::Instant::now);
        tauri::Builder::default()
            .manage(crate::updates::runtime::Runtime::default())
            .setup(|app| {
                #[cfg(windows)]
                {
                    let data = crate::portable::prepare()?;
                    use tauri::Manager;
                    app.manage(
                        crate::journal::Journal::create(&data)
                            .map(Some)
                            .map_err(|_| {
                                "操作ログを初期化できません。data/logを確認してください".to_string()
                            }),
                    );
                    std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", data.join("webview"));
                    std::env::set_var("TEMP", data.join("tmp"));
                    std::env::set_var("TMP", data.join("tmp"));
                    let config = app.config().app.windows.first().ok_or_else(|| {
                        std::io::Error::other("Missing main window configuration")
                    })?;
                    tauri::WebviewWindowBuilder::from_config(app, config)?
                        .data_directory(data.join("webview"))
                        .build()?;
                }
                #[cfg(not(windows))]
                {
                    use tauri::Manager;
                    app.manage(Ok::<Option<crate::journal::Journal>, String>(None));
                }
                Ok(())
            })
            .invoke_handler(tauri::generate_handler![
                diagnose,
                test_schannel,
                open_browser_trace,
                test_browser,
                test_browser_ech,
                open_browser_ech,
                frontend_ready,
                log_action,
                update_preferences,
                set_update_preferences,
                check_update,
                install_update
            ])
            .build(tauri::generate_context!())
            .unwrap_or_else(|error| {
                eprintln!("Quantum Check initialization failed: {error}");
                #[cfg(windows)]
                crate::portable::show_startup_error();
                std::process::exit(1);
            })
            .run(|_, event| {
                if matches!(
                    event,
                    tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit
                ) {
                    crate::security::shutdown();
                }
            });
    }
}
#[cfg(feature = "desktop")]
pub use app::run;
