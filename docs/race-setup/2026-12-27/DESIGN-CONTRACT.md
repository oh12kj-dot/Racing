# レースの構成 Design Contract

状態: 草案（独立した点検の前）。基準 `c3c517b5`。前提は `00-inventory.md`。

## 0. KJ の決定（2026-12-27）

- 24 台より少ないレースを**作る**。この設計では 12〜24 台（依頼文の例 12〜23 台）。
- ピットの既定は「5 周以下はなし、6 周以上は義務 1 回」。
- ほかは依頼文の既定値どおり。

## 1. 構成 1 件

Rust `sim_session::race_setup::RaceSetup`、UE `FRaceSetup`。画面、保存、起動オプション、シリーズ、自動テストは、この 1 件を作るか読むだけにする。

| 項目（保存の名前） | 型と範囲 | 既定 | 画面の名前（まとまり） | 起動オプション | 今の製品と同じ値 |
|---|---|---|---|---|---|
| `class` | gt3 / formula / road / mixed | gt3 | Class（Cars） | `SimAppFormula`、`SimAppRoad` | gt3 / formula / road |
| `field_size` | 12〜24 | 24 | Cars on the grid（Cars） | なし | 24 |
| `lineup` | auto / auto_three（GT3 の 3 車種） / counts | auto | Line-up（Cars） | `SimAppMixed=`（2 は auto_three、3 は auto） | auto。`L_Expanded` 以外の地図で起動したときの既定は auto_three |
| `counts` | 車種 ID → 台数（GT3 5 車種、Road 17 車種） | 空 | 車種ごとの行（Cars） | なし | 空 |
| `grid` | usual / shuffled | usual | Starting order（Cars） | なし | usual |
| `laps` | 3〜30 | 5 | Laps（Race） | `SimAppLaps=` | 5 / 8 |
| `pit` | auto / none / optional / mandatory | auto | Pit stops（Race） | なし | auto |
| `conditions.weather_plan` | clear / rain | clear | Weather（Conditions） | `SimAppLightRain` | clear / rain |
| `conditions.start_time` | default / 09:00 / 13:00 / 17:00 / 19:30 | default | Time of day（Conditions） | `SimAppSunPath=` | default |
| `contact_damage` | bool | false | Contact damage（Rules） | `SimAppContactDamage` | false |
| `seed` | なし / u64（JSON では文字列） | なし（毎回ちがう） | Seed（Other） | `SimAppSeed=` | なし |
| `series` | bool | false | Series（Other） | `SimAppSeries=`（ファイル指定） | false |

`pit = auto` は、周回数が 5 以下なら none、6 以上なら mandatory に解く。周回数を変えると既定がついてくる。

`series` は今は ini（`RaceSpectator.Series/On`）にある。`RaceSetup.json` が無い初回だけ ini から読み、以後は構成が正本。

将来の項目（#93〜#96）は、この表に 1 行、行の登録表に 1 行、Rust の構造体の末尾に 1 項目を足す。

## 2. 構成から Pb2Config と顔ぶれへ

**Rust に置く。** 理由: プリセットと顔ぶれの表が Rust にあり、「1 ビットも違わない」をレースを走らせずに試験できる。画面の選べない判定も同じ関数を使える。

```
resolve(&RaceSetup, Compat) -> Result<Resolved, Reason>
Resolved { config: Pb2Config, field: Vec<Slot { class, model }>, arm, pit_windows, start_fuel_kg }
```

- クラスと周回数の組は、今のプリセットを呼んで作る: GT3 `app_gt3(lineup != auto_three, n)`、Formula `app(false, n)`、Road `app_road_laps` 相当。そのあと §3 と §4 の値を重ねる。
- 第0段 3 章の 12 通りで、`config` が `G(n)`・`F(n)`・`R(n)` と `==`、`field` が今の並びと一致することを試験にする。
- `Pb2Config` に足すのは `length_rules: LengthRules { Product58, AnyLength }`（既定 `Product58`）だけ。`resolve` は周回数が 5・8 のとき `Product58`、それ以外は `AnyLength` にする。今のプリセットと同じ値なので `==` が保たれる。
- **Compat**: 起動オプションだけで始める自動の起動（`bAutomation`）では `Compat::Options` を渡す。周回数の分かれ道と `Legacy` のピット、Road・Formula の「8 以外は 5」を今のまま残す。保存せず、画面からは作れない。これで `tools/` の手順の出力が変わらない。
- 台数は `Pb2Config` に入れず `field.len()` で渡す。

