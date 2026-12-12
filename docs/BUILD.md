# ビルド・配布

Node.js 22以降、npm、現行のstable Rustが必要。WindowsはMSVC C++ Build ToolsとWebView2、macOSはCommand Line Tools（配布・公証にはXcode環境を推奨）。このロックファイルはRust 1.94.1で検証。Cargo.tomlのrust-versionはアプリソースの下限で、依存の実際の下限を保証しない。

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
# macOS Intel（rustup target add x86_64-apple-darwinが必要）
npm run tauri build -- --target x86_64-apple-darwin --bundles dmg
# WindowsのMSVC環境で実行
npm run tauri build -- --target x86_64-pc-windows-msvc --bundles nsis
```

成果物はsrc-tauri/target/(target指定時はtarget名)/release/bundle/。WindowsはNSIS EXE、macOSはDMG。自動ビルドは.github/workflows/build.yml。GitHub Actionsの実行結果と成果物はリポジトリのActions画面で確認する。macOS 11以降を最小設定とし、Intel実機や旧OSの互換性は別途試験が必要。Windows ARM64はOS依存コードを分離済みだが配布ジョブ・実機試験は未対応。

## 署名と公証

現在は配布用Developer ID署名・公証とWindowsコード署名を行っていない。CIの成果物名もunsigned。Apple Silicon上ではビルドツールのローカルad-hoc署名が付く場合があるが、配布用署名ではない。Gatekeeper/SIPを無効化する案内はしない。

Apple Developer ProgramのDeveloper ID Application証明書を用意し、Tauri公式手順に従ってAPPLE_CERTIFICATE（base64 p12）、APPLE_CERTIFICATE_PASSWORD、APPLE_SIGNING_IDENTITYをCI Secretsに設定する。公証用のApp Store Connect APIキー（APPLE_API_ISSUER、APPLE_API_KEY、APPLE_API_KEY_PATH）または公式のApple ID方式を選ぶ。秘密値をリポジトリに入れない。ビルド後codesign --verify --deep --strict、spctl --assess、xcrun stapler validateで検証し、成功した成果物だけを署名・公証済みと呼ぶ。

Windowsは信頼できるCAのコード署名証明書またはハードウェア/クラウド署名環境を準備し、Tauriのwindows.certificateThumbprint、digestAlgorithm、timestampUrlまたはsignCommandを設定する。秘密鍵をCIに平文保存しない。signtool verify /paで署名とタイムスタンプを検証する。証明書未準備の現在はこの設定を含めない。

SHA-256はCIで成果物ごとに生成。手元ではmacOSの`shasum -a 256 <dmg>`、Windowsの`Get-FileHash <exe> -Algorithm SHA256`で確認できる。

## GitHub Actionsで入手する

mainへのpush、Pull Request、Actions画面のRun workflowで3環境のビルドを実行する。Windows x64 EXE、macOS Apple Silicon DMG、macOS Intel DMGを環境別に作り、テスト・静的チェック後にSHA256SUMS.txtと一緒にArtifactsへアップロードする。保存期間は14日。署名・公証なしの成果物として明記する。ArtifactsをダウンロードするにはGitHubへのログインが必要。
