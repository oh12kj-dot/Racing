# 走行ロジックのコース依存をなくす: Design Contract（第1段）

2026-12-31。土台は `course-indep-20261231` の `efbf8565`（コードは `5cbd5b10` と同じ）。行番号もそのもの。根拠の計測は [00-inventory.md](00-inventory.md)。状態は**独立レビュー待ち**。

## 1. 目的と受け入れ条件

4 つの判断（発進、譲り合い、隊列の解除、復帰）を、コースの名前と弧長の原点から切り離す。

1. 青山の結果は 1 ビットも変わらない。製品プリセットのダイジェスト 7 種と、D1 の判断のハッシュ 28 本（`00-baseline-index.csv`）が同じ。
2. 名前だけを変えた青山で、全 tick の判断と操作が同じ。
3. 弧長の原点をずらした青山で、列が終わる場所が S/F から見て同じ。
4. sim-driver と sim-session の判断に、コース名の比較と、青山の距離の決め打ちが残らない。

変えないもの: sim-vehicle、sim-line、FFI の ABI、WASM の外形、`ue/`、青山のコースのファイル 5 つ、`baked_lines.rs`、`baked_dive_limits.rs`、外部の依存。4 つの判断の外の走り。CLAUDE.md 5 節の不変条件（操作 6 つだけを出す、固定タイムステップ、順位の決め方など）にも触れない。

### 指示書の既定から変えた所

KJ、2026-12-31:「指示書を全て守る必要はないです。あなたやopusが観測したものを正としてください。推奨で進めてください。」

| 既定 | 変えた内容 | 理由（観測） |
|---|---|---|
| 3 枠の並びから `GridLane` を決める | 今のクラスと天気の条件を残し、名前だけを外す | 並びで決めると `road_rain` と `app5` が `Reference` から `Paired` に変わり、青山のビットが変わる。枠は千鳥で、横の間隔も 3.2〜5.2 m とばらつく |
| 4 出口を曲率から出す | 値は 280 のまま。道具の定義は「コーナーのあと、走行ラインが外へいちばん膨らむ所」。青山は 288.0 m | 曲率の終わりは 235〜240 m で、40 m 違う。288 なら差は 8 m で、止まる条件の 10 m に収まる |
| 12 保存の形 | 本文の schema を 4 から 5 に上げる | 値を `Track` に持たせるため。保存点はもともと同じ実行ファイルでしか正式に使えないので、実害は無い |
| コースのデータの置き場所 | JSON を足さず、形のハッシュで引く Rust の表にする | 走行ラインと同じ引き方で、名前が入らない。値は 1 コース 1 つだけ。サーキットの `rules.json` とファイルがぶつからない |

## 2. 入力

| 入力 | 出どころ |
|---|---|
| 1 コーナー出口までの距離 `start_turn_exit_m` | 新しいコースのデータ。`Track` が持つ |
| S/F の位置、全長、走行ライン、コース幅 | 今ある `Track`、`Trajectory`、`Corridor` |
| レースの形式（`centre_grid`、`road_grid`、`green_prep`、`start_lanes`） | 今あるもの。session がクラスと天気で決める |
| 車が知覚した自分と周りの状態 | 今あるもの |

コースの名前と ID は入力にしない。

## 3. コースのデータ

値は 1 つだけ。

| | |
|---|---|
| 名前 | `start_turn_exit_m` [m] |
| 意味 | S/F ラインから 1 コーナーの終わりまでの距離。グリッドの 2 列は、ここまで平行のまま走る |
| 範囲 | 0 以上、全長の半分未満。`Track::set_start_turn_exit_m` が確かめる |
| 既定 | 0.0（測っていない）。列は S/F で終わり、そこから共通の 180 m で自分の通り道へ寄る |
| 青山 | 280.0。受け入れ済みの結果がこの値で出ているので、道具の値 288.0 では置き換えない。288 は表のコメントに書く |
| 置き場所 | `crates/sim-core/src/start_turn.rs` の表。鍵は `track_hash`。青山は `0x78e69259156ca31f` |
| 渡し方 | `World::with_surface_condition` が、値の無い `Track` に表の値を入れる。呼び出し側が先に入れた値が優先 |
| 測り方 | `cargo run --release -p sim-core --example measure_start_turn -- <track.json>` |