### 顔ぶれと並び

- `auto`・24 台: 今の表そのもの（`ROAD_GRID`、`spectator_gt3_grid_style`）。
- `auto`・n < 24: GT3 は表の先頭 n 枠。Road は `ROAD_GRID[floor(i*24/n)]`（i = 0..n-1。遅い順を保ち、車種が片寄らない）。Formula は n 台。
- `counts`: 合計は `field_size` と同じ。Road は `ROAD_GRID` に最初に現れる順（遅い順）に台数ぶん並べる。今の表の台数を指定すると今の表と一致する。GT3 は車種の番号順に、残りがある車種を 1 台ずつ順に置く（8/8/8 は今の 3 車種の並びと一致する）。
- `shuffled`: 解いた車種の並びを、種の `derive("grid_order")` で並べ替える。ほかの乱数の列は変えない。ドライバーの座り方は今のまま。
- ドライバーの力: `abilities()` の先頭 n 人に、今と同じ `seeded_field` を掛ける。24 台では今と同じ。

### 24 台より少ないとき

- `CARS = 24` は配列の容量として残す。車を回すループと、`PitPlan::for_field`・グリッド・戦略の台数だけを n にする。`TeamPit::update` は `i >= n` を見ない。
- UE は `SimMaxCars = 24` のまま、車を回す所を記録の `CarCount` にする。cook 済みの地図の余った車は隠す。順位表の行は `CarCount`。
- シリーズ: 台数が 24 でないときだけ、保存の 1 行目に台数を足す（24 台のファイルは今と同じ形）。シリーズ中はクラス・顔ぶれ・台数を固定し、変えるときは新しいシリーズを始めるかを聞く。

## 3. 周回数ごとの決まり

`short_race_rules(total_laps, class, length_rules)` の 1 つの関数にまとめる。

| 決まり | `Product58`（今のまま） | `AnyLength` |
|---|---|---|
| Formula の専用の並びと線 | 5・8 周 | 全周回数 |
| Road の専用の並びと線 | 5・8 周の晴れ | 晴れの全周回数（雨は今のまま無し） |
| green pass の準備、分離帯の復帰、横転リタイア | 拡張 GT3 の 5・8 周 | GT3 の全周回数 |
| 短いピット作業（GT3 9.5 秒、Formula 3 秒、Road） | 8 周で停車の決まりがあるとき | 停車の決まり（mandatory / optional）があるとき |
| `TeamPit` | 8 周 | 同上 |

義務 1 回の窓（整数の計算）: `first = (35N + 50) / 100`、`last = (65N + 50) / 100`、そのうえで `1 <= first <= last <= N-1`。

| N | 3 | 5 | 6 | 8 | 10 | 12 | 15 | 20 | 30 |
|---|---|---|---|---|---|---|---|---|---|
| 窓 | 1〜2 | 2〜3 | 2〜4 | **3〜5** | 4〜7 | 4〜8 | 5〜10 | 7〜13 | 11〜20 |

5 周の既定は none（今の `Disabled`）。5 周で mandatory を選んだときだけ窓 2〜3 を使う。

### 燃料

今の開始の燃料は GT3・Formula 70 kg、Road 20 kg（`consumables.rs`）。GT3 は約 1.4 kg/周（`docs/phase-6-tyres-fuel.md`）なので、Road は長いレースで足りなくなる恐れがある。

- N ≤ 8 は今のまま。
- N > 8 は `max(今の値, 1 周の消費 × (N+2) × 1.15)`。上限はタンク 90 kg。超えるクラスは、その周回数を選べなくする。
- 1 周の消費は第2段の最初にクラスごとに 1 周だけ測って表にする。`sim-vehicle` は変えない。

## 4. ピットの 3 つの形

| 形 | `PitCallPolicy` | 中身 |
|---|---|---|
| none | `Disabled` | 今のまま |
| mandatory | `Laps { first, last }` | 今のまま。窓は §3 |
| optional | 新 `Optional { first, last }`（窓は mandatory と同じ） | 得があるチームだけ呼ぶ。義務の違反も、完走の条件も無い |

