//! Offline regression harness for launches from a GUI application.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(all(windows, debug_assertions))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data = quantum_check_lib::portable::prepare()?;
    let webview_environment = std::env::args().any(|arg| arg == "--webview-env");
    if webview_environment {
        std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", data.join("webview"));
    }
    std::env::set_var("TEMP", data.join("tmp"));
    std::env::set_var("TMP", data.join("tmp"));
    let start = std::time::Instant::now();
    let http = std::env::args().any(|arg| arg == "--http");
    let id = if std::env::args().any(|arg| arg == "--firefox") {
        "firefox"
    } else {
        "edge"
    };
    let result = if http {
        quantum_check_lib::diagnostics::browser::probe_local_http(id)
    } else {
        quantum_check_lib::diagnostics::browser::probe_local_fixture(id)
    };
    let record = serde_json::json!({
        "fixture": if http { "delayed local HTTP" } else { "local data page" },
        "browser": id,
        "webviewEnvironment": webview_environment,
        "elapsedMs": start.elapsed().as_millis(),
        "result": result,
    });
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(data.join(format!("local-browser-probe-{stamp}.json")))?;
    serde_json::to_writer(file, &record)?;
    Ok(())
}

#[cfg(not(all(windows, debug_assertions)))]
fn main() {}