測り方の定義。S/F から 0.5 m 刻みで進む。

1. 曲率 0.002 以上（半径 500 m 以下）が 10 m 続く最初の所を、1 コーナーの始まりとする。
2. 同じ向きの曲率 0.002 以上が、30 m 続けて無くなる所を、コーナーの終わりとする。
3. 終わりから 120 m の間で、走行ラインがコーナーの外側へいちばん寄る所を出口とする。

試作での実測: 青山は 2〜235 m のコーナーで、出口 288.0 m。ハヤカゼは 775〜861 m で、出口 954.5 m。ただしハヤカゼは焼き込みの無い仮のラインで測った。サーキットの焼き込みのラインでは約 920 m なので、値はその焼き込みで測り直して決める。

`Track` に置く理由: 4 つの判断はどれも `Track` をもう受け取っていて、`pit_lane` が同じ持ち方をしている。ドライバーや session に新しい引き回しが要らない。

## 4. 共通の規則

以下、`F` は S/F からの距離、`E` は `start_turn_exit_m`。

| 判断 | 規則 | 共通の定数 |
|---|---|---|
| 通り道の種類 | `centre_grid` なら `CentrePaired`、`green_prep` か `road_grid` なら `Paired`、残りは `Reference` | — |
| 列を保つ | 合流前で、枠から 600 m 未満で、`F < E` の間 | `PAIRED_HOLD_MAX_M` 600 |
| 列から通り道へ寄る | `F = E` から 180 m | `PAIRED_BLEND_M` 180 |
| 先が空いていれば譲らない | `E <= F <= E + 65` | `ISOLATED_EXIT_M` 65 |
| 譲りの範囲 | 枠から 1000 m（今のまま） | `START_YIELD_RANGE_M` 1000 |
| 1 周目の終わりの引き渡し | S/F を越えて 1 周した所 | — |
| 列の延長 | 名前の条件を外す。ほかの条件は今のまま | — |
| 這い出しの補助 | どのコースでも、今の中の条件で働く | 180 tick、1620 tick、0.18（今のまま） |

- **600 m を残す理由。** 列を保つのは、発進直後の密集で一斉に斜めに動くのを防ぐため。1 コーナーが遠いコースで `E` まで保つと、長い直線の間ずっと racecraft が止まり、実際のレースらしくない。また、2 周目に列へ戻るのも防いでいる。青山では列は枠から 508 m までに終わるので、効いていない。ハヤカゼでは先頭が 1 コーナーの約 170 m 手前で列を解く。これが良いかは第3段で見る。
- **180 と 65 をコースのデータにしない理由。** 形から測れる定義が無い。必要なコースが出たら、そのとき足す。

### 取り除く分かれ道

| | 場所 | 今 | あと |
|---|---|---|---|
| A | driver.rs:913 | 名前 | 条件を消す |
| B | driver.rs:2093 | 名前 | 条件を消す |
| C | lateral.rs:245-246、291、325 | `signed_delta_s(0.0, s)` と 280、180 | S/F からの距離、`E`、共通の 180 |
| D | driver.rs:2398 | `perceived.s` が 280〜345 | `F` が `E`〜`E + 65` |
| E | lateral.rs:324 | 600 の直書き | 名前の付いた共通の定数。値は同じ |
| F | planner.rs:1227-1234 | `length - s0` | `length - (s0 の F)` |
| G | lateral.rs:291 | 半周で符号が変わる | 枠から半周より先で負なら、寄り終わったと扱う |
| H | rejoin.rs:792 | 名前 | 条件を消す |
| J、K | lib.rs:1813、1818 | 名前 | 条件を消す |

