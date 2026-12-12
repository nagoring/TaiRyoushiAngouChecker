# テストと検証範囲

`npm test`はフロントのtrace解析テストと、OS非依存のRustテストを実行する。入力フィクスチャはtests/fixturesに置く。`cargo run --manifest-path src-tauri/Cargo.toml --no-default-features --example diagnose`はローカルの実機診断をJSON出力し、外部通信はしない。

## 自動検証

- ML-KEM / NTRU Prime / 従来型 / 未知方式の区別
- Schannelの有効一覧にPQCがない場合は非対応と断定しない
- グループ優先順序・既知ポリシー検出
- traceの欠落・未知値・重複・サイズ超過、IP等の破棄
- SSH設定の最優先と後順位、複雑なInclude / Match / コマンドの拒否
- SSHはkexログだけでは成功にせず、ホスト鍵検証後のNEWKEYS受信を要求
- 不明ホスト・変更された鍵・未知方式で判定不能
- コマンドの失敗、未導入、タイムアウト、ホストのオプション注入拒否
- 接続同意なしではSSH接続しない

## 手動・実機の確認項目

macOS Apple Siliconでローカル診断、GUI、リリースビルドを確認する。WindowsとIntel Mac、旧macOSの実機確認はこの環境ではできない。Windowsコードのクロスターゲット型チェックは実機確認と区別する。許可済みのSSHサーバーが指定されていないため外部SSH通信は実行しない。ブラウザの手動入力方式は入力者の自己申告であり、通信結果の自動検証ではない。

|環境・条件|確認方法・扱い|
|---|---|
|PQC対応・設定済み / 対応だが非優先|単体テストの方式一覧と有効設定|
|PQC非対応|既知の従来型のみのssh -Q出力|
|OpenSSH未導入|コマンドNotFoundテストとGUIの理由表示。実機未導入OSは未検証|
|ブラウザなし|空配列のUI。実機のブラウザは削除しない|
|日本語・英語OS|PowerShell JSON / 固定キーで解析。Windowsの両言語実機は未検証|
|管理者権限なし|通常起動のみ使用。Windows実機は未検証|
|組織ポリシー|JSONフィクスチャ。実機GPOは未検証|
|オフライン・プロキシ・証明書エラー|失敗時に通信エラー、診断不能。Windows経路は未検証|
|診断ページ仕様変更|kex欠落・未知・重複の単体テスト|
|異常終了・タイムアウト|固定コマンドでテスト|
|SSHの複雑な設定|Include / Match等の自動評価を保留する単体テスト|
|設定変更失敗・バックアップ・復元・競合|Phase 4の範囲。未実装・未試験|

ホストOSの暗号設定・SSH設定・known_hostsはテスト目的で変更しない。モックの入力データを実測結果として画面に表示しない。CIを定義してもpush・実行していない限り成果物の動作確認済みとはしない。

2026-12-12 ローカル検証：TypeScript/Viteビルド、Rust 10テスト・フロントエンド2テスト、rustfmt、Clippy（警告なし）、Windows MSVC向け診断コードのクロス型チェックに成功。macOS arm64の.app起動・GUIローカル診断・ブラウザ取り込み画面を確認し、DMGの作成にも成功。外部SSHサーバーへの実通信・Windows実機の診断動作は未検証。

v0.1.1 ポータブル対応：ローカルでRust 13件・フロント2件、Vite、Clippy、rustfmt、Windows診断コードの型チェックに成功。追加したテストは保存先の実行ファイル側への包含、書き込み検査用ファイルの削除、dataがファイルの場合の失敗、dataシンボリックリンク先へ書き込まないことを確認する。WindowsのCIでは実行ファイルと異なる作業ディレクトリからGUIを起動し、data/webviewとdata/tmpの作成・AppDataの既定プロファイル不在・既知のインストーラー登録キーの増加がないことを検証する。これはOS全体のレジストリ変更を網羅するトレーサー試験ではない。

v0.1.1の[GitHub Actions実行48979496628](https://github.com/nagoring/TaiRyoushiAngouChecker/actions/runs/48979496628)でWindows/Macの全ジョブが成功。WindowsはGUI初回表示、実行ファイル隣のdata/webview・data/tmp、AppData既定プロファイル不在、既知インストーラー登録キー不変の確認を通過した。ZIPを展開せず一覧確認し、EXE・LICENSE・README・data案内の4ファイルのみで、setup.exe・アンインストーラー・実行時プロファイルを含まないことを確認。Windows ZIPとMac DMGのSHA-256も一致。
