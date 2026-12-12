# 公式資料と確認内容

確認日：2026-12-12。バージョン情報は機能検出の代替には使用しない。

|資料|確認内容・実装への反映|
|---|---|
|[Tauri 2](https://v2.tauri.app/)|OS標準WebView、Vanilla TS + Rust構成。|
|[Capabilities](https://v2.tauri.app/security/capabilities/)|ローカルmain限定、固定コマンド許可、外部サイト権限なし。|
|[Microsoft TLS supported groups](https://learn.microsoft.com/ja-jp/windows/win32/secauthn/tls-supported-groups-in-windows-11-24h2-and-later)|x25519_mlkem768はTLS 1.3のハイブリッド方式。有効グループから不在だけで未対応を断定しない。|
|[Enable-TlsEccCurve](https://learn.microsoft.com/en-us/powershell/module/tls/enable-tlsecccurve?view=windowsserver2025-ps)|Position 0は最優先挿入。既に有効なグループを同一コマンドで安全に移動できるかは本文だけでは確認できず、Phase 4前にWindows実測が必要。今回変更処理なし。|
|[OpenSSH PQ](https://www.openssh.org/pq.html)|ML-KEMとNTRU Primeを区別。NTRUのみでもPQC対応。署名と鍵交換は別。|
|[ssh_config manual](https://man.openbsd.org/ssh_config)|最初の値が優先され、Match execは外部コマンドを実行し得る。設定評価を保守的に限定。|
|[Apple quantum-secure cryptography](https://support.apple.com/en-lamr/guide/security/secc7c82e533/web)|macOS 26のURLSession / Network対応はOS全体やすべてのTLSライブラリ対応を意味しない。|
|[Apple WWDC25](https://developer.apple.com/videos/play/wwdc2025/314/)|推奨APIのTLSと従来Secure Transportの違い。公開された一般用のOS全体切替方法を確認できず変更なし。|
|[Cloudflare trace](https://www.cloudflare.com/cdn-cgi/trace)|kexフィールドの存在を確認（調査ツールの通信は利用者のブラウザ実測として使用しない）。IP等は診断結果に取り込まない。フィールド欠落・未知値は判定不能。|
|[macOS signing](https://v2.tauri.app/distribute/sign/macos/)|Developer ID署名・公証手順をBUILDに記載。|
|[Windows signing](https://v2.tauri.app/distribute/sign/windows/)|証明書準備後の署名手順をBUILDに記載。|

[Microsoft WebView2 user data folders](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/user-data-folder)（2026-12-12確認）：明示的なUDF保存先・書き込み権限が必要。Tauri 2.13.0のWebviewWindowBuilder::data_directoryの実装も参照し、Windowsでは実行ファイル隣のdata/webviewを指定する。
