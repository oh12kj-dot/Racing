# 設計契約: ドライバーの個性（第1段）

基準: origin/master `754c2f1d`（走行の刷新 `racecraft_v2` が製品のプリセットで入）。根拠は第0段の [00-inventory.md](00-inventory.md)。
状態: 独立点検（Opus）で 1 回目 REJECTED（必須 11 件）。指摘を反映して再点検で **APPROVED WITH NOTES**。必須 4 件（回数、走行の分け方、製品の準備、off のシリーズ）も反映済み（[02-stage1-report.md](02-stage1-report.md)）。KJ の決定は §11、未決は §13。

## 0. 第0段からの前提の更新

- `defending_skill` は `racecraft_v2` が入のとき使われる（後ろの車に気付く間隔 0.3 秒×(1+d)、締める価値 0.2 秒×(1+d)）。`wet_skill` は今も使われない。
- `overtaking_skill` は進路を変えるコスト（`0.30 − 0.20×(overtaking+racecraft)/2` 秒）と、GT3・Road の戦術の視線に効く。
- `aggression`＋`risk_tolerance` は車のそばにいる時間の重み（`0.60 − 0.40×平均`）、危険への構え、追走の車間に効く。
- 下の型の値を式に入れた差は小さい（例: 広げた後でも進路を変えるコストは策士 0.125 秒、精密機械 0.19 秒）。
  **走りの差が合格の基準に届かない可能性がある。** 届かないときは第2段の停止条件に従う。
- 第0段の相関の測定は、走行の作業が入る前の版で、方法にも限界があった。やり直さず、§5 の「1 項目の組を変えた短い場面」で測る。

## 1. 型の値

型の番号は固定: 0 アタッカー、1 鉄壁、2 精密機械、3 タイヤの達人、4 策士、5 荒削り。出発点は下の表（依頼の表から型どうしの差を広げた版、KJ の決定 2026-12-28）。

| 型 | aggression | risk | overtaking | defending | racecraft | consistency | error_rate | tyre | spatial |
|---|---|---|---|---|---|---|---|---|---|
| 0 攻めのアタッカー / Attacker | 0.90 | 0.85 | 0.95 | 0.25 | 0.50 | 0.65 | 0.12 | 0.30 | 人物 |
| 1 鉄壁 / The Wall | 0.35 | 0.35 | 0.30 | 0.95 | 0.80 | 0.82 | 0.06 | 0.55 | 人物 |
| 2 精密機械 / Metronome | 0.25 | 0.20 | 0.50 | 0.55 | 0.60 | 0.98 | 0.01 | 0.60 | 人物 |
| 3 タイヤの達人 / Tyre Whisperer | 0.30 | 0.30 | 0.50 | 0.50 | 0.60 | 0.80 | 0.05 | 0.95 | 人物 |
| 4 策士 / Tactician | 0.55 | 0.50 | 0.80 | 0.70 | 0.95 | 0.80 | 0.05 | 0.60 | 0.90 |
| 5 荒削り / Wildcard | 0.80 | 0.90 | 0.60 | 0.45 | 0.20 | 0.50 | 0.20 | 0.25 | 人物 |

- 型の項目の人物ごとのばらつき: 一様 ±0.05 を足し、次の範囲に切る: aggression・risk 0.1〜0.9、consistency 0.5〜1.0、error 0〜0.2（`seeded_field` の切り方と同じ）、overtaking・defending・racecraft・tyre・spatial 0〜1（`abilities()` の範囲で切ると広げた値が消える）（策士の spatial も同じ）。
- 型で決めない項目（pace、braking、cornering、reaction_time、wet、人物ごとの spatial）: 今の `abilities()` と同じ範囲の一様乱数。
- 乱数: `Rng::from_seed(PERSONA_SEED = 0x5045_5253_4F4E_4131).derive("person")` の 1 本を、pool 0..63 の順に、
  1 人あたり `DriverModel` の宣言順で 14 回引く（型で決まる項目は引いた値を「ばらつき」に使う）。レース・クラス・seed に依らない。
