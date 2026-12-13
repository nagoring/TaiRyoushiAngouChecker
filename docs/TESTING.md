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

## v0.1.4 自動更新

ローカルMacでフロントエンド9件、Rust30件（環境依存ブラウザ試験1件は除外）、別途HTTP転送先制限1件、Vite、Clippy、rustfmtが成功。新しい更新テストは、内容の改ざん・別の署名鍵・署名バージョン不一致、旧版拒否、任意URL拒否、ZIPの想定外ファイル、tarのリンクと親パス、更新差し替え失敗時の旧本体保持を確認する。

プロセスを使うテストは、一時鍵で署名した模擬アプリを作成し、元のプロセスの終了を待って本体を入れ替え、起動確認が届いた場合は完了、起動に失敗した場合は元の本体を復元する。インストール済みのQuantum Checkや外部サーバーは操作しない。Windows向けコア処理はMac上で型チェック・Clippy成功。Windows上での実行はGitHub Actionsで別途確認する。実際の次期リリースを受信する検査とは区別する。

## v0.1.5 ECH追加（2026-12-13）

`npm run build`、`npm test`（フロント11件・Rust 33件成功、環境依存試験1件は通常実行から除外）、`cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`、rustfmtが成功。ループバックを使用する既存テストはサンドボックスのTCP待受制限で失敗するため、ローカル待受を許可した実行で成功を確認した。

ECHのencrypted / plaintext・欠落・重複・未知値・サイズ超過、IPを結果に残さないこと、PQC結果との独立性、失敗時に以前の成功を表示しないこと、設定の根拠を捏造しないこと、通信同意とブラウザID制限を確認する。

追加で `cargo test --manifest-path src-tauri/Cargo.toml --no-default-features mac_browsers_read_local_fixture -- --ignored --nocapture` を実行し、MacのChrome・BraveでローカルHTTP模擬ページからPQCとECHのフィールド取得に成功した。試験サーバーの寿命がブラウザ起動期限より短かった点も修正した。この結果は取得経路の試験であり、実サイトとのECH通信成功を意味しない。

Windows x64向けコア処理のクロス型チェック・Clippyにも成功。Windows実行、Mac Edge・Firefox・SafariのECH取得、Cloudflareとの実通信によるECH判定は未検証。この実装時点の検証では、公開・push・既存配布アプリの入れ替えは行っていない。

## 更新画面の改善（ローカル実装・未公開）

更新確認を手動のみに変更し、起動時の設定読込・保存コマンドとチェックボックスを削除した。旧updates.jsonは参照・削除しない。アプリ内の変更内容はdocs/updates/v<version>.txtから生成し、GitHubリリース本文と分ける。

ビルド、フロント12件・Rust33件、Clippy、rustfmtが成功。外部の更新情報にHTMLや属性のような文字列が含まれても、テキストとして表示する回帰テストを追加した。更新マニフェストに短いアプリ用テキストだけが入ることを、両OSの既存署名メタデータを使って確認した（公開先のマニフェストは変更していない）。

localhostの表示確認用ページで、チェックボックスがないこと、版番号・変更内容の枠・更新操作の区切りを視覚確認した。表示用サンプルから通信や更新操作は行わず、ページとサーバーは確認後に削除・停止した。WindowsのGUI実行は未確認。

## ECHの比較先とplaintext判定（ローカル修正・未公開）

利用者が確認したwww.cloudflare.com/cdn-cgi/traceと、旧ECH自動診断先crypto.cloudflare.com/cdn-cgi/traceが異なっていた。接続先・一時プロファイルが異なる結果を同じ結果として比較しない。今後の診断先はPQC/ECHともwww.cloudflare.comへ統一し、詳細に既知のsni値と接続先を表示する。自動診断は引き続き普段のプロファイルと別条件であり、ブラウザ全体のECH設定を確認した結果ではない。

