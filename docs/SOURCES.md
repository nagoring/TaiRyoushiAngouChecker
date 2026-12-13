# 公式資料と確認内容

確認日：2026-12-13。バージョン情報は機能検出の代替には使用しない。

|資料|確認内容・実装への反映|
|---|---|
|[Tauri 2](https://v2.tauri.app/)|OS標準WebView、Vanilla TS + Rust構成。|
|[Capabilities](https://v2.tauri.app/security/capabilities/)|ローカルmain限定、固定コマンド許可、外部サイト権限なし。|
|[Microsoft TLS supported groups](https://learn.microsoft.com/ja-jp/windows/win32/secauthn/tls-supported-groups-in-windows-11-24h2-and-later)|x25519_mlkem768はTLS 1.3のハイブリッド方式。有効グループから不在だけで未対応を断定しない。|
|[Enable-TlsEccCurve](https://learn.microsoft.com/en-us/powershell/module/tls/enable-tlsecccurve?view=windowsserver2025-ps)|Position 0は最優先挿入。既に有効なグループを同一コマンドで安全に移動できるかは本文だけでは確認できず、Phase 4前にWindows実測が必要。今回変更処理なし。|
|[Disable-TlsEccCurve](https://learn.microsoft.com/en-us/powershell/module/tls/disable-tlsecccurve?view=windowsserver2025-ps)|手動案内の戻し方は、変更前に存在せず今回追加した方式だけを取り除く場合に限定。アプリからは実行しない。|
|[Manage TLS](https://learn.microsoft.com/en-us/windows-server/security/tls/manage-tls)|Windows側の手動設定と再起動の案内。既存方式と元のポリシー状態を保存・復元する。レジストリの直接編集で回避する手順は提供しない。|
|[ECC Curve Order policy](https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-admx-ciphersuiteorder)|手動設定ガイドでレジストリへの影響と対応するポリシー保存先を明示。設定変更はアプリが実行せず、利用者がWindows側で行う。|
|[OpenSSH PQ](https://www.openssh.org/pq.html)|ML-KEMとNTRU Primeを区別。NTRUのみでもPQC対応。署名と鍵交換は別。|
|[ssh_config manual](https://man.openbsd.org/ssh_config)|最初の値が優先され、Match execは外部コマンドを実行し得る。設定評価を保守的に限定。|
|[Apple quantum-secure cryptography](https://support.apple.com/en-lamr/guide/security/secc7c82e533/web)|macOS 26のURLSession / Network対応はOS全体やすべてのTLSライブラリ対応を意味しない。|
|[Apple WWDC25](https://developer.apple.com/videos/play/wwdc2025/314/)|推奨APIのTLSと従来Secure Transportの違い。公開された一般用のOS全体切替方法を確認できず変更なし。|
|[Cloudflare trace](https://www.cloudflare.com/cdn-cgi/trace)|kexフィールドの存在を確認（調査ツールの通信は利用者のブラウザ実測として使用しない）。IP等は診断結果に取り込まない。フィールド欠落・未知値は判定不能。|
|[macOS signing](https://v2.tauri.app/distribute/sign/macos/)|Developer ID署名・公証手順をBUILDに記載。|
|[Windows signing](https://v2.tauri.app/distribute/sign/windows/)|証明書準備後の署名手順をBUILDに記載。|

[Microsoft WebView2 user data folders](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/user-data-folder)（2026-12-12確認）：明示的なUDF保存先・書き込み権限が必要。Tauri 2.13.0のWebviewWindowBuilder::data_directoryの実装も参照し、Windowsでは実行ファイル隣のdata/webviewを指定する。

[Mozilla WebDriver BiDi接続](https://developer.mozilla.org/en-US/docs/Web/WebDriver/How_to/Create_BiDi_connection)（2026-12-13確認）：Firefoxの専用プロファイルをremote-debugging-port付きで起動し、ループバックの/sessionへ接続する。[script.evaluate](https://developer.mozilla.org/en-US/docs/Web/WebDriver/Reference/BiDi/Modules/script/evaluate)で診断ページのkex行のみ取得する。

[CDP Page.navigate](https://chromedevtools.github.io/devtools-protocol/tot/Page/)（2026-12-13確認）：Edgeの専用プロファイルで固定診断先へ移動し、Runtime.evaluateで読み込み完了後のkex行だけを取得する。普段のEdgeのタブやプロファイルには接続しない。

[Apple URLSession](https://developer.apple.com/documentation/foundation/urlsession)（2026-12-13確認）：macOS標準通信はephemeralセッションで検査し、Cookie・資格情報ストア・キャッシュを無効化する。SafariやOS全体の対応根拠と混同しない。

[Enable WebDriver on macOS](https://developer.apple.com/documentation/safari-developer-tools/macos-enabling-webdriver) / [Safari WebDriver](https://developer.apple.com/documentation/webkit/testing-with-webdriver-in-safari)（2026-12-13確認）：Safariは利用者がリモートオートメーションを有効化済みの場合のみ専用セッションで自動確認し、開始できなければ手動確認へ誘導する。アプリから有効化しない。

[URLSession authentication challenge delegate](https://developer.apple.com/documentation/foundation/urlsessiontaskdelegate/urlsession%28_%3Atask%3Adidreceive%3Acompletionhandler%3A%29?language=objc)（2026-12-13確認）：セッション用認証ハンドラーを実装していない場合、クライアント証明書等もタスク用ハンドラーへ渡される。診断ではサーバー証明書の既定検証以外の認証要求を拒否する。

[Tauri Updaterの署名形式](https://v2.tauri.app/plugin/updater/)（2026-12-13確認）：署名用公開鍵をアプリへ組み込む。Tauri CLIの--app-version付き署名と、minisignの検証済みtrusted commentに含まれるversionを照合する。本アプリはWindowsのポータブル要件と権限昇格を行わない要件に合わせ、本体差し替えを専用ヘルパーで行う。標準インストーラーは実行しない。

## ECH（2026-12-13確認）

- [RFC 9849](https://www.rfc-editor.org/rfc/rfc9849.html)：ECHはClientHello内の接続先名などを暗号化するTLS拡張。PQC鍵交換の使用とは別に判定する。
- [Cloudflare ECH Protocol](https://developers.cloudflare.com/ssl/edge-certificates/ech/)：ECHにはDNSのHTTPSレコード内の構成情報が必要。DNS・ネットワーク側の制限でECHを利用できなくなるため、平文接続をブラウザ非対応の根拠にしない。
- [IETF 127 DINRGのECH測定資料](https://datatracker.ietf.org/meeting/127/materials/slides-127-dinrg-ech-at-scale-centralization-and-privileged-linkability-00)：Cloudflare固有のサーバー側観測 `sni=encrypted` を確認方法として記載。アプリは固定の `https://www.cloudflare.com/cdn-cgi/trace` の `sni=encrypted` / `plaintext` のみを既知値として扱い、それ以外・欠落・重複を判定不能とする。これは暗号ハンドシェイクをパケット解析する検査ではない。

自動チェックは既存のCDP・BiDi・Safari WebDriverで取得フィールドを `sni` に切り替える。CDP/BiDi/WebDriverでページ全体やIPをRustへ渡さない。WindowsのChrome・Braveの既存dump-dom経路では取得ページから固定フィールドだけを結果へ残し、生出力は保存しない。外部DoHを有効化したり普段のDNS・ブラウザ設定を変更したりしない。

## macOSのブラウザ起動（次版向け修正）

[Apple NSWorkspace.openApplication](https://developer.apple.com/documentation/appkit/nsworkspace/openapplication(at:configuration:completionhandler:))と[OpenConfiguration](https://developer.apple.com/documentation/appkit/nsworkspace/openconfiguration)の新規インスタンス起動を使う。createsNewApplicationInstanceを有効、既存アプリの代用・前面化・最近使った項目への追加・認証UIを無効とし、一時プロファイルの固定引数を渡す。OSの保護は変更せず、起動拒否は失敗として扱う。

[同様の直接起動によるApp Management通知の報告](https://github.com/foomo/dockprox/blob/main/docs/guide/menubar.md#isolated-chrome)は原因候補の参考情報。利用者の通知と照合するため、標準APIの起動・取得・終了をローカル模擬ページで検証する。通知が出なくなったことの利用者環境での確認とは区別する。