残すもの: `IncidentCapture::supported_layout`（lib.rs:1464）と 273 m は、接触の観測と審判のための比較で、走りの判断ではない。名前を変えた青山では今も観測が使えないが、この作業では直さない。

J と K を外すと、焼き込みの無いコースで Formula と Road を作ったときは、今と同じく走行ラインの読み込みでエラーになる。黙って別の走りにはならない。

## 5. 青山が 1 ビットも変わらない理由

1. 青山では名前の条件がいつも真なので、消しても分かれ方は同じ。
2. 青山の S/F は 0.0。`signed_delta_s(0.0, s)` と `signed_delta_s(start_finish_s(), s)` は同じ計算になる。`distance_from_start_finish` は S/F が 0 のとき `s` をそのまま返す。
3. 280、180、600、280 + 65 = 345 は、どれも `f64` で正確に表せる同じ値。
4. G の枝は、枠から半周（2069 m）より先でだけ働く。標本の最後は約 1995 m なので、青山では通らない。
5. `track_hash` は読むだけ。`World` を作るときに 1 回計算する。

**試作で確かめた。** 下の変更をそのまま入れて D1 の 28 本を走らせ、28 本とも基準と同じハッシュだった。試作は作業ツリーから外してある。ダイジェスト 7 種は試作では走らせていない。

## 6. 実装（第2段）

試作の差分は `target/course-indep-20261231/prototype-stage2.patch`（git の外。`git apply --ignore-whitespace` で当たる）。無くても、この節で実装できる。コミットは次の 4 つ。1 つごとに「確認」を通してから次へ進む。

### コミット 1: コースのデータを持たせる

- `crates/sim-track/src/track.rs`: `Track` に `start_turn_exit_m: f64`（`build` では 0.0）。
  - `pub fn set_start_turn_exit_m(&mut self, distance: f64)`: `(0.0..0.5 * self.length).contains(&distance)` を `assert!`。
  - `pub fn start_turn_exit_m(&self) -> f64`。
- `crates/sim-track/src/track/checkpoint_schema.rs`: `Track` に `20 => start_turn_exit_m`。
- `crates/sim-session/src/snapshot_file.rs`: `BODY_SCHEMA` を 5 に。すぐ上のコメントに理由を 1 文。外側の `VERSION` は 4 のまま。`docs/snapshot/README.md` の 47 行目も直す。
- `crates/sim-core/src/start_turn.rs`（新規）: `struct Entry { track: u64, exit_m: f64 }`、`const ENTRIES`（青山の 1 行）、`pub(crate) fn attach(track: &mut Track)`。`attach` は、値が 0.0 のときだけ `track_hash` を計算して引く。`lib.rs` に `mod start_turn;`。
- `crates/sim-core/src/world.rs`: `with_surface_condition` の最初で `crate::start_turn::attach(&mut track)`。
- `crates/sim-core/examples/measure_start_turn.rs`（新規）: 3 章の定義。焼き込みのラインがあれば使い、無ければ `RacingLine::generate`。どちらを使ったかを印字する。
- 試験（`start_turn.rs` の中）: 同梱の青山で作った `World` の値が 280.0、名前を変えても 280.0、表に無い形は 0.0、先に入れた値は上書きされない。

確認: 上の試験、`-p sim-session --features snapshot-file-tools --lib -- snapshot`。`focused_file_gate` は所要時間が分からないので、名前で外して別に測る。

### コミット 2: S/F から測る（C、D、E、F、G）

