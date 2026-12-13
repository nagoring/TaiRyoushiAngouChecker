//! Fixed diagnostic commands against a dedicated, short-lived local browser.
use super::{BrowserCheck, Finding, PrivateProfile};
use crate::security::BrowserSession;
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    time::{Duration, Instant},
};
use tungstenite::{Message, WebSocket};

struct Channel {
    socket: WebSocket<TcpStream>,
    next: u64,
    deadline: Instant,
}
impl Channel {
    fn connect(url: &str, port: u16, deadline: Instant) -> Result<Self, String> {
        let prefix = format!("ws://127.0.0.1:{port}/");
        if !url.starts_with(&prefix) || url.contains(['\r', '\n', '#']) {
            return Err("診断用接続先が不正です".into());
        }
        let stream =
            TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_secs(1))
                .map_err(|_| "ブラウザの自動取得接続に失敗しました")?;
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .map_err(|_| "接続設定に失敗しました")?;
        stream
            .set_write_timeout(Some(Duration::from_secs(3)))
            .map_err(|_| "接続設定に失敗しました")?;
        let config = tungstenite::protocol::WebSocketConfig::default()
            .max_message_size(Some(128 * 1024))
            .max_frame_size(Some(128 * 1024));
        let (socket, _) = tungstenite::client::client_with_config(url, stream, Some(config))
            .map_err(|_| "ブラウザとの自動取得接続を開始できません")?;
        Ok(Self {
            socket,
            next: 0,
            deadline,
        })
    }
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.next += 1;
        let id = self.next;
        self.socket
            .send(Message::Text(
                json!({"id":id,"method":method,"params":params})
                    .to_string()
                    .into(),
            ))
            .map_err(|_| "ブラウザへ診断指示を送信できません")?;
        loop {
            let remaining = self
                .deadline
                .checked_duration_since(Instant::now())
                .ok_or("ブラウザの自動取得がタイムアウトしました")?;
            self.socket
                .get_mut()
                .set_read_timeout(Some(remaining.min(Duration::from_secs(15))))
                .map_err(|_| "接続設定に失敗しました")?;
            let message = self.socket.read().map_err(|_| {
                "ブラウザの応答を取得できませんでした（接続切断またはタイムアウト）"
            })?;
            if let Message::Text(text) = message {
                let value: Value =
                    serde_json::from_str(&text).map_err(|_| "ブラウザの応答形式が不明です")?;
                if value["id"].as_u64() != Some(id) {
                    continue;
                }
                if value.get("error").is_some() || value["type"] == "error" {
                    return Err("ブラウザが自動取得の指示を実行できませんでした。接続・管理ポリシーを確認してください".into());
                }
                return Ok(value["result"].clone());
            }
        }
    }
}

fn page_socket(port: u16) -> Option<String> {
    let mut stream =
        TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(150))
            .ok()?;
    stream
        .set_read_timeout(Some(Duration::from_millis(300)))
        .ok()?;
    stream
        .set_write_timeout(Some(Duration::from_millis(300)))
        .ok()?;
    write!(
        stream,
        "GET /json/list HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .ok()?;
    let mut bytes = Vec::new();
    let _ = stream.take(65537).read_to_end(&mut bytes);
    if bytes.len() > 65536 {
        return None;
    }
    let text = std::str::from_utf8(&bytes).ok()?;
    let (headers, body) = text.split_once("\r\n\r\n")?;
    if !headers.starts_with("HTTP/1.1 200 ") {
        return None;
    }
    let pages: Value = serde_json::from_str(body).ok()?;
    pages
        .as_array()?
        .iter()
        .find(|page| page["type"] == "page")?["webSocketDebuggerUrl"]
        .as_str()
        .map(str::to_string)
}