- レースごと: 今の `seeded_field` の揺らぎ（pace ±0.03、aggression・risk ±0.06、consistency ±0.04、error ±0.02）をそのまま掛ける。
  Road の倍率（aggression ×0.80、risk ×0.75、error ×0.30）も個性の値に掛ける。

## 2. 64 人の割り当て

国を `RaceRoster.h` の初出順（JPN, USA, DEU, …, IRL）に n=0..15、国の中の pool 順を r=0..3 として、型 = (4n + r) mod 6。
コードには式でなく下の表を 64 要素の配列として書き、試験で「各型 10〜11 人（11,11,11,11,10,10）」「同じ国の 4 人は全部違う型」「表が Rust と C++ で同じ」を確かめる。
略号: AT=アタッカー、WL=鉄壁、MT=精密機械、TY=タイヤ、TC=策士、WC=荒削り。

| 国 | pool 番号・苗字・型 |||| 
|---|---|---|---|---|
| JPN | 0 Tanaka AT | 1 Suzuki WL | 2 Yamamoto MT | 53 Sato TY |
| USA | 3 Smith TC | 4 Johnson WC | 5 Williams AT | 6 Brown WL |
| DEU | 7 Schneider MT | 8 Fischer TY | 9 Weber TC | 10 Hoffmann WC |
| FRA | 11 Martin AT | 12 Bernard WL | 13 Dubois MT | 14 Moreau TY |
| ITA | 15 Rossi TC | 16 Russo WC | 17 Ferrari AT | 18 Greco WL |
| ESP | 19 Garcia MT | 20 Rodriguez TY | 21 Gonzalez TC | 22 Lopez WC |
| NOR | 23 Hansen AT | 24 Larsen WL | 25 Olsen MT | 54 Johansen TY |
| SWE | 26 Andersson TC | 27 Johansson WC | 28 Karlsson AT | 55 Larsson WL |
| DNK | 29 Nielsen MT | 30 Pedersen TY | 31 Jensen TC | 56 Christensen WC |
| FIN | 32 Korhonen AT | 33 Virtanen WL | 34 Makinen MT | 57 Jarvinen TY |
| NLD | 35 De Jong TC | 36 Bakker WC | 37 Janssen AT | 58 Smit WL |
| POL | 38 Nowak MT | 39 Kowalski TY | 40 Wisniewski TC | 59 Wozniak WC |
| POR | 41 Silva AT | 42 Santos WL | 43 Ferreira MT | 60 Costa TY |
| KOR | 44 Kim TC | 45 Lee WC | 46 Park AT | 61 Choi WL |
| IND | 47 Patel MT | 48 Kumar TY | 49 Singh TC | 62 Sharma WC |
| IRL | 50 Murphy AT | 51 Kelly WL | 52 Byrne MT | 63 Sullivan TY |

### 2.1 後から型を足せるようにする（KJ の指示 2026-12-28）

- 型は `personas.rs` の 1 つの表（値と試験用の名前）に持つ。型の数は表の長さから取り、コードに 6 と書かない。
- 型の番号は末尾に足すだけで、並べ替えと削除はしない（保存したシリーズ、ログ、音声が番号で指す）。
- 人物の乱数は型に依らないので、型を足しても人物の pace などは変わらない。
- 型を足すと、上の割り当て表で何人かを新しい型に書き換える（手で選ぶ。書き換えた人物だけ型が変わる）。
  試験は「型ごとの人数の差は 1 以内」「同じ国の 4 人は全部違う型」にする。上の 11,11,11,11,10,10 は 6 型のときの値。
