//! Cloudflare-specific SNI observation, independent of PQC key exchange.
use crate::models::{Finding, State};
pub const TRACE: &str = "https://crypto.cloudflare.com/cdn-cgi/trace";

pub fn parse_trace(text: &str) -> Finding {
    if text.len() > 65536 {
        return Finding::unknown("入力が長すぎるためECHを判定できません");
    }
    let values: Vec<_> = text
        .lines()
        .filter_map(|line| line.trim().strip_prefix("sni="))
        .collect();
    if values.len() != 1 {
        return Finding::unknown("sniフィールドがないか重複しているためECHを判定できません");
    }
    match values[0].trim() {
        "encrypted" => Finding::new(State::Confirmed, "この接続で接続先名の暗号化（ECH）を確認しました。耐量子暗号とは別の判定です", vec![]),
        "plaintext" => Finding::new(State::Classical, "この接続では接続先名が平文です。DNS・接続先・ポリシー等にも依存するため、ブラウザのECH非対応を意味しません", vec![]),
        _ => Finding::unknown("未知のsni値のためECHを判定できません"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ech_is_independent_of_key_exchange_and_drops_private_fields() {
        let finding = parse_trace("ip=192.0.2.1\nkex=X25519\nsni=encrypted");
        assert_eq!(finding.state, State::Confirmed);
        assert!(!serde_json::to_string(&finding)
            .unwrap()
            .contains("192.0.2.1"));
        assert_eq!(
            parse_trace("kex=X25519MLKEM768\nsni=plaintext").state,
            State::Classical
        );
        for text in [
            "",
            "kex=X25519MLKEM768",
            "sni=",
            "sni=unknown",
            "sni=off",
            "sni=encrypted\nsni=plaintext",
            &"x".repeat(65537),
        ] {
            assert_eq!(parse_trace(text).state, State::Unknown);
        }
    }
}