共通入力tests/fixtures/ech-cases.jsonをRust・TypeScript両方から読み、encrypted、plaintext、欠落、未知値、重複、末尾の不正なバックスラッシュを確認する。tests/ech.test.mjsでは入力→解析→状態更新→一覧/詳細HTMLまで通し、前回が有効・PQCが確認済みでもplaintextがECH有効として表示されないことを検証する。

ビルド、フロント21件・Rust35件（環境依存1件は通常実行から除外）、Clippy・rustfmt成功。別途、ローカル模擬HTTP応答をChrome・Braveで実際に取得し、encryptedはconfirmed、plaintextはclassicalになることを確認した。これは実ブラウザの取得経路の検証であり、実サイトとのECH成立の検証とは区別する。OSの設定や普段のブラウザプロファイルは変更していない。

## ブラウザのPQC/ECH同時確認（ローカル修正・未公開）

ブラウザの自動確認IPCは1回でBrowserCheck（pqc/ech）を返す。同じページのkex/sniだけを一度に取得し、手動確認も1回の貼り付けを両方の解析器へ渡す。片方の欠落・重複・未知値はその項目だけ判定不能とする。通信自体の失敗は両方へ反映し、以前の成功で上書きしない。

ビルド、フロント22件・Rust36件、Clippy・rustfmt、Windows x64向けコアのクロス型チェックが成功。Chrome/Braveの専用一時環境では、1回だけ応答して終了する模擬サーバーで、PQC/ECHの有効・未使用の組み合わせと片方の欠落の5ケースを確認した。Safari・Windowsの実行は未検証。実サイトのECH成立の確認ではない。

## macOSのアプリ管理通知への対策（ローカル修正・未公開）

利用者のChromeチェック時に「アプリの変更がMacで阻止」の通知が出た。保護された.app内の実行ファイルを直接起動する経路が原因候補のため、MacのChrome/Edge/Brave/FirefoxはNSWorkspace.openApplication（LaunchServices）へ変更した。既存インスタンスの再利用を禁止し、新規PID・バンドル/実行ファイルURL・独立したプロセスグループ・カーネル開始時刻を確認する。SafariのsafaridriverとWindowsのJob Object経路は維持。OS権限を変更せず、起動・終了を確認できなければ失敗として扱う。

npm run build、npm test（フロント22件・Rust36件）、Clippy・rustfmt、Windows x64コアのクロス型チェックが成功。Chrome/Braveは標準API起動で同じ1回のローカル模擬応答からPQC/ECHを取得する5ケースと終了確認に成功した。native/browser-test.mではテスト用sleepプロセスだけを使い、偽の開始時刻では終了させず、一致する所有プロセスだけを終了させることを検証した。Mac CIにもこのネイティブ試験を追加。

これらは起動・診断・所有権保護の検証であり、利用者の権限が拒否された検証版.appで通知が消えたことの確認とは別。利用者環境での再確認が必要。TCCの設定変更・許可追加・保護無効化は行っていない。

## チェック前の表示簡素化（ローカル修正・未公開）

チェック前は未チェックと目的の1行だけにし、共通の制約は閉じたヘルプへ移動。チェック後の失敗理由は表示を維持し、通信の取得根拠とWindows設定ガイドは折りたたむ。tests/card.test.mjsで初期表示の冗長な文言除去、失敗理由の保持、Windows設定情報へのアクセスを検証。npm run build、npm test（フロント25件・Rust36件）、Clippy・rustfmt成功。localhostの表示専用サンプルで画面を確認し、診断や外部通信は行っていない。

## v0.1.6（2026-12-13）

上の未公開節（更新画面、ECHの比較先、PQC/ECH同時確認、macOSの起動方法、チェック前の表示、チェックダイアログの配置）をこの版に含める。各節の検証は実装時点の結果であり、アプリ管理の通知が利用者環境で消えたことは未確認のまま。公開前の再実行では、npm test（フロント25件・Rust 36件成功、環境依存1件は除外）、rustfmt、Clippy が成功した。