- FFI に `sim_persona_count` を足す（追加のみ）。UE は型の名前の表の長さと照らし、合わなければ知らない番号の型を表示しない。
- 実況の文は型の番号で引く。文や出来事の条件がまだ無い型は、実況では何も言わない。
- 測定の道具は型の表を順に回す。新しい型は、同じ安全と公平の検査を通してから使う。
- 手順: (1) Rust の表に 1 行、(2) 割り当て表の書き換え、(3) UE の名前（英・日・短い名前）、(4) 実況の文と音声、(5) 測定。

## 3. 人物と車を結ぶ仕組み

### 3.1 抽選（Rust、`crates/sim-session/src/personas.rs`）
- `RaceRoster::Build` の写し: SplitMix64（状態の初期値 `roster_seed ^ 0x524f535445525f31`）、64 の Fisher-Yates、
  女性の名でない車へ車番順に `Perm[0..19]`、女性の名の車（添字 2, 7, 12, 18, 22）へ `Perm[19..24]`。
- C++ と Rust に同じ試験の値（roster_seed 1、42、1812594824 の PoolOf 24 個）を置く。値は第2段で C++ から出す。

### 3.2 誰がどの車か（個性 on）
1. 走る 24 人 = 抽選の 24 人（並びは「抽選で車 0..23 に付いた順」）。
2. その人物の値（§1）を並べ、今の `seeded_field` と同じ計算（同じ `race.derive("field")` の流れ）で揺らして予選順に並べる。
   Road はさらに今と同じく `road_seats` のくじで入れ替える。**人物の番号を値と一緒に運ぶ。**
   上の `race` は通常のレースのもの。シリーズで座る順と揺らぎの seed を分ける方法は §3.4。
3. 車 i の人物と型を保持する。off の道は 1 文字も変えない（別の関数にする）。
- 車の車種（GT3・Road）、チーム、色、女性の名、無線の声は車に付いたまま。女性の名の車に座った人は女性の名になる（今の抽選と同じ扱い）。
- 台数 n < 24（`race-setup` が入った場合）: 人物の集合は抽選の車 0..n−1、座り方は同じ手順。

### 3.3 FFI（足すだけ。ABI 版 4 → 5）
UE はレースを作る前に名前を引く（`RaceStartup.cpp` の `DrawNames` が `StartWorker` より先）。ハンドルの要らない関数にする。

```c
/* The person and persona of each car for a race, without creating it. */
int32_t sim_persona_lineup(const struct SimRaceSetup *setup, uint64_t roster_seed,
                           int32_t *pool, int32_t *persona, uint32_t cap, uint32_t *written);
/* sim_race_create_with_weather with personas on. */
int32_t sim_race_create_with_personas(const char *track_json, const char *vehicle_spec_json,
    const char *pit_json, const struct SimRaceSetup *setup, uint32_t weather,
    uint64_t roster_seed, struct SimRace **out);
```
- 両方とも同じ Rust の関数 `lineup()` を使う（UE の表示と sim の車が別計算にならない）。
- `SimRaceSetup` ほか今ある形は変えない。`weather` は今の `sim_race_create_with_weather` と同じ値。
- UE は `GetDllExport` で取り、無い DLL（ABI 4）では今の抽選と今の作り方に戻る。

#### 3.3.1 レース構成の作業との調整（2026-12-28、race-setup のセッションから。master に入った時点で実物を確かめる）
- ABI 版は race-setup が 5 を使う。こちらは始める時の master の値 +1。
- race-setup の第3段からメニューのレースは `sim_race_create_from_setup` を通る。個性はその道にも付ける。
  `SimRaceSetupV2` の形は変えず、個性つきの関数を別に足す（今ある構造体を変えない決まり）。
- `Pb2Config::personas` の既定は None（`resolve` の結果がプリセットと等しい試験がある）。
- `Series.setup.json` は知らない鍵を持ち続ける形なので、個性の有無は鍵を 1 つ足す。
- レースの seed から引く流れの名前は `"grid_order"` と `"fuel_plan"` を避ける。台数は 1〜24（24 固定にしない）。