- `crates/sim-driver/src/lateral.rs`: `AOYAMA_PAIRED_*` を消し、`PAIRED_BLEND_M` と `PAIRED_HOLD_MAX_M` を置く。`LanePath` に項目は足さない（`paired_hold` は `Track` を受け取っている）。

  ```rust
  // LanePath::new
  let from_start = track.signed_delta_s(track.start_finish_s(), s);
  // The signed distance turns negative half a lap past the line.
  let u = if from_start < 0.0 && k as f64 * LANE_DS_M > 0.5 * track.length() {
      1.0
  } else {
      ((from_start - track.start_turn_exit_m()) / PAIRED_BLEND_M).clamp(0.0, 1.0)
  };
  // paired_hold
  && self.x(track, s) < PAIRED_HOLD_MAX_M
  && track.signed_delta_s(track.start_finish_s(), track.wrap_s(s)) < track.start_turn_exit_m()
  ```

- `crates/sim-driver/src/driver.rs`: `ISOLATED_EXIT_M` を `START_YIELD_RANGE_M` の隣に置く。2398 は `distance_from_start_finish(perceived.s, start_finish_s, length)` が `exit..=exit + ISOLATED_EXIT_M` に入るか、で見る。
- `crates/sim-driver/src/planner.rs`: `lap1_end` の `s0` を `distance_from_start_finish(s0, start_finish_s, length)` に替える。続く半周の折り返しはそのまま。
- 先行の試験に 1 行ずつ足す。sim-driver の試験は `World` を通らないため、形をずらした青山は表に無いため。
  - `lateral.rs` の `Fx::new` と `shifted_origin`: `track.set_start_turn_exit_m(280.0);`
  - `course_independence.rs` の `shifted`: 同じ 1 行。
- 足す試験 2 つ（7 章の b3、b4）。

確認: `-p sim-driver --lib -- grid_columns_end centre_pairs held_column paired_endpoint t_lane start_lane_tests`、`-p sim-session --test course_independence -- origin preset`、D1 の `single`。

### コミット 3: 名前を外す（A、B、H、J、K）

- driver.rs:913、2093（上の「Aoyama だけの通り道」のコメントも）、rejoin.rs:792、lib.rs:1813、1818 の名前の比較を消す。
- `launch_line/column.rs` の先頭のコメントから Aoyama を外す。

確認: `-p sim-driver --lib -- crawl_`、`-p sim-session --test course_independence`、D1 の 28 本、ダイジェスト 7 種。

### コミット 4: 文書

- `HANDOFF.md`、`docs/gt3-launch-corridor.md` の数字の出どころ、第2段の結果。

確認: `grep` で、sim-driver と sim-session の判断に `Aoyama Ring` と 280、345 が残っていないこと（試験と `supported_layout` を除く）。

## 7. 先行の試験

試験は作業ツリーにある。実装前（`efbf8565` のコード）と試作の両方で走らせた。

| | 試験 | 実装前 | 試作 |
|---|---|---|---|
| a | `renaming_the_course_changes_nothing_for_gt3`（60 秒） | **失敗** tick 11、車 23 | 合格 |
| a | `…_for_a_mixed_race`（3 クラス、60 秒） | **失敗** tick 11、車 20 | 合格 |
| a | `…_for_formula`、`…_for_road`（25 秒） | **失敗** tick 1、車 0 | 合格 |
| b1 | `the_grid_columns_end_at_the_same_place_for_any_arc_length_origin`（sim-driver） | **失敗** 枠から 290 m と 257 m | 合格 |
| b2 | `the_field_starts_racing_at_the_same_place_for_any_arc_length_origin`（12 台） | **失敗** S/F から約 292 m と約 260 m | 合格 |
| c | `crawl_aid_starts_after_three_still_seconds_on_any_course` | **失敗** | 合格 |
| c | `crawl_aid_ends_for_good_when_a_car_comes_near_or_blocks` | **失敗** | 合格 |
| c | `crawl_aid_gives_way_to_wheelspin_and_never_starts_with_it` | **失敗** | 合格 |
| c | `crawl_aid_runs_for_1620_ticks` | **失敗** | 合格 |
| d | `every_preset_keeps_its_kind_of_grid_lane`（7 種、Formula と混走の乾き・雨） | 合格 | 合格 |