optional の呼び方（`TeamPit`）:
- 得 = 残りの周回数 × タイヤで失っている 1 周の時間（自車の直近のラップの落ち `lap_pace` と摩耗からの見積もりの大きいほう）。
- 損 = ピットを通る時間（今の `projected_pit_s`）− 同じ区間を走る時間。
- 窓の中で、得 > 損 + 余裕（`TeamPit` の今の `confidence_margin`）のチームだけ呼ぶ。最後の周の強制（`Deadline`）は無い。
- 使うのは自車の情報と公開の計時だけ。乱数は使わない。

`Laps` と同じに扱う場所は `short_race_rules` と `pit` の配線の中だけ。`CheckerResults::mandatory` は `Optional` では `None`。

**危険**: 短いレースでは 25 秒前後の損を取り返せず、誰も呼ばない可能性が高い。第2段の合格の基準「呼ぶ車と呼ばない車が出る」は、30 周で確かめる。30 周でも出ないときは、値をいじらず止まって報告する。

## 5. 選べない組み合わせ（画面と Rust の検査の正本）

正本は Rust の `race_setup` の表。UE は `sim_race_setup_check` を選択肢ごとに呼び、返った理由の番号と文を出す。UE 側に条件を書かない。

| 番号 | 条件 | 画面の文 |
|---:|---|---|
| 1 | クラス混走と雨 | Mixed classes run in clear weather only |
| 2 | クラス混走とシリーズ | A series is for a single class |
| 3 | `counts` の合計が `field_size` と違う | Car counts must add up to the grid size |
| 4 | 19:30 で、#97 の夜が無い | Night needs the lights update |
| 5 | GT3+Formula、Road+Formula の混走（第4段で示せるまで） | These classes are not yet proven safe together |
| 6 | 燃料が足りない周回数 | This class cannot carry fuel for that many laps |
| 7 | 周回数・台数が範囲の外 | Out of range |
| 8 | 第4段の前のクラス混走 | Mixed classes are not available yet |

番号 3 は行を暗くせず、Start を暗くする。

## 6. 保存

場所は `FPaths::ProjectSavedDir()/RaceSetup.json`（パッケージ版は `%LOCALAPPDATA%\RaceSpectator\Saved`）。

```json
{
  "version": 1,
  "last": {
    "class": "gt3", "field_size": 24, "lineup": "auto", "counts": {}, "grid": "usual",
    "laps": 5, "pit": "auto",
    "conditions": { "conditions.weather_plan": "clear", "conditions.start_time": "default" },
    "contact_damage": false, "seed": null, "series": false
  },
  "slots": [ { "name": "Evening 12", "setup": { } }, null, null, null, null ]
}
```

- `.tmp` に書いてから置き換える（`Series.txt` と同じ）。
- スタートを押したときに `last` を書く。保存枠は 5 つ（保存・読み込み・名前の変更・消す）。「Reset to default」は画面の値だけを戻し、次のスタートで `last` になる。
- 壊れている、`version` が新しい、今は選べない値がある: 読まずに既定にし、ファイルを `RaceSetup.json.bad` に移し、画面に 1 行出す。
- `conditions` の中の知らない鍵は読み込み時に持ち続け、書き戻す。
- `LastRaceSetup.txt`（不具合を再現するための記録、読み戻さない）は今のまま残し、構成を 1 行足す。

## 7. 起動オプションと保存のどちらを使うか

| 起動 | 使うもの | 保存 |
|---|---|---|
| メニューを出す起動 | 保存した `last`。起動オプションで渡した項目だけ、その回は上書き | 上書きされた項目は、保存されている値のまま残す |
| 自動の起動（`bAutomation`） | 既定の構成＋起動オプション、`Compat::Options` | 読まない、書かない |
| `-SimAppRaceSetup=<ファイル>` | そのファイル（形は `RaceSetup.json`、`last` を使う）＋ほかの起動オプション。メニューは出さない | 読むだけ。壊れていたら失敗で終了する（既定に黙って戻さない） |

## 8. FFI

今の構造体と関数は形も意味も変えない。足すもの:

```c
typedef struct { uint32_t size, weather, start_minute /* UINT32_MAX = default */, reserved; } SimRaceConditions;
typedef struct {
  uint32_t size, klass, field_size, lineup, grid, total_laps, pit, contact_damage;
  uint32_t compat, arm, follow_gap_dr, follow_gap_geom;
  uint64_t seed;
  uint8_t  gt3_counts[8], road_counts[24];
  const SimRaceConditions* conditions;
} SimRaceSetupV2;
int32_t sim_race_create_from_setup(track, gt_spec, pit, const SimRaceSetupV2*, SimRace** out);
int32_t sim_race_setup_check(const SimRaceSetupV2*, uint32_t* reason);
const char* sim_race_setup_reason(uint32_t reason);
int32_t sim_race_field_slot(const SimRace*, uint32_t car, uint32_t* klass, uint32_t* model);
int32_t sim_race_class_positions(const SimRace*, uint32_t* out, uint32_t cap, uint32_t* written);  /* 第4段 */
```

- `seed` は UE が決めた値を渡す（「毎回ちがう」は今の時計の式のまま）。
- Formula は今と同じく `formula_x.spec.json` の中身で見分ける。
- 接触のダメージは `sim_race_create_from_setup` の中で、今と同じ呼び出しを作成直後に行う。
- ABI は 5（#97 が先に上げていれば、そのまま）。ヘッダは作り直し、`cargo test -p sim-ffi --test header` を通す。

## 9. 画面

今のスタートメニューの項目は残し、「Race setup」を 1 つ足す。同じ項目は構成の同じ値を見る。周回数の 2 つのボタンは「5 LAPS / 8 LAPS」のまま、ほかの値のときはどちらも点かない。

```
RACE SETUP                                        GT3 · 12 laps · 1 stop · Clear · Sunset
CARS        Class            [GT3] Formula AX-26  Road Sport  Mixed
            Cars on the grid   < 24 >
            Line-up          [Auto] Three models  By model
              Mercedes-AMG GT3 EVO   < 4 >   …（By model のときだけ出る）   total 24 / 24
            Starting order   [Usual] Shuffled
RACE        Laps               < 12 >
            Pit stops        [Default: 1 stop] None  Optional  1 stop
CONDITIONS  Weather          [Clear] Light rain
            Time of day      [Usual] 09:00  13:00  17:00  19:30（暗い）  Night needs the lights update
RULES       Contact damage   off
OTHER       Seed             [Random] Fixed: ______
            Series           [Single race] Series
SAVED       1 Evening 12   Load  Save  Rename  Delete      … 5 枠
            Reset to default                                              Back
```

- 画面の文字は英語。
- 行は新しい登録表 `RaceSetupTable.inl`（`SIMAPP_PANEL_*` と同じ形の `RACE_ROW_CHOICE / STEPPER / COUNTS / TEXT / TOGGLE`）から作る。#88 の表は起動オプションの持ち物で、構成は起動オプションではないので分ける。ボタンの描き方は `SRaceSettings` の部品を外に出して共有する。足りない部品は、数の上げ下げ、車種の台数の一覧、文字の入力。
- キー: 上下で行、左右で値、Enter で決定、Esc で戻る。
- 選べない選択肢は暗くし、行の右に理由を 1 行出す。
- 閉じるとメニューに要約の 1 行を出す。

## 10. 時間帯

1. 地図を読み込む。
2. `-SimAppSunPath=` があればそれ、無ければ構成の `start_time`（09:00 → morning、13:00 → noon、17:00 → sunset、default → 何も当てない）。
3. 決まった値を `CourseLook::SetSun()` で持たせる。`DayLight()` は `static` の初回計算をやめ、この値を読む。会場を組み立てる前に呼ぶ。
4. 今と同じ順で `ClearSky::Apply`、雨の見た目、カメラの色を当てる。

default では当たる値と順番が今と同じ。朝・夕方は今の `SunPresets` の見た目のまま使う（色温度の二重は直さない。直すと今の `-SimAppSunPath` の絵が変わる）。19:30 は暗くする。

## 11. クラス混走（第4・5段）