### 3.4 記録・再生・シリーズ
- 人物はレースの間 変わらない。`SimRecording` は変えない。UE は `RaceRoster` に 1 回入れ、seek と再生はそれを読む。
- シリーズ（§11 の 2 で決定）: 第1戦の「人物と車」を 5 戦固定し、調子の揺らぎはレースごとに変える。
  - 座る順（予選順、Road の席）は roster_seed だけで決める。車に渡す値の揺らぎは `setup.seed`（そのレースの seed）で掛ける。
    どちらの流れも抽選順に引くので、通常のレース（roster_seed = setup.seed）では今の `seeded_field` と一致する（試験で固定する）。
  - `Series.txt` は seed と車番しか持たない。`Series.txt` の形は変えず（今の `Decode` は知らない行があると全体を無効にする）、
    横の別ファイルに第1戦の**クラスと個性の有無**を保存する（`race-setup` が先に入れば、その `Series.setup.json` に個性の有無を足す）。
    別ファイルが無い古いシリーズは個性 off とみなす。
  - 新しいシリーズにするのは、**保存した側か今のレースのどちらかが個性 on** で、クラスか個性の有無が違うときだけ。
    off どうしは今のまま（クラスを混ぜても点が続く）。やめる成績ファイルは、今の `.bad` と同じように別名で残す。
- Road は `new_with_config` が設定を `app_road_laps` から作り直すので、`personas` を引き継ぐ 1 行を足す。
  3 クラスで「`lineup()` の人物の値に揺らぎと倍率を掛けたもの = 作ったレースの `driver(id).model()`」を試験する。
- UE: 個性用の 2 関数は `FSimRaceInputs` の別の欄に持つ（雨の関数の欄は「雨か」の判定にも使われている）。
  `roster_seed` は `DrawNames` で決まるので、`StartWorker` の前に `Inputs` へ入れる。**2 関数の両方が取れたときだけ**個性を on にする。
  `sim-ffi` の ABI の試験（`== 4`）とヘッダも直す。

## 4. スイッチ
- `Pb2Config` に `personas: Option<u64>`（`Some(roster_seed)` で on）。`default()` と全製品プリセットは `None`。
- off は今と 1 ビットも違わない。守る試験: ①第2段の最初の commit（コードを変える前）で、製品の `abilities()` と
  `seeded_field`（seed 7 と 1812594824）の SHA-256 を固定する試験を足す（今の `abilities_sha256` は試験フォルダの写しで、比較もしていない）。
  ②`tools/check/digests.json` の製品 7 種。
- UE の起動オプション: `-SimAppPersona`（このレースを個性 on で作る。製品の既定にするのは第5段のあと KJ が言ったときだけ）、
  `-SimAppNoPersona`（画面と実況の個性を出さない。sim は変えない）。`SimAppOptionTable.inl` の行にする。

## 5. 走りに出ているかの測り方と合格の基準

道具は `crates/sim-session/examples/persona_scenes.rs`（残す）。3 クラス固定: Formula `formula_x`、GT3 `gt3_crest`、Road `road_supra`。
**型を分けて見た結果を見てから、基準・場面・seed を変えない。**

### 5.1 場面の組み方（製品と同じ順）
`World::new` → `enable_overtaking_foundation` → 製品のライン（Formula `attach_spectator_formula_line`、
GT3 `attach_spectator_gt3_lines`、Road `attach_road_grid_lines`）→ `Pb2Config::apply_world_settings` →
`set_consumables`（`race_default`、Road は `road_summer`。**車を置く前**）→ 車を置く → 製品がクラスごとに行う準備（`new_with_config` と同じ条件で、
Formula `prepare_formula_grid`・`set_close_runoff_escape`、GT3 `set_green_pass_preparation`・`enable_divider_recovery`・
`enable_runoff_overturn_retirement`、Road `prepare_road_grid`・`prepare_observed_grid_torque`）→
全車に `set_lap_credit(id, 2)`（1 周目の扱いを外す。外さないと `cover()` は常に何もしない）。
Road の場面には Road の倍率を掛ける。人物は 64 人の値（揺らぎなし）。