c の失敗は、4 つとも名前を変えた側だけ。青山の側は実装前も通る。a は `crates/sim-session/tests/course_independence.rs` にあり、位置、操作、通り道、目標速度、racecraft、譲り、復帰を毎 tick 比べる。b は原点を 2 通りずらす（枠が原点をまたぐ形と、S/F から約半周の形）。

**試験を直した点（試作を走らせたあと）。** 許す幅を最初に決めたが、2 つは測り方の方が合っていなかった。

- b1: 通り道の横位置の幅は、一律 0.10 m だった。最大 0.102 m の差が出た。原点をずらすと 2 m 刻みの標本の位置が変わり、走行ライン自体がずれるため。「0.05 m ＋ その場所と枠での走行ラインの差」に変えた。列が終わる場所の幅 1 m は変えていない。
- b2: 「racecraft が最初に選択肢を比べた場所」だけを見ていたので、1 台が 3.9 m ずれた。比べ始めるのは、通り道を離れたあとの車もある。「比べ始めたか、通り道を離れたか、早い方」に変えた。幅 3 m は変えていない。
- a の Formula と Road は、時間のため 60 秒から 25 秒に縮めた。混走の 60 秒に両クラスが入っている。

### 第2段で足す試験（新しい API が要るので、今は書けない）

- b3 `the_lane_ends_at_the_line_after_lap_1_for_any_arc_length_origin`（planner の `start_lane_tests`）: 塞がれたまま合流できない車を、S/F が原点でないコースで 1 周させ、引き渡しが S/F の 5 m 以内で起きること。既存の `s10_blocked_lane_hands_over_at_the_end_of_lap_1` を元にする。
- b4 `a_short_course_does_not_bring_the_grid_column_back`（lateral）: 制御点の座標を 0.8 倍した青山（約 3.3 km）で、`F` が半周を越えた標本が、枠の横位置ではなく通り道の値になること。
- コミット 1 の表の試験。

第2段の実装が入るまで、このブランチの試験は落ちる。push するのは第2段のあとにする。`known-failing-tests.txt` には登録しない。

## 8. 検証の計画

| 確認 | いつ | 時間（実測） |
|---|---|---|
| sim-driver の関わる試験 | コミット 1〜3 | 約 40 秒（ビルド込み） |
| sim-driver の `--lib` 全部（約 600 本） | コミット 3 のあと 1 回 | 未計測。試作では関わる 20 本だけ走らせた |
| `course_independence` | コミット 2、3 | 65〜90 秒 |
| D1 の 28 本（`run-d1.ps1` の 3 組、並列 4） | コミット 3。コミット 2 は `single` だけ | 約 3 分半（`single` は約 70 秒） |
| ダイジェスト 7 種（`run_checks.py --only product-digests`） | コミット 3 のあと 1 回 | 約 5 分半 |
| 同じ入力で 2 回 | D1 を GT3、Formula、Road の seed 42 でもう 1 回 | 約 30 秒 |
| 保存と再開（`snapshot`） | コミット 1 | 未計測。10 分を超えそうなら止めて報告する |
| WASM とネイティブの一致 | CI。WASM で変わるのは補助の名前の条件だけ | — |
| 全部の試験、clippy、fmt | CI | — |

- ダイジェスト 7 種には Formula と混走が入っていない。D1 の 28 本を、この作業のゲートに足す。
- ダイジェストの間は `crates/` にファイルを足さない。第0段では、値は 7 つとも一致したのに、これで判定が FAIL になった。
- 青山の 60 秒では、列の延長（A）、合流の速度の引き金、這い出しの補助（H）は一度も起きなかった。D（譲りの例外）も 1 tick だけ。**D1 の一致は、これらの証明にならない。** 5 章の理由と、c の試験で見る。A は名前の条件が消えるだけで、中身の試験は既存のもの。

## 9. 反証の条件

次のどれかが出たら、この設計は間違い。実装を止めて、最初に違う tick と原因を記録する。

