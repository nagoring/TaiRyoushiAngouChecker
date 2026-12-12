use super::*;
use std::{sync::Mutex, time::Duration};
use tauri::ipc::Channel;

#[derive(Default)]
pub struct Runtime {
    pub pending: Mutex<Option<Pending>>,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub phase: &'static str,
    pub downloaded: usize,
    pub total: Option<u64>,
}

fn allowed(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none_or(|p| p == 443)
        && match url.host_str() {
            Some("github.com") => url.path().starts_with(REPOSITORY),
            Some("release-assets.githubusercontent.com") => true,
            _ => false,
        }
}
async fn download(
    url: &str,
    limit: usize,
    progress: Option<&Channel<Progress>>,
) -> Result<Vec<u8>, String> {
    let initial = reqwest::Url::parse(url).map_err(|_| "更新URLが不正です")?;
    if !allowed(&initial) {
        return Err("更新の通信先が許可されていません".into());
    }
    let policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 5 || !allowed(attempt.url()) {
            attempt.stop()
        } else {
            attempt.follow()
        }
    });
    let client = reqwest::Client::builder()
        .https_only(true)
        .no_proxy()
        .redirect(policy)
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(if limit <= 128 * 1024 {
            15
        } else {
            120
        }))
        .user_agent(concat!("Quantum-Check/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| "更新用HTTPS接続を準備できません")?;
    let mut response = client
        .get(initial)
        .send()
        .await
        .map_err(|_| "更新先へ接続できません。ネットワークを確認してください")?;
    if !response.status().is_success() {
        return Err(
            "更新情報または更新ファイルを取得できません。公開状況を確認してください".into(),
        );
    }
    let total = response.content_length();
    if total.is_some_and(|n| n > limit as u64) {
        return Err("更新データが大きすぎます".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "更新のダウンロードが中断されました")?
    {
        if bytes.len().saturating_add(chunk.len()) > limit {
            return Err("更新データが大きすぎます".into());
        }
        bytes.extend_from_slice(&chunk);
        if let Some(progress) = progress {
            let _ = progress.send(Progress {
                phase: "downloading",
                downloaded: bytes.len(),
                total,
            });
        }
    }
    Ok(bytes)
}
pub async fn check(state: &Runtime) -> Result<Option<Info>, String> {
    *state
        .pending
        .lock()
        .map_err(|_| "更新の状態を取得できません")? = None;
    let bytes = download(ENDPOINT, 128 * 1024, None).await?;
    let pending = select(&bytes, CURRENT, platform())?;
    let info = pending.as_ref().map(|p| p.info.clone());
    *state
        .pending
        .lock()
        .map_err(|_| "更新の状態を保存できません")? = pending;
    Ok(info)
}
pub async fn install(state: &Runtime, progress: Channel<Progress>) -> Result<(), String> {
    let pending = state
        .pending
        .lock()
        .map_err(|_| "更新の状態を取得できません")?
        .take()
        .ok_or("先に更新を確認してください")?;
    let bytes = download(&pending.asset.url, MAX_PACKAGE, Some(&progress)).await?;
    let _ = progress.send(Progress {
        phase: "verifying",
        downloaded: bytes.len(),
        total: Some(bytes.len() as u64),
    });
    // Run file operations and helper readiness checks off the async runtime thread.
    tauri::async_runtime::spawn_blocking(move || transaction::prepare(&pending, &bytes))
        .await
        .map_err(|_| "更新処理が中断されました")??;
    let _ = progress.send(Progress {
        phase: "restarting",
        downloaded: 0,
        total: None,
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn redirects_cannot_leave_github_distribution_or_send_credentials() {
        for value in [
            ENDPOINT,
            "https://release-assets.githubusercontent.com/github-production-release-asset/fixture",
        ] {
            assert!(allowed(&reqwest::Url::parse(value).unwrap()));
        }
        for value in [
            "http://github.com/nagoring/TaiRyoushiAngouChecker/releases/latest/download/latest.json",
            "https://github.com.evil.example/nagoring/TaiRyoushiAngouChecker/releases/",
            "https://github.com/other/repository/releases/",
            "https://user:password@github.com/nagoring/TaiRyoushiAngouChecker/releases/",
            "https://release-assets.githubusercontent.com:8443/asset",
            "file:///tmp/update",
        ] { assert!(!allowed(&reqwest::Url::parse(value).unwrap()), "{value}"); }
    }
}