- 車ごとのクラスは `World` の車の要素に持つ。
- 車ごとにする値: 計画グリップ、消耗品、並びの準備、短いピット作業と最短停車時間、Formula の判定。路面は場全体のまま。
- 顔ぶれ: 既定は GT3 12 + Road 12（n 台なら GT3 が切り上げの半分）。速いクラスが前、クラスの間は 1 列（2 枠）あける。`shuffled` はクラスの中だけ。
- ピットの窓はクラスごと。周回数は全体の首位の周回数で、遅いクラスは少なく走る。遅いクラスの窓は、そのクラスの予想の周回数 `ceil(N × 速いクラスの 1 周 / 自クラスの 1 周)` に §3 の式を当てる（GT3 86.6 秒、Road 117.3 秒。8 周なら Road は 6 周で窓 2〜4）。
- 青旗: `BlueFlagCar` にクラスの速さの順を足し、後ろが速いクラスで近づいていれば、同じ周でも合図を出す。同じクラスの中は今と同じ。スイッチ `multi_class` の後ろ。
- 道を譲る動き: `sim-driver` を変える前に、必ず止まって KJ の「はい」を待つ。
- 順位: 全体は今の決まり。クラス順位は全体の順をクラスで絞ったもの。
- 記録: 車ごとのクラス、クラス順位、周回遅れの合図と抜き、クラス違いの合図と抜き。
- UE: 第0段の付録の分け方。会場の演出、実況の前提など場で 1 つのものは速いクラス。1 クラスでは今と同じ。
- シリーズと雨は選べない。

合格の基準（第4段、GT3 12 + Road 12、8 周の最初の 3 周の追いつきの場面）:

| 項目 | 基準 |
|---|---|
| クラス違いの追いつき 1 回あたりの接触 | 0.05 以下 |
| 遅いクラスが線を外れた回数（追いつかれている 2 秒の間に、自分の走行線から横に 1.0 m 以上動いた回数。追いつきが無い周の同じ車の回数を引く） | 追いつき 1 回あたり 0.1 以下 |
| 速いクラスが後ろで待たされた時間の中央値（車間 1.5 秒以内に入ってから抜くまで） | 3 秒以下 |
| コースの外に出た車 | 同じ種の 1 クラスのレースの同じ時間より増えない |

## 12. 変えないもの、確かめ方、速さ

変えないもの: `sim-vehicle`、`assets/tyres`、車の諸元、コース、今のプリセット関数、今の FFI、開始メニューの今の項目の意味。

| 段 | 確かめること | 長さ |
|---|---|---|
| 2 | 第0段の 12 通りが `==`、顔ぶれ（台数 12〜24、counts、shuffled）の表の試験 | 走らせない |
| 2 | ダイジェスト 7 種と `drive_review` の 8 つの型が同じ | 段の最後に 1 回 |
| 2 | 新旧の FFI が既定の構成で一致 | 2400 tick |
| 2 | 燃料の消費 | クラスごとに 1 周 |
| 2 | 3・10・15・20・30 周の義務の窓（GT3）: 全車が窓の中で入る、最後の周を飛ばさない | 窓の前後 |
| 2 | optional で呼ぶ車と呼ばない車が出る | 30 周の窓の前後 |
| 2 | 台数指定の Road と 12 台のレースで、最初の 600 m の接触が今の 24 台より増えない | スタートだけ |
| 3 | 保存と読み込み、壊れたファイル、新しい版 | UE の試験 |
| 3 | 既定の構成の画面が基準の揺れの範囲、朝・昼・夕方、12 台の順位表、`L_Expanded` の既定 | 固定の視点 |
| 3 | 30 周のレースのメモリ（`FSimFrame` の大きさ × 60 Hz × 時間。見積もりは 2〜3 GB） | 起動の記録から計算し、実測する |

速さの予算: Rust の 1 ステップは 1 クラスで +1%、混走で +3% まで。メニューと構成の画面は 100 ms 以内。混走のメモリは今の最も重い 1 クラスの +15% まで。HUD の p95 は +0.1 ms まで。同じ PC で、ほかの計測が無いときに、基準と交互に 3 回ずつ測って中央値を比べる。

順番の条件: 走行の作り直しが master に入るまで第2段を始めない。入ったら取り込み、ダイジェストを取り直してから始める。
