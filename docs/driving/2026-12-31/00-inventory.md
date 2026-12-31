# 第0段: コース依存の棚卸し、判断の記録の道具、基準の組み方

2026-12-31。土台は `course-indep-20261231`（origin/master `5cbd5b10` ＋文書）。走りの判断のコードは変えていない。行番号は `5cbd5b10` のもの。「確認」はコードか計測で確かめたこと、「推測」はそうでないこと。

## 1. 要点

1. **名前の条件が分けているのは、グリッドの通り道だけではない（確認）**。`GridLane::Paired` の間（`paired_hold`）は `in_grid_columns` が真になり、racecraft が止まる（driver.rs:983、1828）。名前が違うと `Reference` になり、racecraft が 8 m/s から動く。青山のファイルの名前だけを変えた GT3 seed 42 では、tick 11 で最初の差が出て、racecraft の選択が出るのは tick 714 → 140、通り道（Lane）の終わりは tick 1069 → 283 になった。
2. **名前の条件だけでは、ハヤカゼの接触は説明できない（1 seed だけの観察）**。同じ走行で接触は 0 件 → 0 件。ハヤカゼの 14 件には、別の要因（1 コーナーまでの距離、走行ラインとグリッドの横のずれなど）も要る。
3. **見落とし 4 つ**: `paired_hold` の `x < 600`（枠から 600 m）、1 周目の終わりの引き渡しの `track.length() - s0`（座標の原点が前提）、`signed_delta_s(0, s)` の半周の折り返し、混走の Formula が名前に関係なく青山の 280/180 を使うこと。2 章の表の C、E、F、G。
4. **製品プリセットのダイジェスト 7 種には、Formula も混走も入っていない（確認: `tools/check/product_digest`）**。既定 8 の Formula のグリッドを変えても、7 種では分からない。4 章の D1 のハッシュをゲートに足すべき。
5. **止まる条件に当たっている**: サーキットの作業が sim-driver と `lib.rs` のグリッドの行をもう変えている。指示書では、第1段まで進めて止まる。

## 2. 4 つの判断に届くコース依存

| | 場所 | 今の条件 | 種類 | 青山 | ほかのコースで起きること |
|---|---|---|---|---|---|
| A | driver.rs:913（発進: 列の延長 `column::extend`） | `track.name() == "Aoyama Ring"`、ほかに `green_prep`、乾き、枠から 1000 m 以内など | 判断・名前 | GT3 の乾きだけで使える | 使えない。黙って無くなる |
| B | driver.rs:2093（発進: `GridLane`） | `centre_grid` → `CentrePaired`。そうでなく（`green_prep` か `road_grid`）かつ名前 → `Paired`。残りは `Reference` | 判断・名前 | GT3 と乾きの Road は `Paired` | `Reference`。racecraft が 8 m/s から動く |
| C | lateral.rs:245-246、291、325（隊列の解除: 280 m、合流 180 m） | `signed_delta_s(0.0, s)` | 判断・距離・原点 0 | S/F が 0 なので正しい | `CentrePaired` は名前を見ないので、混走の Formula は青山の 280/180 で動く。S/F が原点と違うと、別の場所を指す |
| D | driver.rs:2398（隊列の解除: `280.0..=345.0`） | `perceived.s`（弧長そのもの） | 判断・距離・原点 0 | 出口〜出口＋65 m | 上と同じ。別の場所で働く |
| E | lateral.rs:324（隊列の解除: `x < 600.0`） | 枠からの距離。**指示書に無い** | 判断・距離 | 列の終わりは最大 508 m（計測）なので効かない | 1 コーナーの出口が枠から 600 m より先だと、曲がる前に列が解ける。ハヤカゼ（772〜860 m）が当たる |
| F | planner.rs:1227-1234（隊列の解除: 1 周目の終わり） | `track.length() - s0`。**指示書に無い** | 判断・原点 0 | S/F が 0 なので正しい | S/F が原点と違うと、S/F ではなく座標の原点で引き渡す |
| G | lateral.rs:291（通り道の 2000 m の標本） | `signed_delta_s` は半周で折り返す。**指示書に無い** | 判断・距離 | 半周 2069 m、標本の最後は約 1995 m なので折り返さない | 全長が約 4.0 km より短いと、窓の後ろの方で合流が取り消され、枠の横位置へ戻る |
| H | rejoin.rs:792（復帰: 這い出しの補助） | 名前 かつ `Drive::Crawl` | 判断・名前 | 使う | 使わない |
| I | driver.rs:2086、2332（譲り合い: `START_YIELD_RANGE_M` 1000） | 枠からの距離（`start_distance`） | 共通の値 | — | 半周で折り返すので、全長 2 km 未満でだけ終わらない。4〜5 km のコースでは意味が変わらない |
| J | lib.rs:1813（Formula のグリッド） | 名前 ＋ `real_grid`、`start_lanes`、`paired_grid` | 判断とデータの両方 | 中心線の枠、`prepare_formula_grid`、計画のグリップ 0.88 | 走行ラインの枠、`Reference`、GT3 用の付け方 |
| K | lib.rs:1818（Road のグリッド） | 名前 ＋ 同上 ＋ 乾き | 判断とデータの両方 | `prepare_road_grid`、計画のグリップ 0.80 | 0.72 の計画、`Reference`、発進前の回転合わせも無い |

