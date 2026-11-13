# ネイティブと WASM のビット差（6D-4、調査と Opus 判断）

状態: 原因を特定。修正はネイティブの digest を動かすため、ユーザー判断待ちで止めている（2026-11-13）。

## 観測

- 同じ seed（0x6C0A_0051、arm All）の `RaceView::state_digest` が **tick 0 から**違う（ネイティブ `2294bb7f5071ada4`、WASM `fad6a29206af69ef`）。
  道具: `crates/sim-wasm/examples/race_digest.rs`（ネイティブ）、`tools/race_digest_wasm.mjs`（WASM、同じ出力）。`RACE_DUMP=1` で tick 0 の全値をビットで出す。
- tick 0 で違う値は 98 個、どれも **1 ULP**: 車体の姿勢（クォータニオン）19、車輪の姿勢 78、目標速度 1。位置とレーシングラインの点はすべて一致。
- 車 0 で特定した（scratch の probe、本体は無変更）: スポーンの `yaw = atan2(-tz, tx)` がすでに 1 ULP 違う（std `…8050`、libm `…8051`）。
  `std` で `atan2` → `sin_cos(yaw/2)` を計算するとネイティブのビット、`libm` で計算すると WASM のビットに一致する。

## 原因

Windows のネイティブでは、Rust の `f64::sin` などが Microsoft の C ランタイム（UCRT）の実装を呼ぶ。wasm32 では `libm` クレート（musl 由来）を呼ぶ。
両者は最後の 1 ビットでよく食い違う（Windows 上で 100 万入力ずつ: sin 1.9 %、cos 1.9 %、atan2 17.8 %、tan 4.7 %、exp 9.7 %、ln 8.3 %、powf 9.1 %、hypot 10.0 %、asin 2.6 %、cbrt 29.9 %）。
FMA の有無（自前のコード）、和の順序、スレッド、HashMap は関係ない（tick 0 で、ステップ前に違う）。sqrt は IEEE で正確に丸められ、どちらも同じ。

**さらに、ネイティブ自体が CPU に依存する**: UCRT は CPU に FMA3 があると別の実装を使う。`_set_FMA3_enable(0)` で切ると、
20 万入力ずつで sin 2612、cos 2784、tan 7071、asin 2557、exp 288、atan2 10 個の結果が変わる（ln、powf、cbrt は 0）。
つまり、受け入れたネイティブの digest は「この PC（FMA3 あり、この UCRT）」でだけ再現する。FMA3 のない CPU や別の UCRT では別のレースになる。

## Opus 判断

- **WASM をネイティブに合わせることはできない。** ネイティブの答え自体が CPU と UCRT の版で変わり、UCRT の実装は WASM に持ち込めない。
- **推奨する修正（案 B）: すべてのプラットフォームで同じ数学関数を使う。** `sim_math` に `libm` クレートを呼ぶ薄い関数（sin、cos、sin_cos、tan、atan、atan2、asin、acos、exp、ln、powf、hypot、cbrt など）を置き、
  シミュレーションの全呼び出しをそれに替える。WASM はすでに `libm` なので WASM の結果は変わらず、ネイティブがそれに揃う。CPU にも依存しなくなる（原則 5 の決定性が機械をまたいで成り立つ）。
  Opus ゲート: 凍結クレート（sim-vehicle、sim-driver）の意味は変えない機械的な置換として **APPROVED（ユーザーの実施判断を条件に）**。
- 案 D（直さない）: 「ビット一致は同じ PC と同じビルドの中だけ」と明記する。ブラウザのレースは、受け入れたレースとは別の、同じ規則のレースになる。

## 案 B の影響（見積もり）

- コード: 呼び出し 103 か所（sim-driver 59、sim-math 21、sim-vehicle 12、sim-line 7、sim-core 4）。依存に `libm`（純 Rust、WASM の std が既に使っているもの）を足す。`powi` と `sqrt` は対象外（同じ実装か正確な丸め。修正時にテストで確かめる）。
- 結果: **すべてのレースが tick 0 から変わる**（1 ULP の差がレースの中で広がる）。性質は同じでも、個々の結果（接触、順位、ピットのタイミング）は別物になる。
- テスト: digest を固定したテスト（約 13 の定数: task4_4、B2 fixture、golden、6B fixture など）をラベル付きで再凍結。test-fast を通す。
- 受け入れ: 6A / 6B / 6C の受け入れは今のビットで判定した。新しいビットでも成り立つと言うには再実行が要る。
  6B の 18 本（`tools/speedup/digest-check.sh`、AUTO=16 で約 18 分）と 6C の案 A（`tools/accept-run.sh DESIGN=A`、約 44 分）で、**およそ 1-1.5 時間**。基準を外れたら stop rule（CLAUDE.md §4）。
- 速度: `libm` と UCRT の速さの差は未測定。修正時に tick/s を前後で測る（受け入れの perf 行にも出る）。

## ユーザーに決めてもらうこと

1. 案 B（全プラットフォームで同じ数学関数、全レースが変わる）を実施するか、案 D（直さずに明記）にするか。
2. 案 B の場合、6B の 18 本と 6C 案 A の受け入れを再実行するか（推奨: する）。
