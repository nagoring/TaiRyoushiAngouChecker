# Quantum Check

Windows / macOS向けの軽量なPQC鍵交換診断アプリ。Tauri 2、Vanilla TypeScript、Rust、Viteで実装しています。日本語UI、OSのライト/ダークモード対応、MITライセンス。

現在はPhase 1〜3の読み取り専用版です。対応状況・設定状況・実通信状況を独立して表示し、判定不能な場合は理由を示します。

- OS情報、OpenSSHのバージョンと利用可能な鍵交換方式、標準インストール先のブラウザ検出
- Windows Schannelの有効グループ順序・既知ポリシー検出と、Schannel版OS標準curlによる実通信診断
- ML-KEM / NTRU Primeを区別したSSH診断、指定した許可済みサーバーへの厳格なホスト鍵検証付き直接通信テスト
- 対象ブラウザで開いたCloudflare traceのkex行を手動入力してブラウザ別に記録
- 理由・方式の詳細表示、IPや接続先SSHホストを含まない診断レポートのコピー

macOS標準TLSのOS全体の能力列挙は判定不能として案内します。ブラウザの設定を自動解析・変更しません。SSHのInclude/Match等を含む設定は安全のため自動評価を保留します。

```sh
npm ci
npm run tauri dev
```

```sh
npm test
npm run build
npm run tauri build -- --bundles dmg # macOS
```

ブラウザ用`npm run dev`は画面プレビュー専用です。実機診断はTauriで実行してください。

[利用ガイド](docs/USER_GUIDE.md) · [ビルド・配布](docs/BUILD.md) · [設計](docs/DESIGN.md) · [セキュリティ](docs/SECURITY.md) · [テスト](docs/TESTING.md) · [公式資料](docs/SOURCES.md) · [性能測定](docs/PERFORMANCE.md)

設定変更・バックアップ・復元はPhase 4として未実装です。Windowsの実機検証、配布用署名・公証は別途必要です。PQC鍵交換とPQC署名・証明書は別技術であり、PC全体の安全性は保証しません。

最新版の配布ファイルは[GitHub Releases](https://github.com/nagoring/TaiRyoushiAngouChecker/releases/latest)から直接ダウンロードできます。Windowsはwindows-x64-portable.zip、Mac Apple Siliconはaarch64.dmgを選んでください。

公開リポジトリ：[nagoring/TaiRyoushiAngouChecker](https://github.com/nagoring/TaiRyoushiAngouChecker)。Windows x64ポータブルZIP・Apple Silicon DMGは[GitHub Actions](https://github.com/nagoring/TaiRyoushiAngouChecker/actions/workflows/build.yml)の成功した実行のArtifactsから取得できます（GitHubログイン必要、保存14日）。未署名・未公証です。

現在の配布対象はWindows x64とmacOS Apple Siliconです。Intel Mac向けビルドは対象外です。

Windows版はZIPをすべて展開して `Quantum Check.exe` を実行します。インストール・レジストリ登録は行いません。アプリ自身の保存先は展開先の `data/webview` と `data/tmp` です。書き込めない場合は別フォルダへ退避せず起動を中止します。既存のWebView2 Runtimeを使用し、自動インストールしません。[詳細](docs/WINDOWS_PORTABLE.txt)