### 5.2 場面
| 場面 | 中身 | 回数（1 クラス） |
|---|---|---|
| A 攻め | 型の人物が後ろ、前は基準の車 | 64 人 × 開始 8 か所 |
| B 守り | 型の人物が前、後ろは基準の車 | 64 人 × 開始 8 か所 |
| C 単独 | 1 台で 10 周（助走 2 周＋計測 8 周）。**同じ人物で 6 型を全部**走らせる（組の比較）。seed の組は 6 型で同じ。摩耗の時間も記録 | 64 人 × 6 型 × seed 2 以上 |
| E スタート | 24 台、緑から 40 秒。個性 on と off を同じ seed で | seed 24 個 |

- A・B の基準の車: `balanced` の値に、braking・cornering・reaction・spatial は相手の人物のものを写し、error 0・consistency 1.0。
  速さの差は **pace と cornering の両方**を 0.15 ずらして作る（pace だけだとコーナーの余裕に隠れる）。
  A は前の基準車を人物より 0.15 下げ、B は後ろの基準車を人物より 0.15 上げる（1.0 で切る）。型の人物の値は動かさない。
  基準の車に残るミス（error 0 でも確率は 0.6 倍）は回数を記録する。
- **予備（型を伏せる）:** 型の項目を全部 `balanced` にした人物で、開始の車間（A は 1.0 / 0.6 / 0.3 秒、B は 0.6 / 0.3 秒）と長さ（40 / 60 秒）を
  この順に試し、「A の並びかけ率が 20〜80%」「B で守り（`racecraft_counters().chosen[3]`）が 1 回以上選ばれた場面が 20% 以上」を
  最初に満たすものに固定する（A と B は別々に、クラスごとに決める）。どれも満たさなければ止まる。
- 費用: 本走の前に C の 1 本の実時間を測り、場面ごとの見積もりと打ち切り時刻（見積もりの 2 倍）を測定メモに書く。場面は並列に走らせる。

### 5.3 指標と合格の線
偽の比較（2000 回、集計の seed 20261227）: **A・B は型の名札を人物の間で**、**C は同じ人物の中の 6 型の名札を**くじで入れ替える。
「全体」は自分の型を含む全部（A・B は 64 人、C は 6 型の平均）。
「出ている」= 決めた向きで、本物の差 ≥ 偽の比較の |差| の 95% 点の **2 倍**。3 クラスのうち 2 クラス以上で出て、残りが逆向きに出ないこと（§11 の 4）。

| 型 | 指標 | 向き |
|---|---|---|
| アタッカー | A で横に並びに行った場面の割合 | 鉄壁より高い、かつ精密機械より高い |
| 鉄壁 | B で終わりに前にいた割合 | 全体より高い |
| 精密機械 | C の 3〜10 周のラップの標準偏差（走行ごとに直線の傾向を引いて計算し、seed で平均。燃料の減りを除く） | 全体より小さい |
| タイヤの達人 | C の 5〜8 周の摩耗の増え | 全体より少ない |
| 荒削り | C の 3〜10 周の角のミス（`corner_mistakes`）＋スピン | 全体より多い |
| 策士 | A で並びに行った場面のうち抜き切った割合（接触のあった場面は失敗） | 全体より高い |

- タイヤ: C で「適温 +3 ℃ を超えた時間」を記録し、0 なら効かない項目として打ち切り、報告する（`tyre_management` は熱いときだけ働く）。
- 荒削りの回数: 本走の前に 1 周のブレーキ区間の数を数え、型の値から出る期待差が「合格に要る差（偽の比較の 95% 点の 2 倍）」を
  超える見込みが 90% になる周回数をクラスごとに計算し、C の seed の数を決める（下限 2）。費用が見合わないクラス
  （点検の概算では Road が危ない）は、走らせる前に報告する。合格の線は変えない。