共通の値で、コースに依らないもの: `D_LANE_MAX_M` 400（枠から）、`V_LANE_REL_MPS` 40、`LANE_WINDOW_M` 2000。racecraft の `opening` は周回数で見るので、S/F に従う。

### 判断ではないもの（この作業の外）

| 場所 | 中身 |
|---|---|
| racing_line.rs:130、`baked_dive_limits.rs` | 形のハッシュで引く焼き込み。名前は入らない |
| lib.rs:295 `call_s: 3300`、`race_setup.rs` の `measured()`、`mixed.rs` の `field_lap_s` | ピットと摩耗のデータ |
| lib.rs:1464 `supported_layout`、incident_history.rs:371（273 m） | 観測。**名前も比べる**ので、名前を変えた青山では接触の観測と審判が `UnsupportedTrack` になる |
| lib.rs:2921 `length() - s` | チェッカーの tick の中の割合。原点 0 が前提。順位の決め方の問題で、4 つの判断ではない |
| `mixed.rs:270` `BESIDE_LINE_SLOTS` 26 | 走行ラインの横に置ける枠の数。青山で決めた数（推測: ほかのコースでは合わない） |
| UE の `IsAoyamaRing()`（TrackMesh.h:86） | 見た目だけ |

### 起動経路ごとの通り道（確認）

| 経路 | 通り道 | A | H | 備考 |
|---|---|---|---|---|
| `gt3_5`、`gt3_8`、設定画面の GT3 | `Paired` | 使える | 使える | `LengthRules::AnyLength` ではどの周回数でも |
| `gt3_5_rain` | `Paired` | 使えない | 使える | A は乾きだけ（`clear_road_release`） |
| `road` | `Paired` | — | 使える | |
| `road_rain`、`app5`、`legacy` | `Reference` | — | 使える | **枠は 2 列（legacy は間隔が違う）でも `Reference`** |
| Formula（7 種に無い） | `CentrePaired` | — | 使える | 雨も同じ |
| 混走（`mixed.rs`、7 種に無い） | Formula は `CentrePaired`、GT3 と乾きの Road は `Paired` | GT3 の乾き | 使える | Formula の準備は名前を見ない |
| 予選の 1 台 | クラスと同じ | — | 使える | 2 周、`AnyLength`。1 台でも列を保つ |
| 試乗 | Road は `Paired`、GT3 と Formula は周回の上限が無いので `Reference` | — | 使える | ガレージは同じ `Setup` の道 |
| FFI | 上の全部 | | | `sim_race_create*` は同じ `RaceSession` に入る |
| WASM | `Reference` | — | 使える | default、pb2、app（上限なし）だけ。名前が効くのは H だけ |
| 途中からの再開 | 保存したときのまま | | | `LanePath`、`GridLane`、`Track` を丸ごと保存する |

## 3. 指示書の既定と食い違う所

