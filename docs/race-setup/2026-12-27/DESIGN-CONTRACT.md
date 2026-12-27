# レースの構成 Design Contract

状態: 第3版。独立した点検は APPROVED WITH NOTES で、指摘は反映した（末尾の 13 章）。第2段で決まった値と変わった所は 14 章で、本文と違うときは 14 章が正しい。基準は `c3c517b5`、第2段は走りの作り直しが入った `98a037aa`。前提は `00-inventory.md`。

## 0. KJ の決定（2026-12-27）

- 24 台より少ないレースを**作る**。下限は 1 台（KJ 2026-12-27。1 台だけの走行にも使う）。範囲は 1〜24 台。自動の起動・試乗・ガレージを今の道に残すことも承認（KJ 2026-12-27）。クラス混走は 2 台以上。
- ピットの既定は「5 周以下はなし、6 周以上は義務 1 回」。
- 周回数の上限は 30 のまま（KJ 2026-12-27）。
- 義務より多いピット（2 回以上）はこの作業に入れず、作戦の作業 #94 の依頼文に足した（KJ 2026-12-27）。
- クラス混走に小雨を入れる（KJ 2026-12-27）。
- ガレージの試乗は広げない（KJ 2026-12-27）。
- タイヤの摩耗を 8 周以上で、燃料の作戦を 10 周以上（GT3 と Road）で、レースの長さに合わせて効かせる。いつも効き、切る項目は画面にも保存にも作らない（KJ 2026-12-27「off はいらない」）。このため**画面から始める 8 周は、今の製品と違う結果になる**。5 周（既定の構成）は今のまま。今の 8 周のプリセットと、それを使う自動の起動・ダイジェストは変えない。
- ほかは依頼文の既定値どおり。

## 1. 構成 1 件

Rust `sim_session::race_setup::RaceSetup`、UE `FRaceSetup`。画面、保存、起動オプション、シリーズ、`-SimAppRaceSetup=` を使う起動は、この 1 件を作るか読むだけにする。今の自動の起動・試乗・ガレージは今の道のまま通す（§7）。

