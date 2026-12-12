# Quantum Check

Windows / macOS向けの軽量な耐量子暗号（PQC）鍵交換診断アプリ。Tauri 2、Vanilla TypeScript、Rust、Viteで実装しています。日本語UI、生成り・白・灰色を中心としたライト配色、MITライセンス。

現在はPhase 1〜3の読み取り専用版です。通常画面には対応の結果を表示し、根拠・設定の調査・通信方式は「詳細」にまとめています。それぞれは独立した根拠で評価します。

- OS情報と標準インストール先のブラウザ検出
- Windows Schannelの有効グループ順序・既知ポリシー検出と、Schannel版OS標準curlによる実通信診断
- Windows / macOSのChrome・Edge・Brave・FirefoxはCloudflareのチェックページを自動取得して判定。Safariはリモートオートメーション有効時に自動確認。手動貼り付けも利用可能
- 理由・方式の詳細表示、IPや接続先SSHホストを含まない診断レポートのコピー

macOS標準通信はURLSessionの一時セッションで実測します。OS全体の能力列挙は判定不能として案内します。ブラウザの設定を自動解析・変更しません。デスクトップ版の対象はOS標準通信とブラウザで、SSHの画面・通常診断・接続操作はありません。開発用CLIのSSH診断コードは残しています。

## チェッカーと結果について

ブラウザとWindows標準通信のチェックには、Cloudflareの `https://www.cloudflare.com/cdn-cgi/trace` を使います。「チェックを開始する」または「ページを開く」を押した場合だけ接続し、ページ内の `kex`（鍵交換方式）を判定します。確認のためのチェックボックスはありません。接続先にはIPアドレスが伝わり、VPN・プロキシ・HTTPS検査の影響で結果が変わる場合があります。

- **耐量子暗号が有効・通信は未確認**：「PC情報確認」でWindowsの設定一覧に耐量子暗号の方式が有効であることを確認しました。実際の通信はまだ調べていません。
- **耐量子暗号での通信を確認済**：実際の通信で耐量子暗号の鍵交換を確認しました。使用した方式は「詳細」で確認できます。
- **耐量子暗号未対応**：非対応である根拠が得られた場合に表示します。
- **今回の通信では耐量子暗号を使用せず**：従来方式で通信しました。この結果だけでは、ブラウザやOS自体の未対応を断定できません。
- **未確認／確認できませんでした**：未実行・取得失敗・未知の形式などです。非対応を意味しません。理由は「詳細」に表示します。

実通信で対応を確認できた場合、「対応の根拠」もその通信結果と鍵交換方式で更新します。有効な設定一覧を読めたかどうかは別の情報として扱い、設定一覧の取得失敗によって実通信で確認した事実を取り消すことはありません。

結果欄は、実通信の確認済みを緑、未対応を赤、判定不能・チェック失敗・従来方式の通信を黄土色、設定上の有効化のみ・未チェックを灰色で表示します。背景色・左罫線・記号も併用します。取得失敗・解析不能は「確認できませんでした」と表示し、非対応とは区別します。新しい通信チェックの結果を優先し、以前の成功や設定上の有効化で失敗を覆い隠しません。理由は「詳細」で確認できます。

まず普段使うブラウザの通信をチェックしてください。Windows標準通信（Schannel）は別項目として確認します。ブラウザで確認済みの通信のために、Windowsの暗号設定を追加変更する必要はありません。

ブラウザの自動チェックは、普段のCookie・履歴・個人設定・拡張機能を読み込まない一時環境で行います。普段の閲覧環境や組織の設定と結果が異なる可能性があります。通常の環境を調べる場合は、手動確認を使用してください。診断用データはWindowsの実行ファイル隣の `data/tmp` に置き、チェック後に削除します。macOSの専用ブラウザプロファイルはOSの一時フォルダに作成して削除します。Safariは専用オートメーション環境を利用します。削除に失敗した場合はエラーを表示します。IP・ページ全文・生の通信ログは操作ログや診断レポートには含みません。

「詳細」にある設定の調査は、有効な暗号方式や優先順位を調べた情報です。ブラウザの設定は自動調査していないため、その旨を表示します。設定を変更する操作ではありません。耐量子暗号の鍵交換への対応は、電子署名・証明書への対応やPC全体の安全性を保証するものではありません。

```sh
npm ci
npm run tauri dev
```

```sh
npm test
npm run build
npm run build:windows # Windows x64 ポータブル用EXE
npm run tauri build -- --bundles dmg # macOS
```

ブラウザ用`npm run dev`は画面プレビュー専用です。実機診断はTauriで実行してください。

[利用ガイド](docs/USER_GUIDE.md) · [ビルド・配布](docs/BUILD.md) · [設計](docs/DESIGN.md) · [セキュリティ](docs/SECURITY.md) · [テスト](docs/TESTING.md) · [公式資料](docs/SOURCES.md) · [性能測定](docs/PERFORMANCE.md)

このアプリはOS設定の適用・バックアップ・復元を実行しません。Windowsでの手動設定方法は、OS標準通信の「詳細」内に案内しています。対応条件の確認・変更前の記録・有効化・再起動後の検査・戻し方を記載し、利用者が実行するとレジストリを含むWindows設定が変わる旨を明示しています。Windowsの変更コマンドはこの開発環境では適用試験を行っていません。配布用署名・公証は未実施です。PQC鍵交換とPQC署名・証明書は別技術であり、PC全体の安全性は保証しません。

最新版の配布ファイルは[GitHub Releases](https://github.com/nagoring/TaiRyoushiAngouChecker/releases/latest)から直接ダウンロードできます。Windowsはwindows-x64-portable.zip、Mac Apple Siliconはaarch64.dmgを選んでください。

公開リポジトリ：[nagoring/TaiRyoushiAngouChecker](https://github.com/nagoring/TaiRyoushiAngouChecker)。Windows x64ポータブルZIP・Apple Silicon DMGは[最新リリース](https://github.com/nagoring/TaiRyoushiAngouChecker/releases/latest)から取得できます。[GitHub Actions](https://github.com/nagoring/TaiRyoushiAngouChecker/actions/workflows/build.yml)の成功した実行のArtifactsにも保存されます（GitHubログイン必要、保存14日）。未署名・未公証です。

現在の配布対象はWindows x64とmacOS Apple Siliconです。Intel Mac向けビルドは対象外です。

Windows版はZIPをすべて展開して `Quantum Check.exe` を実行します。インストール・レジストリ登録は行いません。アプリ自身の保存先は展開先の `data/webview` と `data/tmp` です。書き込めない場合は別フォルダへ退避せず起動を中止します。既存のWebView2 Runtimeを使用し、自動インストールしません。[詳細](docs/WINDOWS_PORTABLE.txt)

## アプリ自身の更新

v0.1.4以降は「アプリの更新」から、新しい版の確認・署名検証・本体の更新・再起動ができます。起動時の確認は初期状態でオフ、更新の適用は利用者の承認後です。Windowsのポータブル要件を維持し、OSやブラウザの設定は変更しません。v0.1.3以前からは最初の1回だけ手動で入れ替えてください。[更新の動作・保存先・配布手順](docs/UPDATES.md)。