- 速さの公平（基準 4）: C の組の比較で、各型の 3〜10 周の平均ラップが 6 型の平均から ±0.2% 以内（§11 の 3）。
- 安全（基準 5）: 段末の一括（第2段 1 回）で、個性 on と off を同じ seed で比べる（走行のスイッチは両方入、`drive_review` と同じ数え方）。
  走行の作業の線のまま: 接触の score ≤ off の 1.2 倍、100 kN 超・スピン・リタイア・**コース外の時間**・違法なピット（`bad`）・
  止まった車の連鎖（`stuck`）≤ off。スタート 15 秒・40 秒に接触のあったレース数 ≤ off（場面 E）。
  一括の大きさ: F・G・R の 5 周 × 8 seed と、3 クラスとも雨 2 seed を、on と off の両方。
- 型の値の直しは 2 回まで（範囲の中）。届かない、ある項目を変えても差が出ない、の場合は止まって報告する。`sim-driver` は直さない。
- 順番: 予備 → C（外れたら打ち切り）→ A・B → E → 一括。

## 6. 画面

言葉は字幕の設定に合わせる: 日本語字幕が入なら日本語、それ以外は英語。型ごとの色は使わない（24 台の車の色と紛れるため）。文字は今の欄の色。

| 場所 | 形 | 上限 |
|---|---|---|
| グリッドの紹介（`RaceRoster::Introduce`） | `#1   H. TAKAHASHI   JPN   /   Azure Kite Racing   /   攻めのアタッカー` | 型の名前 英 14 字・日 8 字 |
| バトルの小窓（`RaceBattlePip::Label`） | 2 行目に短い名前: Attacker / The Wall / Metronome / Tyres / Tactician / Wildcard、アタッカー / 鉄壁 / 精密機械 / タイヤ職人 / 策士 / 荒削り | 1 行 |
| 見ている車のパネル（`RaceCarPanel` / `RaceHudCarPanel`） | ドライバーの欄の近くに 1 行 | 欄の幅に収まること |

順位表には出さない。名前を出さない設定（`-SimAppNoRoster`）や個性 off では何も出さない。
長い苗字＋長いチーム名＋型の名前で紹介の行が切れないかを、最長の組（Christensen / Crimson Ledger Motorsport）で撮って確かめる。

## 7. 実況（第4段）

- 直す場所は分割後の `RaceAudioSpeech*.cpp`。紹介と出来事は `DispatchScored` の候補として足す。
- **紹介の文**: 型ごとに英語 3 通り以上＋日本語字幕。苗字の部品（pool 番号の音声）につなぐ。映っている車について、1 人 1 回、1 レース 4 回まで。
- **出来事の文**: 型ごとに英語 2 通り以上。記録にその出来事があるときだけ、1 人 1 回、1 レース 4 回まで。

| 型 | 話してよい条件（すべて記録のフレームと `sim_race_passes` から） |
|---|---|
| アタッカー | 直前 10 秒以内にその車が抜いた記録 |
| 鉄壁 | 後ろの車が車間 1.0 秒以内に合計 15 秒以上いて、順位が変わらないまま 2.0 秒以上離れた（直前 10 秒以内） |
| 精密機械 | 直近 3 周（1 周目とピットの周を除く）のラップの標準偏差が、走っている車の中で最小（5 周目以降） |
| タイヤの達人 | 直近 2 周の平均が走っている車の中央値より 0.5% 以上速く、タイヤの残り（`TyreRemainPct`）も中央値以上（レースの後半） |
| 策士 | 1.5 秒以内に 15 秒以上付いたあと抜いた記録（直前 10 秒以内） |
| 荒削り | その車のスピン・接触・コースオフの記録（直前 15 秒以内、走り続けている） |

