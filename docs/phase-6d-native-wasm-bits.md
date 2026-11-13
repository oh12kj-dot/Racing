# ネイティブと WASM のビット差（6D-4、調査と Opus 判断）

状態: 原因を特定。**ユーザー判断（2026-11-13）: 案 B は、次にシミュレーションの中身を変える作業と同時に行う**（受け入れのやり直しを 1 回にまとめる）。それまでは案 D 相当。

**今の状態（案 B まで）**: ビット一致は同じ PC・同じビルドの中だけ。ブラウザ（WASM）のレースは、受け入れたネイティブのレースと最後の 1 ビットが違う（tick 0 から）。
ネイティブの結果も CPU（FMA3 の有無）と UCRT の版に依存する。ブラウザ内では、1 スレッド・複数スレッド・早送り・移動に依らず同じビット。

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

## 決定

案 B を、次にシミュレーションの中身を変える作業と同時に必ず行う（ユーザー判断 2026-11-13）。そのときの作業: 置き換え 103 か所、digest 固定テスト約 13 個の再凍結、tick/s の前後測定、受け入れの再実行はその作業の受け入れと 1 回にまとめる。

## 案 B の実施（2026-11-13）

- `sim_math::DetMath`（`crates/sim-math/src/detmath.rs`、`libm = "=0.2.16"` に固定）。`x.sin()` → `x.dsin()` などの機械的な置換 267 か所（53 ファイル、テストと example を含む。見積もりの 103 は src だけの数）。f32 版も同じ trait。
- 置換漏れの検出: ワークスペースの `clippy.toml` の `disallowed-methods`。`cargo clippy --workspace --all-targets --release -- -A clippy::all -D clippy::disallowed_methods` が 0 件。わざと `.sin()` を入れると検出することも確認。
- **ネイティブと WASM が同じビットになった**（seed 0x6C0A_0051、arm All）: tick 0 `fad6a29206af69ef`（WASM の以前の値と同じ。ネイティブがそれに揃った）、1024、2048、3072、tick 3600 `7b29238da1cc1b2f`、tick 96000 `7f2507d14c69dc34`（6D-3 のブラウザの値と同じ）で一致。
- 速度（`sim-session` example `tickrate`、6000 tick、2 回ずつ）: 1 スレッド 321 → 317 tick/s（−1.2 %）、8 スレッド 1760/1900 → 1908/1801（ばらつきの範囲）。15 % の停止条件に遠い。
- digest 固定の再凍結（10 個、11 行、各行に `re-frozen 2026-11-13: plan B libm (+B4); was <旧値>`）。B1/B2/B4 の単独 commit では 1 個も動かなかったので、動いたのはすべて案 B による:

| テスト | 旧 | 新 |
|---|---|---|
| B2 fixture 11（`spec_v13.rs` HeadBitwise） | 0x30dc34577f8f774c | 0x59ed1a2f480480fd |
| `blue_flag_transport` frozen pre-B1（2 行） | 0xe1af439bac0872b7 | 0x921a70233f3265a3 |
| `blue_flag_transport` straight launch | 0x2af6e2a393de83f8 | 0x55a0b23b9d6bfbab |
| sim-driver `driver.rs` lateral golden | 0xb5fa29afbd05b38a | 0x4caf2443d33dd077 |
| `no_signal_golden` scenario | 0xe107d2e6e30902cc | 0x76c08920a58ac964 |
| `no_signal_golden` capture | 0x6c805189cc9bb896 | 0x003b156c716e1da9 |
| `no_signal_golden` avoidance | 0xd4c0442dd72cf701 | 0xe1d3d3ea4b774214 |
| `task4_4_inactivity` (a) | 0x2bbc031c4c3b08aa | 0x747a103b4beb5334 |
| `task4_4_inactivity` (b) | 0xfcb6734f1c37b17f | 0xc808380da4197d9f |
| `task4_4_inactivity` (c) | 0xeabdf31e7fc46e82 | 0x1d4da78c8fc43459 |

- test-fast 885 合格（新テスト `detmath::tests::wrappers_are_libm` を含む）。受け入れのやり直しは strategy §20（8 回目）。