- **既定 3（枠の並びから決める）は、そのままでは使えない。**
  - 枠は千鳥で、横に並ぶ 2 台はいない（前後に 8 m ずれる）。「同じ列に 2 台」ではなく「2 列」で見る必要がある。
  - 走行ラインに合わせた枠では、組の横の間隔は 3.2〜5.2 m で、4.234 m（`d_lat` の 2 倍）にならない（seed 42 の計測）。揃うのは走行ラインからの横位置（±2.117）の方。中心線の枠では逆に、`t` が ±2.117 で揃う。
  - 並びだけで決めると `road_rain` と `app5` が `Reference` から `Paired` に変わり、青山のビット一致が壊れる。クラスと天気の条件（`green_prep`、`road_grid`）は残すこと。既定 2 の「明示されたレースの形式」に入る。
  - 案: 枠を作る側（sim-session）が、使った基準（走行ラインか中心線か）と列の数をドライバーに渡す。車が自分の `t` から推し量る形にはしない。
- **既定 4: 1 コーナーの出口は、曲率では 280 m にならない。** 青山の 1 コーナーは S/F のすぐ先から始まり、曲率がしきい値 0.0005〜0.002 を下回るのは 240 m。差は 40 m で、止まる条件の 10 m を超える。

  | 定義 | 青山 | 今の値との差 | ハヤカゼ |
  |---|---:|---:|---:|
  | 中心線の曲率の終わり | 240 | 40 | 860〜866 |
  | 走行ラインが、コーナーのあと外側へいちばん膨らむ所 | 約 288 | 約 8 | 約 920 |

  2 つ目なら 10 m に収まるが、ちょうどではない。既定どおり「コースのデータに 280 を書き、道具の値 288 を添える」が選べる。数字は D1 の `t_ref` から読んだ ±1 m の値で、道具を書くときに 0.5 m の刻みで出し直す。
  - 解除の 280〜345 は「出口〜出口＋65 m」と書ける。180 と 65 は形からは出ない。共通の長さとして残す案と、コースのデータにする案がある。
- **既定 4 の続き: ハヤカゼで出口を 860〜920 m にすると、長い直線の間ずっと列を保ち、racecraft が動かない。** 今の `x < 600` が残れば、先頭は約 595 m で解ける。どちらが正しいかは設計の判断で、契約に書く（E の扱い）。
- **既定 7 は合っている。** 補助の中の条件に、コースに依るものは無い。
- **既定 8: Formula は雨でも 2 列のまま。** 名前を外すとき「2 列の枠がある」は `real_grid` と `start_lanes` で足りる。焼き込みが無ければ、今もエラーで止まる。
- **既定 12（復元のときに入力から作り直す）は、今の作りに合わない。** `ResumeInputs` が持つのは入力のハッシュだけで、`load_snapshot_file` は `Track` やドライバーを保存した中身から読む。新しい値を `Track` か `Driver` か `LanePath` に置くなら、保存の形が変わる。版を上げるか、レースの間ずっと共有する値として別に渡すかを契約で決める。
- **第1段の S/F をずらす試験は、製品の組ではできない。** `track_hash` は `s = 0` から 1 m ごとの位置で作るので、原点をずらすと焼き込みが見つからず、GT3・Formula・Road は始まらない。次の 2 つで代える。
  - `LanePath`、`Planner`、`World`（`RacingLine::generate`）で組む小さな試験で、原点をずらす。
  - 製品の組では、`start_finish` だけを変える（ハッシュは変わらない。グリッドは別の場所になる）。

## 4. サーキットの作業（読んだだけ。HEAD `e507f0b7`、`75262fcb` との差は文書だけ）

### rules.json の形

`schema_version`、`track_id`、`geometry_fingerprint`、`grid`{`lateral_m`, `world_lateral_m`, `stagger_m`, `paired_formula`, `paired_road`, `road_models`}、`pit_call_s`、`first_corner_exit_s`、`start_corridor`{`turn_exit_m`, `blend_m`, `yield_m`, `isolated_s`} または null、`asphalt_grip`、`gravel_crawl`、`default_laps`、`description`、`calibration`。読み込みは `sim-track/src/course_rules.rs`（知らない項目はエラー）。

