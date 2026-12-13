//! Safari WebDriver uses Apple's isolated automation windows, never Apple Events.
//! Remote Automation must already be enabled by the user; never enable it here.
use crate::{models::Finding, security::BrowserSession};
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    time::{Duration, Instant},
};

const SETUP: &str = "Safariの自動確認を開始できません。Safariの開発者設定で「リモートオートメーションを許可」が有効か確認するか、手動確認をご利用ください。アプリは設定を変更しません";

fn request(port: u16, method: &str, path: &str, body: Value) -> Result<Value, String> {
    let mut stream =
        TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_secs(1))
            .map_err(|_| SETUP)?;
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .map_err(|_| SETUP)?;
    stream
        .set_write_timeout(Some(Duration::from_secs(2)))
        .map_err(|_| SETUP)?;
    let body = body.to_string();
    write!(stream, "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).map_err(|_| SETUP)?;
    let mut bytes = Vec::new();
    // WebDriver sends Content-Length. Avoid waiting for a keep-alive connection to close.
    loop {
        let mut chunk = [0; 4096];
        let n = stream
            .read(&mut chunk)
            .map_err(|_| "Safariの応答がタイムアウトしました")?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&chunk[..n]);
        if bytes.len() > 65536 {
            return Err("Safariの応答が大きすぎます".into());
        }
        if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            let headers = std::str::from_utf8(&bytes[..end]).map_err(|_| SETUP)?;
            let length = headers
                .lines()
                .filter_map(|line| line.split_once(':'))
                .find(|(key, _)| key.eq_ignore_ascii_case("Content-Length"))
                .and_then(|(_, value)| value.trim().parse::<usize>().ok())
                .ok_or(SETUP)?;
            if length > 65536 {
                return Err("Safariの応答が大きすぎます".into());
            }
            if bytes.len() >= end + 4 + length {
                break;
            }
        }
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| SETUP)?;
    let (headers, body) = text.split_once("\r\n\r\n").ok_or(SETUP)?;
    let response: Value = serde_json::from_str(body).map_err(|_| SETUP)?;
    if !headers.starts_with("HTTP/1.1 200 ") || response["value"].get("error").is_some() {
        // Do not propagate driver messages that may contain page content or IPs.
        return Err(SETUP.into());
    }
    Ok(response["value"].clone())
}

struct Session {
    port: u16,
    id: String,
}
impl Session {
    fn call(&self, suffix: &str, body: Value) -> Result<Value, String> {
        request(
            self.port,
            "POST",
            &format!("/session/{}/{suffix}", self.id),
            body,
        )
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = request(
            self.port,
            "DELETE",
            &format!("/session/{}", self.id),
            json!({}),
        );
    }
}

pub(super) fn run(kind: super::TraceKind) -> Result<Finding, String> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|_| SETUP)?;
    let port = listener.local_addr().map_err(|_| SETUP)?.port();
    drop(listener);
    let port_arg = port.to_string();
    let driver = BrowserSession::start(
        std::path::Path::new("/usr/bin/safaridriver"),
        &["--port", &port_arg],
    )?;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if !driver.running() || Instant::now() >= deadline {
            return Err(SETUP.into());
        }
        if TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(100))
            .is_ok()
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let created = request(
        port,
        "POST",
        "/session",
        json!({"capabilities":{"alwaysMatch":{"browserName":"safari","acceptInsecureCerts":false}}}),
    )?;
    let id = created["sessionId"]
        .as_str()
        .filter(|id| {
            !id.is_empty()
                && id.len() <= 128
                && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        .ok_or(SETUP)?
        .to_owned();
    let session = Session { port, id };
    session.call("timeouts", json!({"pageLoad":12000,"script":5000}))?;
    session.call("url", json!({"url":kind.destination()}))?;
    let expression = format!("if (location.href !== {}) return null; const p = document.querySelectorAll('pre'); if (p.length !== 1 || p[0].textContent.length > 65536) return null; return p[0].textContent.split(/\\r?\\n/).filter(s => s.startsWith('{}')).join('\\n');", serde_json::to_string(kind.destination()).map_err(|_| SETUP)?, kind.field());
    let value = session.call("execute/sync", json!({"script":expression,"args":[]}))?;
    let mut finding = kind.parse(value.as_str().unwrap_or(""));
    finding.detail = format!(
        "Safari自動確認（専用のオートメーション環境）：{}。普段のウィンドウとは別の結果です",
        finding.detail
    );
    Ok(finding)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn webdriver_protocol_discards_error_details() {
        for fail in [false, true] {
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            let server = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                use std::io::{BufRead, BufReader};
                let mut reader = BufReader::new(&mut stream);
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                assert_eq!(line, "POST /session HTTP/1.1\r\n");
                let mut length = None;
                loop {
                    line.clear();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" {
                        break;
                    }
                    if let Some(value) = line.strip_prefix("Content-Length:") {
                        length = Some(value.trim().parse::<usize>().unwrap());
                    }
                }
                let mut body = vec![0; length.unwrap()];
                reader.read_exact(&mut body).unwrap();
                drop(reader);
                let body = if fail {
                    r#"{"value":{"error":"session not created","message":"secret 192.0.2.1"}}"#
                } else {
                    r#"{"value":{"sessionId":"fixture-session"}}"#
                };
                write!(
                    stream,
                    "HTTP/1.1 {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    if fail {
                        "500 Internal Server Error"
                    } else {
                        "200 OK"
                    },
                    body.len()
                )
                .unwrap();
            });
            let response = request(port, "POST", "/session", json!({}));
            if fail {
                let error = response.unwrap_err();
                assert!(!error.contains("192.0.2.1"));
                assert!(!error.contains("secret"));
                assert!(error.contains("手動確認"));
            } else {
                assert_eq!(response.unwrap()["sessionId"], "fixture-session");
            }
            server.join().unwrap();
        }
    }
}
