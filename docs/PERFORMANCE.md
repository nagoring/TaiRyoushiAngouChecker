# 性能測定

測定日：2026-12-12。macOS 26.7.3 / Apple Silicon arm64、最適化済みリリースビルド。配布用署名・公証なし。

|項目|実測|
|---|---|
|macOS Apple Silicon DMG|約1.48 MiB（ローカル作成成功）|
|macOS .app|約3.19 MiB（10 MBの目標内）|
|実行ファイル|3,270,928 bytes（測定時のビルド）|
|起動→UI初回描画の通知|2,097.1 / 2,192.3 / 2,105.1 ms（中央値2,105.1 ms）|
|Rustエントリ→UI通知|2,075 / 2,169 / 2,032 ms|
|UI通知から1秒後の本体RSS|87,952 / 87,488 / 88,176 KiB（約85〜86 MiB）|

`scripts/measure.mjs`で新規プロセスを3回起動し、初回render後の固定IPC通知を受信するまでを計測。OSキャッシュが温まった状態の測定でありコールド起動を保証しない。外部通信や診断は実行していない。測定用プロセスだけを終了し、利用中のアプリには作用しない。

RSSは本体プロセスのみ。WebKit補助プロセス、GPU、共有メモリを含むシステム全体の増分メモリではない。WebKit全体の帰属を含む計測、Windowsの性能測定は未実施。Intel Macの配布は対象外。GitHub Actionsの各OS成果物についても圧縮サイズを確認する。

```sh
node scripts/measure.mjs '/path/to/Quantum Check.app/Contents/MacOS/quantum-check'
```

QUANTUM_CHECK_MEASURE=1で起動した時だけ、起動時間を標準出力へ出す。通常起動で性能ログを保存・送信しない。実測値は環境やビルドで変わる。

v0.1.1 GitHub Actions成果物：WindowsポータブルZIPは約1.39 MiB、内部EXEは3,314,176 bytes。Mac Apple Silicon DMGも作成成功。v0.1.0のNSIS setup.exe配布は取り下げた。性能測定の起動時間・RSSは上記の旧測定ビルドの値であり、v0.1.1で再測定した値ではない。