- コミットされているのは青山の分だけ。ハヤカゼの仮の版は `target/circuits-20261230/hayakaze-rules-probe/`（`start_corridor` は null、`gravel_crawl` は false、`first_corner_exit_s` は 859.5）。
- `isolated_s` は弧長そのもの、`turn_exit_m` は S/F から、と基準が混ざっている。
- `grid.paired_*` と `gravel_crawl` は、名前を印に置き換えたもの。既定 2 が禁じる形なので、そのまま使わない。

### 差分がしていること

| ファイル | していること | この作業への影響 |
|---|---|---|
| driver.rs | 1000 と 280〜345 を `CourseRules::aoyama_launch_corridor()` から読む。**名前の比べ 2 か所は残る** | 第2段と同じ行。必ずぶつかる |
| lateral.rs | 280 と 180 を同じ所から読む。原点 0 と 600 は残る | 同上 |
| rejoin.rs | 名前の条件の後ろに `gravel_crawl` を足した。名前は残る | 同上 |
| lib.rs:1813、1818 | `course` があれば `paired_formula` / `paired_road`、無ければ名前。`course` があると GT3 も Road も中心線の枠になる | 同上。選び方の考えも違う |
| mixed.rs | 枠とデータを `course` から読む。`prepare_formula_grid` は無条件のまま | ハヤカゼの混走の Formula は、青山の 280/180 で走る |
| world.rs、racing_line.rs | 選んだコース用のラインの付け方（`attach_selected_course_lines`、車種ごとの焼き込み）。ドライバーを作る所は触らない | ぶつかりは小さい |

読む先が**青山の決まった値**なので、どのコースのドライバーも青山の数字を使う。数字の置き場所が変わっただけで、依存は取れていない。

ハヤカゼの GT3 は、中心線の枠なのに `Reference` で走っている（走行ラインから −8.1 m、右の列）。中心線の枠に合うのは `CentrePaired`。第3段の最初に見る所。

### 統合の順番

1. 今の時点では、2 つのブランチの試しの統合はぶつからない（こちらが文書だけのため）。第2段のあとは driver.rs、lateral.rs、rejoin.rs、lib.rs でぶつかる。
2. こちらを先に master へ入れ、サーキットが取り込むのがよい。サーキットは `aoyama_launch_corridor()` の呼び出しと `gravel_crawl` を捨て、`build_selected_course` の拒否を外す。
3. こちらで `rules.json` を作るなら、`start_corridor` の名前だけをそろえる。サーキットの読み込みは全項目が必須なので、項目を減らしたファイルは向こうでは読めない。**同じファイル名で中身が違うと、取り込みで必ずぶつかる**。形を契約で先に決める。
4. 能力の作業（#105）は `abilities.rs` だけで、重ならない。#99 は対象の行に触れていない。

### 使える計測（`target/circuits-20261230/`）

- `t4-aoyama-baseline/`: 青山の GT3、Formula、Road × 3 seed（10 Hz のログ）。
- `full-lap-state/t4-d1/{aoyama,hayakaze}/{decisions,pairs,log}.csv` と `hayakaze-yield-speed/speed-review.csv`、`runs/index.csv`。

## 5. 判断の記録の道具

サーキットの D1 は `target/circuits-20261230/full-lap-state/t4-d1/probe.rs` にあり、コミットされていない。`setup_probe.rs` の写しに記録を足したもの。`setup_probe.rs` はサーキットが変えているので、ぶつからないように新しい例として作った: [`crates/sim-session/examples/course_decisions.rs`](../../../crates/sim-session/examples/course_decisions.rs)。読むだけで、crates の `src` は変えていない。

- 1 tick・1 台で 1 行（green のあと）。経路と持ち主、通り道の距離・2 列か・延長したか・合流、発進の譲りと相手、racecraft の選択・相手・幅・譲り先、復帰と這い出し、計画の速さと横位置、操作の出力 6 つ、接触の力。
- `track_name=NAME` で、青山の名前だけを変えて走らせる。第1段の「名前だけ変えた比較」にそのまま使える。
- **確認**: サーキットの青山の D1 と、86,400 行・比べた 10 列が全部一致。第1段の前の名前だけの比較は、上の 1 章のとおり差が出る（今は落ちる試験）。
- **限界**: `crawl_aid` は操作の出力からの推定（復帰中、砂利、1 速、クラッチ 0、スロットル 0.32 超）。280〜345 の解除は直接は出ない。どちらも境目は第1段の単体の試験で押さえる。必要なら、読むだけの関数を第1段で `Driver` に足す。