| 項目（保存の名前） | 型と範囲 | 既定 | 画面の名前（まとまり） | 起動オプション | 今の製品と同じ値 |
|---|---|---|---|---|---|
| `class` | gt3 / formula / road / mixed | gt3 | Class（Cars） | `SimAppFormula`、`SimAppRoad` | gt3 / formula / road |
| `field_size` | 1〜24 | 24 | Cars on the grid（Cars） | なし | 24 |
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
resolve(&RaceSetup, seed) -> Result<Resolved, Reason>      // 種は並べ替えと燃料の選び方だけに使う
Resolved { class, config: Pb2Config, field: Vec<Slot { class, model }>, arm, start_fuel_kg: Vec<f64>, wear: Option<StrategyWear> }
RaceSession::new_from_resolved(track, spec, pit, seed, &Resolved)
```

- `new_from_resolved` は新しい入口で、**設定を上書きしない**。今の `new_with_config` は Road の設定を `app_road_laps` で作り直す（`lib.rs:1255-1268`、8 以外は 5 周になる）ので、新しい道は通さない。今の入口は 1 行も挙動を変えない。中の共通部分は、顔ぶれ・台数・燃料を引数に取る 1 つの関数にする。
- クラスと周回数の組は今のプリセットを呼んで作り、§3 と §4 の値を重ねる: GT3 `app_gt3(lineup != auto_three, n)`、Formula `app(false, n)`、Road は `app_road_laps` と同じ項目を周回数を丸めずに作る。
- 第0段 3 章の 12 通りで、`config` が `G(n)`・`F(n)`・`R(n)` と `==`、`field` が今の並びと一致することを試験にする。さらに、**作ったあとのセッション**の周回数、ピットの形、台数、車ごとの諸元、開始の燃料を確かめる。
- `Pb2Config` に足すのは `length_rules: LengthRules { Product58, AnyLength }`（既定 `Product58`）だけ。`resolve` が `Product58` にするのは「5 周でピット none」と「8 周で mandatory」の 2 つだけで、ほかは全部 `AnyLength`。12 通りはこの 2 つに入る。
- クラスと渡した諸元が食い違う（`formula` なのに `formula_x` でない）ときは作成の誤りにする。
- 台数は `Pb2Config` に入れず `field.len()` で渡す。

### 顔ぶれと並び

- `auto`・24 台: 今の表そのもの（`ROAD_GRID`、`spectator_gt3_grid_style`）。
- `auto`・n < 24: GT3 は表の先頭 n 枠。Road は `ROAD_GRID[floor(i*24/n)]`（遅い順を保ち、車種が片寄らない）。Formula は n 台。
- `counts`: 合計は `field_size` と同じ。Road は `ROAD_GRID` に最初に現れる順（遅い順）に台数ぶん並べる。今の表の台数を指定すると今の表と一致する。GT3 は車種の番号順に、残りがある車種を 1 台ずつ順に置く（8/8/8 は今の 3 車種の並びと一致する。拡張の 4/4/8/4/4 を指定しても `auto` の並びとは同じにならない。画面では別のものとして扱う）。
- `shuffled`: 解いた車種の並びを、種の `derive("grid_order")` で並べ替える。ほかの乱数の列は変えない。Formula は全車同じ車なので暗くする（§5 の 10）。
- ドライバーの力: `abilities()` の先頭 n 人に、今と同じ `seeded_field` を掛ける。24 台では今と同じ。

### 24 台より少ないとき

- `CARS = 24` は配列の容量として残す。車を回すループは全部 n にする（`lib.rs` の `0..CARS` は、グリッド・ピット予定・戦略のほか 1776・1799・1852・1968・2226 付近にもある）。
- `team_pit.rs:159, 166` は配列を作る中で `cars[i]` を引くので、`i < n` の確認を足す。
- Formula のピット枠の逆順（`lib.rs:1605-1607`）は、枠 `CARS-1-i` を使う（出口側から。24 台では今と同じ）。
- 1 台のレースなど、全車がリタイアして首位が規定の周に届かないときは、記録が満杯になるまで続けず、全車が走行中でなくなった時点で終える（`FFieldFinish`。新しい道だけ）。
- 試験: 1・2・12・23 台で、作成、FFI の全部の読み出し、1 周の完走。
- UE は `SimMaxCars = 24` のまま、車を回す所を記録の `CarCount` にする。cook 済みの地図の余った車は隠す。順位表の行は `CarCount`。
- シリーズは §6。

## 3. 周回数ごとの決まり

`short_race_rules(config, class)` の 1 つの関数にまとめる。

| 決まり | `Product58`（今のまま） | `AnyLength` |
|---|---|---|
| Formula の専用の並びと線 | 5・8 周 | 全周回数 |
| Road の専用の並びと線 | 5・8 周の晴れ | 晴れの全周回数（雨は今のまま無し） |
| green pass の準備、分離帯の復帰、横転リタイア | 拡張 GT3（`auto`）の 5・8 周 | GT3 の全部の顔ぶれ、全周回数 |
| 短いピット作業（GT3 9.5 秒、Formula 3 秒、Road） | 8 周の拡張 GT3・Formula・Road | ピットの決まりがあるとき、全部の顔ぶれ |
| `TeamPit` | 8 周の GT3・Formula・Road | ピットの決まり（mandatory / optional）があるとき |

`auto_three`（3 車種の GT3）の 8 周は、今は短い作業も green pass の準備も無い。`Product58` のときはそのまま。

義務 1 回の窓（整数の計算）: `first = (35N + 50) / 100`、`last = (65N + 50) / 100`、そのうえで `1 <= first <= last <= N-1`。

| N | 3 | 5 | 6 | 8 | 10 | 12 | 15 | 20 | 30 |
|---|---|---|---|---|---|---|---|---|---|
| 窓 | 1〜2 | 2〜3 | 2〜4 | **3〜5** | 4〜7 | 4〜8 | 5〜10 | 7〜13 | 11〜20 |

5 周の既定は none（今の `Disabled`）。5 周で mandatory か optional を選ぶと `AnyLength` で窓 2〜3。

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

今 `Laps` だけを見ている場所と、`Optional` の扱い:

| 場所 | `Optional` |
|---|---|
| `lib.rs:1408`（`road_stop`。Road のピットレーンを有効にする） | 同じに扱う |
| `lib.rs:1550-1580`（短い作業、`TeamPit`） | 同じ |
| `lib.rs:1632-1643`（`StrategyAi` を動かさない） | 同じ（動かさない） |
| `pit.rs:322`（`call_for_team_strategy`） | 呼び出しを受ける |
| `pit.rs:413-430`（自動の呼び出し、窓切れ） | 自動では呼ばない。窓を過ぎて入れなかった車は**呼び出しを取り消す**（リタイアにしない） |
| `pit.rs:458, 469, 569`（期限、ピットレーンの判定、停車の回数） | 違反を数えない。停車は最大 1 回 |
| `CheckerResults::mandatory` | `None` |

`pit.rs` に `Laps` を見る所がほかに無いかは、第2段の最初に全部数えて、この表に足す。

optional の呼び方（`TeamPit`、窓の中の周の呼び出し地点で 1 回）:
- `per_lap = max(pace_loss, K_wear × wear)`（秒/周）。`pace_loss` は今の `lap_pace` の直近の落ち、`wear` は自車の 4 輪の最大。
- `gain = per_lap × (残りの周回数)`。
- `loss = projected_pit_s − 同じ区間を走る時間`（`projected_pit_s` は今の式）。
- `gain > loss + margin` のとき呼ぶ。`margin` は今の `confidence_margin` と同じ値（雨か、最短停車が 6 秒未満＝Formula の `short_service` は 0.28。それ以外は、9.5 秒の GT3 と Road を含め、窓の最初の周 0.42、あと 0.20）。
- `K_wear`（摩耗 1.0 で失う秒/周）は、第2段で走らせる前に、今回の記録とタイヤのファイルから決めて事前に登録する。走らせた結果を見て直さない。
- 使うのは自車の情報と公開の計時だけ。乱数は使わない。
- 式は入力の表の単体試験で確かめる。走行は `start_tyre_wear` を上げた短い場面（`new_from_resolved` に試験専用の受け口を置く）を先にし、30 周は 1 回だけ。

**危険**: 短いレースでは 25 秒前後の損を取り返せず、誰も呼ばない可能性が高い。第2段の合格の基準「呼ぶ車と呼ばない車が出る」は 30 周で確かめ、出ないときは値をいじらず止まって報告する。

## 4b. タイヤと燃料の作戦

倍率は `Resolved` に持ち、`Pb2Config` には入れない（12 通りの `==` は保たれる）。周回数だけで決まり、利用者が切る項目は無い。この章の「Off」は、試験だけが使う `resolve_without_wear`（FFI に出さない）で作った同じ構成のレースを指す。Off と 7 周以下では、新しい計算を 1 つも通らない。`sim-vehicle`・`sim-driver`・`assets` は変えない。

| 周回数 | タイヤの倍率 | 燃料の作戦 |
|---|---|---|
| 3〜7 | なし | なし |
| 8〜9 | あり | なし |
| 10〜30 | あり | GT3 と Road で、ピットが mandatory のとき |

Formula は停車が 3 秒で給油の余裕（約 7 kg）が小さいので、タイヤだけ。optional と none は、開始時に全部積む（§3 の燃料）。

周の数え方: `N_c` は自クラスの予想の周回数（1 クラスなら `N`、混走は §11）。`laps_completed` はグリッドからの通過を 1 と数えるので（`GRID_LINE_CROSSINGS`）、残りの周は `N_c + 1 − laps_completed`。この章の `N` は全部 `N_c` と読む。

**タイヤ**
- `life` = 倍率 1 で、最も減る車輪の摩耗が 1.0 になる周回数。採用した値では 39 周で約 0.375（`docs/phase-6a-calibration.md` の 1.81e-8 の 0.7506 が、`docs/phase-6-tyres-fuel.md` 3 章末の付け直しで半分）なので、GT の試験車で**約 104 周**。第2段の最初に、クラス・タイヤ・天気ごとに 1 台で測る。
- `m = clamp(q × life / N_c, 1, 16)`。`q` は mandatory と optional で 1.0、none で 0.7（崖 `w_cliff` 0.8 の前で走り切れる）。life 104 なら 8 周で 13、10 周で 10.4、15 周で 6.9、30 周で 3.5。窓の最後に入る車の摩耗は約 0.65。`q` は「タイヤの効き」の基準に合わせて決める。
- 掛ける所は、レースを作るときのタイヤの値の写しの `k_wear_per_j` と、ドライバーに渡す `CompoundBrief::deg_per_lap_nominal`（`world.rs:1545` で渡す値）。見込みは技量が低いほど用心の倍率 `c = 1 + 3.5 × (1 − 技量)` が掛かるので（`grip_belief.rs` の `plan_with`）、車ごとに `0.00133 × (m + c − 1) ÷ c` を渡す。用心の分は今と同じ大きさで残る。`m` をそのまま掛けると、技量 0.4 の車は 8 周の 5 周目にグリップを約 27% 低く見込み、遅くなりすぎる（この式なら約 10%）。
- `TeamPit` の `decide` に渡す値は、摩耗を `(wear / m) × (8 / N_c)`、`pace_loss` を `m` で割ってから今の 0〜4 秒に切った値にする。今の式は 8 周の窓で合わせてあり、`(wear × 42).min(3.0)` で頭打ちになるので、そのままだと窓の最初の周に集まる。8〜30 周の全部で式だけの試験をし、30 周の呼ぶ周の分布も出す。§4 の optional の式は実際の摩耗を使う。

**燃料**
- 停車を延ばさない給油だけを使う。`R = 23.5 kg`（9.5 秒 × 2.5 kg/秒の内側。タイヤ交換と給油は同時に進む、`vehicle.rs:826-856`）。
- 必要な総量 `T = p × (N_c + 2) × 1.05`。`p = p0 × mf`。`p0` は倍率 1 の 1 周の消費で、集団で走った車の上位 10% の値（車種・天気ごとに第2段で測る）。
- クラスで 1 つの倍率 `mf = max(1, 2R / (1.05 × (N_c + 2) × クラスの p0 の中央値))`。写した諸元の `thermal_efficiency` を `mf` で割り、`idle_flow_kg_s` に `mf` を掛ける。GT3 を 1.4 kg/周とすると 10 周で約 2.7 倍、30 周で 1.0 倍。
- 開始の燃料は 3 通り: 重い `T`、中間 `T − D/2`、軽い `T − D`。`D = min(R, G ÷ (x × k))`。`G` = 軽い車の得の目標 1.5 秒、`x` = 重さ 1 kg あたりの 1 周の差（第2段で測る）、`k` = 窓の最初の周。長いレースほど `D` を小さくして、軽い車が有利になりすぎないようにする（`D = R` のままだと 30 周で 3.5〜12 秒の差になる）。給油はタイヤ交換と同時で時間がかからないので、軽い案は序盤の得のぶんやや有利なままで、代わりに入る周を選べない。チームごとに、新しい乱数の列 `derive("fuel_plan")` とグリッドの位置から選ぶ（後ろほど軽いほうを選びやすい。1 台のときは中央の位置として扱う）。ほかの乱数の列は変えない。
- 入れる量は停車した時に `clamp(p × (残りの周 + 1) × 1.05 − 今の燃料, 0, R)`。`PitWiring::refuel_kg` は車ごとにする。停車枠が S/F 線の前か後かで 1 周ずれないことを試験する。
- 車ごとの窓の最後 `last_i = min(last, 今の燃料で 1 周ぶんの余裕を残して届く周)`。`first` より前になる組み合わせは `resolve` が開始の燃料を足して直す。`last` を読む所は全部 `last_i` にする: `TeamPit` の `Deadline`、`defer_on_recovery` の `c.laps == self.last`、予備の `plan.stop_lap.fill(last)`（`lib.rs:1589`）。
- 開始の燃料を車ごとに渡す口を `World` に足す（混走でも使う）。全車同じ値なら今と 1 ビットも違わないことを試験する。
- 軽い車の得は「重さ 1 kg あたりの 1 周の差 × R × 停車までの周」。文書の目安 0.01〜0.035 秒/kg では 10 周で 1〜4 秒。失うのは、入る周を選ぶ余地。

**合格の基準**（第2段。先に 1 台で測り、値を登録してから走らせる）

| 項目 | 基準 |
|---|---|
| Off の 12 通り | 今と 1 ビットも違わない |
| 自分のゴールまでの燃料切れ | 0 台（全部の周回数の計算の試験と、10 周 3 種・30 周 1 回）。ゴール後に、最後の車を待つ間の燃料切れは別に数えて報告する |
| 停車時間の中央値 | 同じ型の Off より +0.5 秒以内 |
| 入る周の散らばり（8・10・15 周、固定の種 3 つ） | 1 つの周に 60% を超えて集まらない |
| タイヤの効き | 窓の最後の周に、新品より 1 周 1.0〜3.0 秒遅い。技量 0.4・0.65・0.9 の 1 台ずつで測る（技量が低いほど用心の分が増える、`grip_belief.rs`） |
| none の 8 周と 30 周 | 1 台で走り切り、コースの外に出ない |
| 軽いスタートの得（1 台、停車まで。10・15・30 周） | 1.0〜2.0 秒（目標 1.5）。届かなければ燃料は弱いと報告して止まる |
| 3 通りの燃料 | 10・15・30 周で、それぞれの最も速い停車の周どうしを比べ、差が 3 秒以内で、3 つの周回数の全部で同じ 1 つが勝つことがない。軽い案がいつも勝つなら、値を隠さず報告して止まる |
| 接触・コースの外・スピン（1 台・1 周あたり） | 同じ種の Off の 1.2 倍以内 |

「入る周」や倍率の値を結果に合わせて直すのは 2 回まで。範囲（タイヤ 1〜16 倍）を出たくなったら止まる。画面の順位表の下のパネルは燃料とタイヤをすでに出すので、新しい表示は作らない。

## 5. 選べない組み合わせ（画面と Rust の検査の正本）

正本は Rust の `race_setup` の表。UE は `sim_race_setup_check` を選択肢ごとに呼び、返った理由の番号と文を出す。UE 側に条件を書かない。

| 番号 | 条件 | 画面の文 |
|---:|---|---|
| 1 | （欠番。クラス混走の雨は選べる） | — |
| 2 | クラス混走とシリーズ | A series is for a single class |
| 3 | `counts` の合計が `field_size` と違う | Car counts must add up to the grid size |
| 4 | 19:30 で、#97 の夜が無い | Night needs the lights update |
| 5 | GT3+Formula、Road+Formula の混走（第4段で示せるまで） | These classes are not yet proven safe together |
| 6 | 燃料が足りない周回数 | This class cannot carry fuel for that many laps |
| 7 | 周回数・台数が範囲の外 | Out of range |
| 8 | 第4段の前のクラス混走 | Mixed classes are not available yet |
| 9 | 録画が上限（4 GiB）を超える周回数（§8） | Too long to record on this PC |
| 11 | 混走で、どちらかのクラスが 0 台 | Each class needs at least one car |
| 10 | Formula の `shuffled` | All Formula cars are identical |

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
- 壊れている、`version` が新しい: 読まずに既定にし、ファイルを `.bad` に移して画面に 1 行出す。
- 今は選べない値（消えた車種など）: その構成（`last` か枠）だけ既定に戻し、元のファイルの写しを `.bad` に残して 1 行出す。ほかの枠は残す。
- `.bad` が既にあるときは `.bad2`、`.bad3` と番号を足す（古いものを消さない。同じ中身の写しがあれば作らない）。
- `conditions` の中の知らない鍵は持ち続けて書き戻す。
- `LastRaceSetup.txt`（不具合を再現する記録、読み戻さない）は今のまま残し、構成を 1 行足す。

**シリーズ**: `Series.txt` は種・周回数・着順だけで、クラスを持たない。
- `Series.txt` の形は、24 台なら今と同じ。24 台でないときだけ 1 行目に台数を足す。
- 横に `Series.setup.json`（クラス、顔ぶれ、台数、並び）を置く。シリーズ中に違う構成でスタートすると、新しいシリーズを始めるかを聞く。
- 「新しいシリーズ」は `Series.txt` と一緒に `Series.setup.json` も消す。
- `Series.setup.json` が無い（今までのシリーズ）ときは、次のレースの構成を書いて、そのまま続ける（今の挙動）。

## 7. 起動オプションと保存のどちらを使うか

起動の区分は 1 つの関数で決め、区分ごとに試験する。当てはまる区分が 2 つあるときの順は「ガレージ・試乗 → 構成ファイル → メニューの試験 → メニュー → そのほか」。ガレージへの移動は地図を読み直すので `WantsStartMenu` が真になるが（`RaceGarageRoom.cpp:376`、`RaceStartup.cpp:212`）、メニューからガレージや試乗を選んだ場合も今の道を通し、`last` を書き換えない。

| 区分 | 条件 | レースの作り方 | 保存 |
|---|---|---|---|
| 構成ファイル | `-SimAppRaceSetup=<ファイル>` | ファイルの `last` ＋ほかの起動オプション。新しい FFI。メニューは出さない | 読むだけ。壊れていたら失敗で終了（黙って既定にしない） |
| メニュー | `WantsStartMenu` が真（試験でない） | 保存した `last`。起動オプションで渡した項目（雨、ダメージ、種、時間帯、`Mixed=2/3`、`Series=`）はその回だけ上書き。`-SimAppPreset=` か `-SimAppFollowGap=` があるメニューの起動は、今と同じく新しい FFI の該当の引数に渡し（`preset` が製品以外なら今の道にする）、保存しない。新しい FFI | 読み書きする。上書きされた項目は、保存されている値のまま |
| メニューの試験 | `-SimAppSettingsTest`、`StartMenuTest…` | 既定の構成。`-SimAppRaceSetup=` があればそのファイル | 利用者のファイルを読まない、書かない |
| そのほか全部 | 自動の起動（`bAutomation`）、試乗、ガレージ、`-SimAppNoVenueWalls` だけ、など | **今の道のまま**（今の `DecideRace` と今の FFI。`-SimAppPreset=`、`Mixed=0/1`、1〜50 周、周回の上限なし、8 以外は 5 の丸めを含めて変えない） | 読まない、書かない |

これで `tools/` の手順の出力は変わらない。依頼文の「自動テストも 1 件を作るか読むだけ」からは外れ、今の道が 1 本残る。今の道は今の挙動を保つためだけのもので、項目は足さない。

## 8. FFI

今の構造体と関数は形も意味も変えない。足すもの:

```c
typedef struct { uint32_t size, weather, start_minute /* UINT32_MAX = default */, reserved; } SimRaceConditions;
typedef struct {
  uint32_t size, klass, field_size, lineup, grid, total_laps, pit, contact_damage;
  uint32_t arm, follow_gap_dr, follow_gap_geom, series;   /* series は「混走とシリーズ」の判定だけに使う */
  uint64_t seed;
  uint8_t  gt3_counts[8], road_counts[24];
  const SimRaceConditions* conditions;
} SimRaceSetupV2;
int32_t sim_race_create_from_setup(track, gt_spec, pit, const SimRaceSetupV2*, SimRace** out);
int32_t sim_race_setup_check(const SimRaceSetupV2*, uint32_t frame_bytes /* 0 = 判定しない */, uint32_t* reason);
const char* sim_race_setup_reason(uint32_t reason);
/* レースを作らずに呼べる。UE は車を作る前にこれで枠ごとの車種を得る */
typedef struct { uint32_t klass, model; } SimFieldSlot;
int32_t sim_race_setup_field(const SimRaceSetupV2*, SimFieldSlot* out, uint32_t cap, uint32_t* written);
int32_t sim_race_class_positions(const SimRace*, uint32_t* out, uint32_t cap, uint32_t* written);  /* 第4段 */
```

- `seed` は UE が決めた値を渡す（「毎回ちがう」は今の時計の式のまま）。
- Formula は今と同じく `formula_x.spec.json` の中身で見分ける。
- UE は `PrepareCars` がレースの作成（ワーカースレッド）より先なので、枠ごとの車種は `sim_race_setup_field` から得る。`SimRace` には触らない。
- UE は「枠 → 車種」の 1 つの表を持ち、今の `sim_road_family_for_slot` と `GT3Cockpit.BodyStyle` を読んでいる所（音、雨、ピットの人、ガレージなど）をこの表に置き換える。Road の「17 車種が全部いる」確認（`RaceField.cpp:194-205`）と、GT3 の「cook 済みの車体順と同じ」確認（`:274-279`）は、表と一致することの確認に変える。
- GT3 の車体: 地図の 24 組は 5 車種が 4/4/8/4/4 台。枠の車種が違うときは、その車種の組を 1 つ写して（部品の actor を複製して）その枠に置き、元の組を隠す。1 車種 24 台まで作れる。第3段の最初にこれだけを試し、できなければ止まる。
- **録画**: 今の容量は `120 秒 × (周+1) + 300 秒` で、満杯は正常終了の扱いになる。新しい道では 1 周を GT3・Formula 130 秒、Road 160 秒、雨はさらに 1.25 倍にする（今の道は変えない）。`1 フレームの大きさ × 60 × 秒` が 4 GiB を超える周回数は選べない（§5 の 9）。判定は Rust に置き、1 フレームの大きさは検査の引数で UE から渡す。第3段で実際の大きさを起動の記録から取り、超えるなら止まって報告する。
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

`ClearSky::Apply` は `BeginPlay` で、メニューより先に走る。画面で選んだ時間帯は、そのあとで当て直す。

1. 最初の `Apply` の前に、地図の太陽・空の光・空・霧の元の値（色温度の使用、雲の影の強さを含む）を控える。
2. スタートのとき、時間帯が起動時に当てたものと違えば、控えた値に戻してから当て直す。
3. 値は `-SimAppSunPath=` があればそれ、無ければ構成の `start_time`（09:00 → morning、13:00 → noon、17:00 → sunset、default → プリセットを当てない）。`CourseLook::SetSun()` で持たせ、`DayLight()` は `static` の初回計算をやめてこの値を読む。
4. 今と同じ順で太陽のプリセット、`ClearSky::Apply` の残り、雨の見た目、カメラの色を当てる。

合格の基準: (a) default は今の固定の視点と基準の揺れの範囲。(b) 画面で選んだ 09:00・13:00・17:00 が、`-SimAppSunPath=morning`・`noon`・`sunset` で起動した絵と基準の揺れの範囲。(c) 09:00 を選んで走り、メニューに戻って default を選ぶと (a) と同じ。

朝・夕方は今の `SunPresets` の見た目のまま使う（色温度の二重は直さない）。19:30 は暗くする。

## 11. クラス混走（第4・5段）

- 車ごとのクラスは `World` の車の要素に持つ。
- 車ごとにする値: 計画グリップ、消耗品、並びの準備、短いピット作業と最短停車時間、Formula の判定。路面は場全体のまま。小雨の混走は、消耗品を車ごと（GT3・Formula は `race_rain`、Road は `road_summer`）にし、線と並びは各クラスの今の小雨と同じものを使う（Road は `road_grid` なし）。付けるタイヤの温度（`PitWiring::fit_temp_c`）、`TeamPit` の `tyre_optimum` と `min_stop`、ダッシュの `compound_id`（`world.rs:2047-2067`）も車ごとにする。§4b の `m`・`mf`・給油量はクラスの `N_c` で計算する。
- 顔ぶれ: 既定は GT3 12 + Road 12（n 台なら GT3 が切り上げの半分）。`counts` でクラスごとの台数と車種を自由に変えられる（合計は `field_size`、各クラス 1 台以上）。速いクラスが前、クラスの間は 1 列（2 枠）あける。`shuffled` はクラスの中だけ。
- ピットの窓はクラスごと。周回数は全体の首位の周回数で、遅いクラスは少なく走る。遅いクラスの窓は、そのクラスの予想の周回数 `ceil(N × 速いクラスの 1 周 / 自クラスの 1 周)` に §3 の式を当てる（GT3 86.6 秒、Road 117.3 秒。8 周なら Road は 6 周で窓 2〜4）。
- 青旗: `BlueFlagCar` にクラスの速さの順を足し、後ろが速いクラスで近づいていれば、同じ周でも合図を出す。同じクラスの中は今と同じ。スイッチ `multi_class` の後ろ。
- 道を譲る動き: `sim-driver` を変える前に、必ず止まって KJ の「はい」を待つ。
- 順位: 全体は今の決まり。クラス順位は全体の順をクラスで絞ったもの。
- 記録: 車ごとのクラス、クラス順位、周回遅れの合図と抜き、クラス違いの合図と抜き。
- UE: 第0段の付録の分け方。会場の演出、実況の前提など場で 1 つのものは速いクラス。1 クラスでは今と同じ。
- シリーズは選べない。

合格の基準（第4段、GT3 12 + Road 12、8 周）。GT3 の先頭が Road の最後尾に追いつくのは 4 周目ごろなので、**4〜6 周目**を測る（途中からの再開は無いので、最初から走って 6 周目で打ち切る）。固定の種 3 つを合わせる。クラス違いの追いつきが合計 20 回に届かなければ「判定不能」とし、合格にしない。

| 項目 | 基準 |
|---|---|
| クラス違いの追いつき 1 回あたりの接触 | 0.05 以下 |
| 遅いクラスが線を外れた回数（追いつかれている 2 秒の間に、自分の走行線から横に 1.0 m 以上動いた回数。追いつきが無い周の同じ車の回数を引く） | 追いつき 1 回あたり 0.1 以下 |
| 速いクラスが後ろで待たされた時間の中央値（車間 1.5 秒以内に入ってから抜くまで） | 3 秒以下 |
| コースの外に出た車 | 同じ種の 1 クラスのレースの同じ時間より増えない（1 台あたり） |

小雨は GT3+Road を同じ表・同じ 3 つの種で 1 回測る。測る周は、小雨の 1 周を測ってから同じ式で決める。小雨のコースの外に出た車は、同じ種の小雨の 1 クラスと比べる。

ほかの組は、追いつきが始まる周（`遅い 1 周 ÷ (遅い 1 周 − 速い 1 周)`）から 3 周を測る。Road+Formula は約 2.8 周目なので 8 周レースの 3〜5 周目。GT3+Formula は約 7.5 周目なので、10 周レースの 8〜10 周目。1 周は第4段の最初に 1 台ずつ測り直して、測る周を走らせる前に確定する。

## 12. 変えないもの、確かめ方、速さ

変えないもの: `sim-vehicle`、`assets/tyres`、車の諸元、コース、今のプリセット関数、今の FFI、開始メニューの今の項目の意味。

| 段 | 確かめること | 長さ |
|---|---|---|
| 2 | 第0段の 12 通りが `==`、顔ぶれ（台数 12〜24、counts、shuffled）の表の試験 | 走らせない |
| 2 | §4b の表（摩耗と燃料） | 1 台の測定、8・10・15 周は窓の終わりまで、完走は 10 周 3 種と 30 周 1 回 |
| 2 | ダイジェスト 7 種と `drive_review` の 8 つの型が同じ | 段の最後に 1 回 |
| 2 | 新旧の FFI が既定の構成で一致 | 2400 tick |
| 2 | 燃料の消費 | クラスごとに 1 周 |
| 2 | 3・10・15・20・30 周の義務の窓（GT3）: 全車が窓の中で入る、最後の周を飛ばさない | 窓の前後 |
| 2 | optional の式の単体試験。摩耗を上げた短い場面で呼ぶ。30 周で呼ぶ車と呼ばない車が出る | 30 周は 1 回、窓の終わり（20 周）で打ち切る |
| 2 | 台数指定の Road と 12 台のレースで、最初の 600 m の 1 台あたりの接触（1 kN 以上の tick）が今の 24 台より増えない。種は `0x6C0A0051`・57631・88579 の合計 | スタートだけ |
| 3 | 保存と読み込み、壊れたファイル、新しい版 | UE の試験 |
| 3 | 既定の構成の画面が基準の揺れの範囲、朝・昼・夕方、12 台の順位表、`L_Expanded` の既定 | 固定の視点 |
| 3 | 1 台のレースの中継カメラ、順位表、実況、ゴールとリタイアの終わり方 | 3 周を 1 回、短いリタイアを 1 回 |
| 3 | 30 周のレースのメモリ（`FSimFrame` の大きさ × 60 Hz × 時間。見積もりは 2〜3 GB） | 起動の記録から計算し、実測する |

速さの予算: Rust の 1 ステップは 1 クラスで +1%、混走で +3% まで。メニューと構成の画面は 100 ms 以内。混走のメモリは今の最も重い 1 クラスの +15% まで。HUD の p95 は +0.1 ms まで。同じ PC で、ほかの計測が無いときに、基準と交互に 3 回ずつ測って中央値を比べる。

順番の条件: 走行の作り直しが master に入るまで第2段を始めない。入ったら取り込み、ダイジェストを取り直してから始める。

## 13. 独立した点検（2026-12-27、別の Opus）

1 回目の判定は **REJECTED**（第1版、`722066b4`）。

| 指摘 | 内容 | 対応 |
|---|---|---|
| B1 | Road の構成がセッションの中で上書きされる | 直した（§2 の `new_from_resolved`） |
| B2 | 5 周の義務・任意のピットが成り立たない | 直した（§2・§3 の `Product58` は 2 つだけ） |
| B3 | `Optional` を扱う場所が足りない | 直した（§4 の表） |
| B4 | UE が車を作る時点で顔ぶれを知れない | 直した（§8） |
| B5 | 互換の指定では今の起動を表せない | 直した（今の道を残す、§7） |
| B6 | 混走の合格基準が空振りする | 直した（4〜6 周目、20 回未満は判定不能） |
| S1 | 起動の区分に穴 | 直した（§7） |
| S2 | 時間帯の順番が実現できない | 直した（§10） |
| S3 | 選べない値で保存枠が全部消える | 直した（その構成だけ戻す。`.bad` は写しを残す） |
| S4 | シリーズの固定を判定する記録が無い | 直した（`Series.setup.json`） |
| S5 | 録画の容量とメモリに線が無い | 直した（§8、4 GiB） |
| S6 | 任意の停車の式が未定義 | 直した（§4）。`K_wear` だけは第2段の走行前に登録する |
| S7 | `auto_three` の扱いが今と違う | 直した（§3） |
| S8 | 24 台未満の細部 | 直した（§2） |
| S9 | クラスと諸元の食い違い | 直した（作成の誤り） |
| O1〜O3 | Formula の並べ替え、接触の測り方、4/4/8/4/4 | 直した（§5、§12、§2） |

2 回目（差分だけ、`45016abe`）の判定は **APPROVED WITH NOTES**。blocking は無い。

| 指摘 | 内容 | 対応 |
|---|---|---|
| N1 | ガレージと試乗が「メニュー」に入る | 直した（§7 の優先順） |
| N2 | GT3+Formula は 4〜6 周目に追いつきが無い | 直した（§11） |
| N3 | 停車の `margin` の条件が読み違えられる | 直した（§4） |
| N4 | 録画の上限を Rust だけで判定できない | 直した（§8） |
| N5 | `.bad` の増え方、シリーズの消し方、上書きできる項目、試験の受け口 | 直した（§4・§6・§7） |

承認の条件: `sim-driver` の変更は含まない（オーナーの「はい」が要る）。`K_wear` は走らせる前に値と根拠を登録する。GT3 の車体の複製は未実証で、第3段の最初に試し、できなければ止まる。

### 4b 章の点検（2026-12-27、同じ点検者）

1 回目（`68d4c0ee`）は **REJECTED**。対応:

| 指摘 | 対応 |
|---|---|
| F1 タイヤの寿命の根拠が古い（約 40 周ではなく約 104 周） | 直した。上限も 16 に |
| F2 長いレースで窓の最初の周に集まる | 直した（`8 / N_c` と `pace_loss / m`） |
| F3 燃料の余裕が足りない | 直した（`(N_c + 2) × 1.05`、集団の上位 10%） |
| F4 既定の 5 周が拒否されうる | 切る項目をなくしたので消えた |
| F5〜F10 周の数え方、車ごとの期限、基準の空振り、技量、1 台、小雨の混走 | 直した |

2 回目（`d5811dad`）は **APPROVED WITH NOTES**。R1（燃料の 2 つの基準が両立しない）、R2（技量の低いドライバーが遅くなりすぎる）、R3（30 周の散らばり）、R4（`pace_loss` を割る順番）を反映した。

## 14. 第2段で決まった値と、変わった所（2026-12-28）

測った値と判定は `03-stage2-measurements.md`。

| 章 | 本文 | 実際 |
|---|---|---|
| 2 | `resolve(&RaceSetup)` | 種も受け取る（`shuffled` と燃料の選び方に使う） |
| 4 | 呼び出しを取り消すのは窓を過ぎた車 | チームが決めた周にレーンへ入らなければ取り消す。横のコースを通り過ぎても、速度違反を記録しない |
| 4 | `K_wear` は第2段で登録 | 5.0 秒/周（任意のピットのレースを走らせる前に登録） |
| 4b | `life` はクラスで約 104 周 | 車種・天気ごとの表。Road は約 2 倍長く、倍率が上限の 16 に当たる周回数がある |
| 4b | `m` はクラスで 1 つ | 車ごと。中央値より減りの速い車種は、その車種の `life` で倍率を下げる |
| 4b | `q` は 1.0 | 停車があるとき、晴れ 0.85・小雨 0.70。停車なしは 0.7 のまま |
| 4b | 見込みは `0.00133 × (m + c − 1) ÷ c` | 同じ形。公称の値を車種の `life` とタイヤの落ち方で直し、`World::set_brief_extra_wear` で渡す |
| 8 | 構造体の `reserved` | `series` にした（§5 の番号 2 を Rust で判定するため） |
| 8 | ABI は 5 | 5 に上げた |

## 15. 給油の時間（KJ の決定 2026-12-28）

KJ は「軽いスタートの車だけ停車を長くする」案を、なぞのペナルティでフェアでないとして退け、**入れた量に比例して停車が延びる**形を選んだ。§4b の「停車を延ばさない給油」と「停車時間の中央値は Off +0.5 秒以内」は、10 周以上の GT3・Road の義務ピットでは、この章に置き換える。

- 停車の仕事の時間 = 車ごとのタイヤ交換の時間 + `r` × 入れた量 [kg]。`r` は同じクラス・同じレースの全車で同じ。重い・軽いを見る分岐は作らない。
- `r = 1.1 × x × (窓の最初の周 + 最後の周) ÷ 2`。`x` は 1 kg あたりの 1 周の差（A3）。1 kg を積まずに窓の真ん中まで走った得と、その 1 kg を停車で入れる損がほぼ釣り合う。1.1 は、軽く始めた車がゴールでも軽いぶん。
- 1 回に入れる上限 23.5 kg、入れる量、開始の燃料、窓は変えない。8・9 周、7 周以下、Formula、任意、なし、今の製品の道では `r` は 0。
- 同じ日の KJ の決定: 入る周の集まり・コースの外と立て直し・タイヤの効きの外れは受け入れる。任意のピットが同じ周に集まる件は #94 へ。Road のピットの詰まりは別の作業へ。