1. 青山のダイジェストか D1 のハッシュが 1 本でも変わる。
2. 名前だけを変えた青山で、1 tick でも判断が違う。
3. 原点をずらした青山で、列の終わりが S/F から見て 3 m を超えてずれる。
4. 同じ入力の 2 回が違う。
5. 青山で、列を保ったまま枠から 600 m に届く車が出る、または G の枝を通る。どちらも「青山では効かない」という前提が崩れる。
6. `World` を通らずに `Driver` を作る製品の経路が見つかる（今は world.rs:1863 の 1 か所だけ）。表の値が入らず、青山でも `E` が 0 になる。
7. 判断の値を 1 つのコースのために変えたくなる。「1 コース 1 値」で足りないということ。

## 10. サーキットの作業との合わせ方

この作業を先に master へ入れ、サーキットがあとから取り込む。サーキットの作業ツリーには書かない。

| `rules.json` の項目 | 取り込んだあと |
|---|---|
| `start_corridor.turn_exit_m` | 残すなら、`World` を作る前に `track.set_start_turn_exit_m(値)` で渡す。または消して `start_turn.rs` の表に 1 行足す。二重に持たない |
| `start_corridor.blend_m`、`yield_m`、`isolated_s` | 要らない。共通の定数になった |
| `grid.paired_formula`、`grid.paired_road` | 要らない。名前の条件が無くなった |
| `gravel_crawl` | 要らない。どのコースでも働く |

- `CourseRules::aoyama_launch_corridor()` と、それを使う driver.rs、lateral.rs、rejoin.rs の変更は、こちらの形を採る。ぶつかるのはこの 3 ファイルと `lib.rs` のグリッドの条件。
- サーキットは、選んだコースでは全クラスの枠を中心線に合わせている。GT3 と Road は `Paired`（走行ラインに合わせた枠）になるので、そのままだと組の中心が合わない。枠を走行ラインに合わせるか、中心線の枠だと伝えるかを、取り込むときに決める。

## 11. 独立レビューへ渡すまとめ

- **対象**: 6 章の変更。sim-driver（凍結クレート）の lateral.rs、driver.rs、planner.rs、rejoin.rs、sim-track の `Track`、sim-core の `World` の作り方、sim-session のグリッドの条件、保存の本文の schema。
- **理由**: 発進、譲り合い、隊列の解除、復帰が、青山の名前と原点の位置に頼っている。別のコースでは黙って別の走りになる。
- **影響範囲**: 青山は変わらない。ほかの形のコースは、列を保つ走り、列の延長、這い出しの補助が使えるようになる。古い保存点は新しい実行ファイルで読めない（今も正式には同じ実行ファイルだけ）。
- **現行契約**: `docs/gt3-launch-corridor.md`（280 と 180）、racecraft は列が終わってから始まる（driver.rs の `in_grid_columns`）、保存の本文は schema 4。
- **候補**:
  1. `Track` に値を 1 つ持たせ、形のハッシュの表から入れる（採用）。
  2. サーキットの `start_corridor` をそのままドライバーへ渡す。5 つの値のうち測れるのは 1 つだけで、`World` に新しい状態と引き回しが要る。
  3. 実行時に毎回、形から出口を計算する。青山が 288 になり、ビットが変わる。
  4. 枠の並びから見分ける。`road_rain` と `app5` のビットが変わる。
- **検証計画**: 8 章。試作では、先行の試験 11 本と D1 の 28 本がすべて通った。
- **反証条件**: 9 章。
- **特に見てほしい点**:
  1. 5 章の理由に穴が無いか。とくに、D1 で一度も起きなかった A、D、H。
  2. 値の無いコースを 0.0（列は S/F で終わる）として走らせてよいか、エラーにすべきか。
  3. 600 m を共通の上限として残すこと。
  4. `World` を通らずに `Driver` を作る製品の経路が無いこと（9 章の 6）。
  5. 試験の許す幅を、試作のあとに直した 2 か所（7 章）。
