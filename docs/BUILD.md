# ビルド・配布

Node.js 22以降、npm、Rust 1.94以降が必要。WindowsはMSVC C++ Build ToolsとWebView2、macOSはCommand Line Tools（配布・公証にはXcode環境を推奨）。このロックファイルはRust 1.94.1で検証。Cargo.tomlのrust-versionはアプリソースの下限で、依存の実際の下限を保証しない。

```sh
npm ci
npm run tauri dev
npm run build
npm test
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

ブラウザだけの`npm run dev`は表示プレビュー専用。診断データやOS情報を偽装しない。

```sh
# macOS Apple Silicon
npm run tauri build -- --target aarch64-apple-darwin --bundles dmg
# WindowsのMSVC環境で実行
npm run build:windows
pwsh -File scripts/smoke-windows.ps1
pwsh -File scripts/package-windows.ps1
```

Windows配布用EXEは `src-tauri/target/x86_64-pc-windows-msvc/release/quantum-check.exe`。`build:windows` はTauri CLIと `custom-protocol` を使って画面を内蔵する。`cargo build --release` だけで作ったEXEは開発用localhostへ接続する場合があるため、配布・動作確認には使用しない。

成果物はsrc-tauri/target/(target指定時はtarget名)/release/bundle/。Windowsはインストーラーを作らず、実行ファイルをポータブルZIPにする（dist-artifacts/）。macOSはDMG。自動ビルドは.github/workflows/build.yml。GitHub Actionsの実行結果と成果物はリポジトリのActions画面で確認する。macOS 11以降を最小設定とし、旧OSの互換性は別途試験が必要。Intel Mac向け配布は利用者の指示により対象外。Windows ARM64はOS依存コードを分離済みだが配布ジョブ・実機試験は未対応。

macOSのURLSessionブリッジはビルド時にApple Command Line Toolsのclangとarで静的リンクします。追加ランタイムや利用者環境でのコンパイルは不要です。

## 署名と公証

現在は配布用Developer ID署名・公証とWindowsコード署名を行っていない。CIの成果物名もunsigned。macOSはアプリ全体をad-hoc署名し、CIでcodesign --verify --deep --strictを確認する。これは配布用Developer ID署名・公証ではなく、ダウンロード後はGatekeeperでブロックされる場合がある。Gatekeeper/SIPを無効化する案内はしない。

Apple Developer ProgramのDeveloper ID Application証明書を用意し、Tauri公式手順に従ってAPPLE_CERTIFICATE（base64 p12）、APPLE_CERTIFICATE_PASSWORD、APPLE_SIGNING_IDENTITYをCI Secretsに設定する。公証用のApp Store Connect APIキー（APPLE_API_ISSUER、APPLE_API_KEY、APPLE_API_KEY_PATH）または公式のApple ID方式を選ぶ。秘密値をリポジトリに入れない。ビルド後codesign --verify --deep --strict、spctl --assess、xcrun stapler validateで検証し、成功した成果物だけを署名・公証済みと呼ぶ。

Windowsは信頼できるCAのコード署名証明書またはハードウェア/クラウド署名環境を準備し、Tauriのwindows.certificateThumbprint、digestAlgorithm、timestampUrlまたはsignCommandを設定する。秘密鍵をCIに平文保存しない。signtool verify /paで署名とタイムスタンプを検証する。証明書未準備の現在はこの設定を含めない。

SHA-256はCIで成果物ごとに生成。手元ではmacOSの`shasum -a 256 <dmg>`、Windowsの`Get-FileHash <exe> -Algorithm SHA256`で確認できる。

## GitHub Actionsで入手する

mainへのpush、Pull Request、Actions画面のRun workflowで2環境のビルドを実行する。Windows x64ポータブルZIP、macOS Apple Silicon DMGを環境別に作り、テスト・静的チェック後にSHA256SUMS.txtと一緒にArtifactsへアップロードする。保存期間は14日。署名・公証なしの成果物として明記する。ArtifactsをダウンロードするにはGitHubへのログインが必要。

Windowsプラットフォーム設定はbundle.active=false、webviewInstallMode=skip。インストーラー・アンインストーラー・レジストリ登録処理は配布しない。CIは既存WebView2でGUIが起動すること、dataが実行ファイルの隣に作られること、AppDataへのフォールバックがないこと、既知のインストーラー登録キーが増えないことを確認する。ZIPには初期状態のdata案内だけを入れ、CIの実行時プロファイルは含めない。

## 更新用成果物

v0.1.4以降は通常配布物のほか、署名付きWindows更新ZIP・Mac app.tar.gz・各.sig・latest.jsonを配布します。CIの署名Secretsと公開手順は[UPDATES.md](UPDATES.md)を参照してください。署名鍵のないPRでは更新用署名を生成しません。

## リリースの案内（v0.1.5以降）

リリース本文の冒頭に、Mac版（Apple SiliconのDMG）とWindows版（x64ポータブルZIP）の2つの直接ダウンロードリンクだけを掲載する。どちらもアプリ内の更新機能を備えた同じ配布アプリであり、「通常版」「自動更新版」という別製品のように案内しない。

更新情報・更新パッケージ・署名はアプリ内部用で、手動ダウンロード不要と明記し、詳細説明を折りたたむ。GitHubのAssetsにも内部用ファイルが並ぶため、DMGとポータブルZIPの表示名は「Mac版（Apple Silicon）」「Windows版（x64 ポータブル）」、内部用ファイルの表示名は「アプリ内部用・手動DL不要：用途」とする。SHA256SUMS.txtは「整合性確認（任意）」とする。ファイル名と更新用URLは既存の更新機能が使うため変更しない。

公開前に両OSのCI成功・署名検証・全配布ファイルのSHA-256一致を確認する。GitHubリリース本文はdocs/releases/v<version>.md、アプリ内の変更内容はdocs/updates/v<version>.txtに用意する。アプリ内用は短いプレーンテキストとし、ダウンロード案内・Markdown表・内部用ファイル説明を含めない。
