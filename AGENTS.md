# Quantum Check

Tauri 2 / Vanilla TypeScript / Rust。UIは日本語。現在の対象はPhase 1〜3の読み取り専用診断。

- 対応・設定・実通信は独立した根拠で評価する。バージョンだけで対応を断定しない。
- モックを実測として表示しない。未知の出力・失敗・欠落は理由付き判定不能。
- Rustの固定コマンドのみ公開する。シェルにユーザー入力を展開しない。
- 秘密鍵・Cookie・履歴・認証情報を読まない。ログやレポートにIPを保存しない。
- 外部通信は行き先と目的を表示しユーザーが実行した時のみ。テレメトリー禁止。
- SSHは厳格なホスト鍵検証、known_hosts更新なし、認証なし、代理コマンドなし。
- ホストOSの設定変更・権限昇格・公開・pushは事前確認。
- Phase 4設定変更は診断精度確認後。未実装を実装済みと表示しない。
- npm run build / npm test / cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings。
- 未検証のWindowsやIntel Macを検証済みとしない。

ローカル環境で利用者からプロジェクトコンテキストの場所を指定された場合は、その指示に従う。

利用者の指示：Finderを操作する必要がある場合は、その都度事前に許可を求める。CLIやGitHub Actionsによる開発・ビルドは続行してよい。

配布対象：Windows x64 EXEとmacOS Apple Silicon DMGのみ。Intel向けのCI・配布は利用者の指示により省略する。