- 車間は線を越えたときの `interval_s` でなく、フレームの位置の差と速さから出す。
- 抜きの記録はスタート 60 秒より後だけ（`pass_watch.rs`）。それより前の抜きには話さない。
- 経歴との関係: 同じ人について、経歴・背景・個性の文は 120 秒以内に続けない（`WhoSaidAt` を共有）。経歴の上限とは別に数える。
  `docs/driver-backstories.md` 0 節の「走りの特徴を語らない」は、個性 on のときは型の呼び名と記録のある出来事に限って置き換える。
  経歴の文そのものは変えない。7 節 Q1 はこの作業が引き受ける。
- screen-match の決まり（要る車が 0.4 秒映ってから、話している間は外さない）に従う。
- `check_voice_semantics.py` に足す検査: 出来事の文の前にその記録がある、上限、同じ人の間隔、映っている車。合格と不合格の例を自己試験に入れる。
- 断定は型の呼び名まで。能力の順位、今日の調子、結果の予想は言わない。
- 日本語の声は作らない（実況の作業で決まっていないため）。

## 8. 変えないもの
`crates/sim-driver/**`、`crates/sim-vehicle/**`、`crates/sim-core/src/world.rs`、車の諸元、コース、走行ライン、
`RaceRoster.h` の 64 人・チーム・色の表、経歴の文、FFI の今ある関数と構造体、スイッチ off のダイジェスト、`sim-wasm`。

## 9. ほかの作業との順番

| 作業 | 状態 | 扱い |
|---|---|---|
| 走行の刷新 | master に統合済み | 前提にする |
| `race-setup` | 第2段以降が未統合（台数 1〜24、顔ぶれ、UE の構成、FFI の追加） | `sim-session`・`sim-ffi`・`RaceRoster`・シリーズで重なる。**第2段を始める前にもう一度調べ、先に master へ入っていれば取り込んでから始める。** 両方が未統合で同じファイルを変えていれば、止まって順番を聞く |
| `RaceAudio` の分割 | 統合済み | 分割後のファイルを直す |
| 車の音・パネル・軽量化 | 統合済み | 第3・4段の停止条件は今は当たらない。各段の前に調べ直す |

## 10. 段ごとの確認
- 第2段: 試験（表、抽選の一致、off の固定、on の決定性、FFI、3 クラスの値の一致、シリーズの seed の分離）、§5 の場面、段末に `cargo test --release`・clippy・fmt・製品 7 種（off）・WASM とネイティブ、独立点検。
- 第3段: UE のビルド、`py -I tools/check_ue_structure.py`、3 か所の画像（英・日）、名前と型が sim と一致（記録から）、`run_checks.py --level merge`。
- 第4・5段: 依頼のとおり。

## 11. KJ の決定（2026-12-28）
1. 第2段は、レース構成の作業（`race-setup-20261227`）が master に入ってから始める。
2. シリーズ: 第1戦の人物と車の組を 5 戦固定（§3.4）。
3. 速さの公平: 同じ人物で型だけを替えた組の比較（§5）。
4. 型の違いは「3 クラスのうち 2 クラス以上で出て、逆の結果が無い」で合格。
5. 型は後から足せるようにする（§2.1）。
6. 型どうしの差は広げる（§1 の表）。`abilities()` の範囲の外の値（0.95 など）は未測定なので、第2段の安全と公平の検査で確かめる。

## 12. 依頼の文と違う測り方（指摘がなければこのまま）
- 単独の場面（C）の偽の比較は、人物の間でなく同じ人物の中で名札を入れ替える（1 人が全部の型を走るため）。
- タイヤの達人は、依頼の「8 周のレースの後半」でなく 1 台の 5〜8 周で判定する（ピットと混雑が無い）。
  8 周レースの後半の摩耗は、第5段の 8 周のログで確かめて併記する。

## 13. 未決
- 同じ型の中の上手い下手の幅を広げるか（今は `abilities()` と同じ範囲）。