**60 秒の青山では、次の道が 1 度も通らない（seed 42 の 4 組）**: 列の延長（A）、合流の引き金、這い出しの補助（H）。280〜345 の中の譲りは、混走の 1 tick だけ。racecraft が先に引き継ぐため。ダイジェストと D1 が同じでも、A・D・H を正しく直した証拠にはならない。単体の試験が要る。

## 6. 基準の計測

T4: 1 kN 以上の接触の始まりを車ごとに数え、最後の接触から 60 tick は数え直さない。停止は、元の契約では**60 秒の時点**で 1 m/s 以下（引き継ぎの「1 m/s 以下が 60 秒」は言い方が違う）。道具は両方を書く: `slow_at_end` が元の定義、`stopped` が 60 秒続いた台数。

組（製品の設定画面で選べるもの。5 周、停止なし）: GT3（5/5/5/5/4）、Formula、Road（17 車種）、混走 4 種（GT3＋Road、Formula＋GT3、Formula＋Road、3 クラス）。GT3 の車種の数は T4 の条件に合わせた。設定画面の「おまかせ」の並びとは違う（サーキットの計測では、おまかせの seed 42 は接触 4 件）。

```powershell
Set-Location C:\AI\App_Dev\Racing\build\wt-course-indep
. .\.session-env.ps1
cargo build --release --locked --offline -p sim-session --example course_decisions
powershell -ExecutionPolicy Bypass -File target\course-indep-20261231\run-d1.ps1 -Batch single -Label baseline   # 9 本、74 秒（済み）
powershell -ExecutionPolicy Bypass -File target\course-indep-20261231\run-d1.ps1 -Batch mixed  -Label baseline   # 12 本、見込み 2〜3 分
powershell -ExecutionPolicy Bypass -File target\course-indep-20261231\run-d1.ps1 -Batch rain   -Label baseline   # 7 本、見込み 1〜2 分
```

3 本ずつ並べて走る。見込みは 1 本 19〜32 秒の実測から出した。結果は `target\course-indep-20261231\runs\`、一覧は `index.csv`（`decisions.csv` のハッシュ付き）。第2段のあとは `-Label after` で走らせ、ハッシュを比べる。1 本約 31 MB、全部で約 0.9 GB。

### 取れた値（青山、60 秒）

| クラス | seed 42 | 77 | 1812594824 |
|---|---:|---:|---:|
| GT3 | 0 | 0 | 4 |
| Formula | 0 | 4 | 4 |
| Road | 10 | 4 | 4 |

停止はどれも 0。サーキットの青山の基準と、9 本とも同じ数。混走は seed 42 の 3 クラスだけ試し、接触 2 件。

### ダイジェスト 7 種

記録の値と 7 つとも一致（`target/checks/20261231-200716`）。ただし `run_checks.py` の判定は FAIL。走っている間に、この作業で `course_decisions.rs` を足したため（「入力が変わった」）。試験の実行ファイルはその前に作られていて、例は入っていない。正式な合格の記録が要るなら、コミットのあとに走らせ直す（約 330 秒）。

## 7. 契約（第1段）で決めること

1. `GridLane` を決める入力: 枠を作った基準と列の数＋今あるクラス・天気の条件（3 章）。
2. 出口の定義と置き場所: 280 をデータに書き、道具の値 288 を添えるか。180 と 65 を共通の値にするか。
3. `x < 600` の意味: 外す、共通の上限にする、出口までの距離から決める、のどれか。青山ではどれも結果が変わらないはず（計測の最大は 508 m）。
4. S/F から測る形への直し: C、D、F、G。青山のビットを保つため、S/F が 0 のときは今と同じ計算の順番にする（`distance_from_start_finish` と同じやり方）。
5. 新しい値を保存の形に入れるか（3 章の既定 12）。
6. ゲートに、D1 のハッシュ 28 本（乾き 21、雨 7）を足す。