pub(super) fn run(
    path: &std::path::Path,
    destination: &str,
    firefox: bool,
    cloudflare: bool,
    kind: super::TraceKind,
) -> Result<BrowserCheck, String> {
    let profile = PrivateProfile::create()?;
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .map_err(|_| "自動取得用のローカル接続を準備できません")?;
    let port = listener
        .local_addr()
        .map_err(|_| "接続先を確認できません")?
        .port();
    let port_arg = format!("--remote-debugging-port={port}");
    let profile_arg = format!("--user-data-dir={}", profile.path.display());
    let profile_path = profile.path.to_string_lossy().to_string();
    if firefox {
        // Only this new profile is configured. Do not inherit a normal profile.
        std::fs::write(profile.path.join("user.js"), FIREFOX_PREFS)
            .map_err(|_| "診断用Firefox設定を作成できません")?;
    }
    let args = if firefox {
        vec![
            "--headless",
            "--no-remote",
            "--profile",
            &profile_path,
            &port_arg,
            "about:blank",
        ]
    } else {
        vec![
            "--headless",
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-background-networking",
            "--disable-component-update",
            "--disable-sync",
            "--disable-extensions",
            "--disable-breakpad",
            "--disable-crash-reporter",
            "--metrics-recording-only",
            "--disable-features=OptimizationHints,MediaRouter",
            if cloudflare {
                kind.resolver_rules()
            } else {
                "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"
            },
            "--remote-debugging-address=127.0.0.1",
            &port_arg,
            &profile_arg,
            "about:blank",
        ]
    };
    #[cfg(target_os = "macos")]
    let args = {
        let mut args = args;
        if !firefox {
            args.push("--use-mock-keychain");
        }
        args
    };
    drop(listener);
    #[cfg(windows)]
    let browser = BrowserSession::start(path, &args)?;
    #[cfg(target_os = "macos")]
    let browser = BrowserSession::start_application(path, &args)?;
    let deadline = Instant::now() + Duration::from_secs(25);
    let result = (|| {
        let mut channel = loop {
            if !browser.running() {
                return Err(
                    "診断用ブラウザが終了しました。管理ポリシー等を確認してください".into(),
                );
            }
            if Instant::now() >= deadline {
                return Err(
                    "ブラウザの自動取得を開始できませんでした（接続待ちタイムアウト）".into(),
                );
            }
            let url = if firefox {
                Some(format!("ws://127.0.0.1:{port}/session"))
            } else {
                page_socket(port)
            };
            if let Some(url) = url {
                if let Ok(channel) = Channel::connect(&url, port, deadline) {
                    break channel;
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let context = if firefox {
            channel.call(
                "session.new",
                json!({"capabilities":{"alwaysMatch":{"acceptInsecureCerts":false}}}),
            )?;
            let created = channel.call("browsingContext.create", json!({"type":"tab"}))?;
            created["context"]
                .as_str()
                .ok_or("診断用タブを作成できません")?
                .to_string()
        } else {
            String::new()
        };
        let navigation = if firefox {
            channel.call(
                "browsingContext.navigate",
                json!({"context":context,"url":destination,"wait":"complete"}),
            )?
        } else {
            channel.call("Page.navigate", json!({"url":destination}))?
        };
        if let Some(error) = navigation["errorText"].as_str() {
            return Ok(BrowserCheck::failure(
                super::page_load_error(error).unwrap_or_else(|| {
                    Finding::unknown(
                        "チェック先への接続に失敗しました。暗号機能の未対応を意味しません",
                    )
                }),
            ));
        }
        // Return only kex and sni from the same loaded page. Never transfer IP, cookies, history or page text.
        let expression = format!("(() => {{ if (location.href !== {} || document.readyState !== 'complete') return null; const p = document.querySelectorAll('pre'); if (p.length !== 1 || p[0].textContent.length > 65536) return ''; return p[0].textContent.split(/\\r?\\n/).filter(s => s.startsWith('kex=') || s.startsWith('sni=')).join('\\n'); }})()", serde_json::to_string(destination).map_err(|_| "診断URLが不正です")?);
        loop {
            if Instant::now() >= deadline {
                return Err("診断ページの読み込みがタイムアウトしました".into());
            }
            let evaluated = if firefox {
                channel.call("script.evaluate", json!({"expression":expression,"target":{"context":context},"awaitPromise":false,"resultOwnership":"none"}))?
            } else {
                channel.call(
                    "Runtime.evaluate",
                    json!({"expression":expression,"returnByValue":true}),
                )?
            };
            if let Some(trace) = evaluated["result"]["value"].as_str() {
                return Ok(BrowserCheck::parse_trace(trace)
                    .context("自動確認（一時環境・普段のプロファイルと拡張機能は不使用）"));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    })();
    browser.close()?;
    profile.cleanup()?;
    result
}

const FIREFOX_PREFS: &str = r#"
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("browser.startup.page", 0);
user_pref("browser.startup.homepage", "about:blank");
user_pref("browser.newtabpage.enabled", false);
user_pref("browser.aboutwelcome.enabled", false);
user_pref("browser.tabs.warnOnClose", false);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("datareporting.healthreport.uploadEnabled", false);
user_pref("toolkit.telemetry.enabled", false);
user_pref("toolkit.telemetry.unified", false);
user_pref("toolkit.telemetry.server", "");
user_pref("app.update.auto", false);
user_pref("app.normandy.enabled", false);
user_pref("app.shield.optoutstudies.enabled", false);
user_pref("extensions.update.enabled", false);
user_pref("extensions.systemAddon.update.enabled", false);
user_pref("browser.safebrowsing.downloads.enabled", false);
user_pref("browser.safebrowsing.malware.enabled", false);
user_pref("browser.safebrowsing.phishing.enabled", false);
user_pref("network.captive-portal-service.enabled", false);
user_pref("network.connectivity-service.enabled", false);
user_pref("network.prefetch-next", false);
user_pref("network.dns.disablePrefetch", true);
user_pref("network.trr.mode", 5);
user_pref("network.proxy.type", 1);
user_pref("network.proxy.http", "127.0.0.1");
user_pref("network.proxy.http_port", 9);
user_pref("network.proxy.ssl", "127.0.0.1");
user_pref("network.proxy.ssl_port", 9);
user_pref("network.proxy.no_proxies_on", "www.cloudflare.com,127.0.0.1,localhost");
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_rejects_non_loopback_endpoints() {
        for url in [
            "ws://example.com:42/session",
            "ws://127.0.0.1:43/session",
            "ws://127.0.0.1:42@evil/session",
        ] {
            assert!(Channel::connect(url, 42, Instant::now() + Duration::from_secs(1)).is_err());
        }
    }

    #[test]
    fn channel_matches_response_ids_and_does_not_expose_protocol_errors() {
        for fail in [false, true] {
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            let server = std::thread::spawn(move || {
                let (stream, _) = listener.accept().unwrap();
                let mut socket = tungstenite::accept(stream).unwrap();
                let request: Value =
                    serde_json::from_str(socket.read().unwrap().to_text().unwrap()).unwrap();
                socket
                    .send(Message::Text(
                        json!({"id":999,"result":{"value":"wrong"}})
                            .to_string()
                            .into(),
                    ))
                    .unwrap();
                let reply = if fail {
                    json!({"id":request["id"],"error":{"message":"secret 192.0.2.1"}})
                } else {
                    json!({"id":request["id"],"result":{"value":"kex=X25519MLKEM768"}})
                };
                socket
                    .send(Message::Text(reply.to_string().into()))
                    .unwrap();
            });
            let mut channel = Channel::connect(
                &format!("ws://127.0.0.1:{port}/session"),
                port,
                Instant::now() + Duration::from_secs(3),
            )
            .unwrap();
            let result = channel.call("fixed.test", json!({}));
            if fail {
                let error = result.unwrap_err();
                assert!(!error.contains("secret"));
                assert!(!error.contains("192.0.2.1"));
            } else {
                assert_eq!(result.unwrap()["value"], "kex=X25519MLKEM768");
            }
            server.join().unwrap();
        }
    }
}
