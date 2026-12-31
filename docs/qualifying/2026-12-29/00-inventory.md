# 予選 第0段: 調査（2026-12-29）

コードは変えていない。行番号は基準 `83d5afa1`（master `ead95abe` + このプロンプトの取り込み）のもの。

## 1. 準備の記録

| 項目 | 値 |
|---|---|
| 作業フォルダ / ブランチ | `C:\AI\App_Dev\Racing\build\wt-qualifying` / `qualifying-20261229`（`new_worktree.ps1`。`.keep-workspaces.json` の印はこの道具が付けた） |
| 本体 | ブランチ master、`git status` は空、master = HEAD = origin/master = `ead95abe`（0 / 0） |
| 配布版 | `dist\RaceSpectator\SOURCE_COMMIT.txt` = `ead95abe` |
| 容量の点検 | `clean_workspaces.py check`: 0 FAIL、1 WARN（片付け待ちの作業ツリー 11） |
| 共有の素材 | `ue\Content` は目録より 51 ファイル多い（`DriverPrototype20261229` など。ドライバーの姿の作業のものと見える）。欠け・違いは 0 |

### ほかの作業（まだ master に入っていないもの）

| 作業 | 状態 | 予選と重なるファイル |
|---|---|---|
| ドライバーの姿 #99 `driver-20261229`（`0f507d82`） | 未反映。作業ツリーに未コミット 4 | `sim-ffi/src/lib.rs`、`sim_ffi.h`、`RaceStartup.cpp`、`SimWorker.cpp/.h`（`sim_race_steering` の追加。ABI の番号は上げていない） |
| コースの地面 #102 `course-ground-20261229` | 未反映。未コミット 17 | 止まる条件のファイルは無し。`SimAppOptionTable.inl` と `docs/simapp-options.md` は行の追加どうし |
| `driver-redesign-20261229` | master と同じ位置。未追跡の道具 1 | 無し |
| `f1-rebuild-20261228` | 1 ファイル | 無し |
| セーフティカー #95、天気と時刻 #97 | ブランチも作業ツリーも無い（`origin/*-prompt-*` だけ） | 無し |

`origin/master` には個性 #93、罰則 #96、作戦 #94（ABI 10）が入っている。12-24 以前の古いブランチ（`audit-section6-pr-20261223` など）は対象外とした。

別のセッション（course-ground）が KJPC で RaceSpectator を撮影に使っている（調査中ずっと断続的に動いていた）。

## 2. 今のグリッドの決め方

| クラス | 車種の並び | ドライバーの並び | 枠の座標 |
|---|---|---|---|
| GT3 | `spectator_gt3_grid_style`、台数指定、並べ替え（`race_setup.rs:526` `grid_of`） | `abilities()` → `seeded_field`（`lib.rs:337`。pace + N(0, 0.06) の順） | 走行線の横、2 列（`lib.rs:1895-1945`） |
| Formula | 全車同じ | 同じ | コースの 2 列（`formula_grid`、`prepare_formula_grid`） |
| Road | `ROAD_GRID`（遅い順、`lib.rs:88`） | `seeded_field` のあと席のくじ `road_seats`（`lib.rs:411`）と `road_manners` | ドライは `road_grid` の走行線と `prepare_road_grid` |
| 混走 | クラスごとに上の通り。速いクラスが `parts[0]`（車 0..a） | `share_drivers`（`mixed.rs:192`）で良い人を分ける | `slot = i + k*2`（`mixed.rs:339`。クラスの間に 1 列） |

- 個性 on は `abilities()`/`seeded_field` の代わりに `personas::seated`（`personas.rs:192`）。
- 車 i の乱数は `driver_rng(VehicleId(i))`（`lib.rs:1959`）。
- ドライバーを決める場所は `race_drivers`（`lib.rs:368`）の 1 つで、`build`・`build_mixed`・`persona_lineup`（`lib.rs:441`）が使う。**予選の順はここに入れれば 3 つがずれない。**

## 3. 混走で遅いクラスを前にする

**車の番号は今のまま（速いクラス 0..a）にして、座標だけ入れ替えられる。** `slot` の式を「遅いクラスの車 i → `i - a`、速いクラスの車 i → `(n - a) + 2 + i`」にする。

番号を動かさないので、次はそのまま: `parts`、`class_positions`、`other_class`、青旗の `pace`（`mixed.rs:418-424`）、ピットの枠（`formula_pair_box` は車の番号）、UE の「車 → クラス」の表。開始の順位は `(laps, s)` から出るので、順位表とグリッドの紹介は座標に従う。

注意すること:
- **1 周目は速いクラスが遅いクラスを「競う相手」として扱う。** クラス違いを競わない扱い（`sort_class_signals`、`mixed.rs:556`）は、速いクラスの車が 2 回目に線を越えてから効く。遅いクラスを前にすると、追いつきはその前に起きる。第1段の接触の数に出る可能性が高い（一番の心配）。
- 「車の番号 1 = ポール」は成り立たなくなる（表示だけ）。
- Formula が後ろ（FormulaGT3 / FormulaRoad）では、直線の 2 列に並ぶ Formula と、走行線の横に並ぶ前の車の位置関係が今と逆になる。数で確かめる。

## 4. 枠に付くもの、人と一緒に動くもの

| もの | 付き先 | 予選で並べ替えると |
|---|---|---|
| 車の番号、チーム、色、ピットの枠、無線の声の男女 | 枠（車の番号） | 枠に残る |
| 車種 | `field[i]` | エントリーと一緒に動く |
| 能力 | `race_drivers` の i 番目 | 一緒に動く |
| 名前（個性 off） | 枠（`RaceRoster::SetSeed`） | 枠に残る |
| 人物と名前（個性 on） | `Seat`（`RaceRoster.h:271`） | 一緒に動く。名（FirstF/FirstM）は移った先の枠の声に合わせて変わりうる |
| 燃料の選び方、スタートのタイヤ | 枠の位置（`race_setup.rs:442`、`team_strategy_v2.rs:82`） | 並べ替えたあとの枠で作り直す |
| **シリーズの点** | **車の番号**（`SeriesStore.h:73`、`Series.txt`） | **下の 5 章。問題がある** |

## 5. 見つかった問題: シリーズ

個性 on のシリーズは「第1戦の人物と車の組を 5 戦固定」で、点は車の番号に付く（個性の契約 3.4）。予選を毎戦すると人物（と、車種が複数なら車種）が車の番号の間を移るので、**点が別の人に足される**。プロンプトの「車の番号は枠に付いたまま」と「シリーズは今のまま」は、両立しない。KJ の判断が要る（Design Contract の未決 1）。

個性 off は、今も名前が車の番号に固定で能力の並びだけがレースごとに変わるので、今より悪くはならない（車種が複数の構成を除く）。

## 6. 1 台のアタック

- **今の入口でできる。** `new_from_resolved` に 1 台の `Resolved` を渡せば、走行線、路面、雨、グリッドの準備が、そのクラスのレースと同じになる。`road_clean_pace.rs` のような素の `World` は、配線が違うので使わない。
- 足りないのは「この 1 台のドライバーはエントリー e」と指定する方法だけ（今は先頭から取る）。`Resolved` に足す。
- 値の分け方: ドライバーの調子はレースの種で決め、走行の乱数はアタック用の種にする。
- 車・燃料・タイヤ・天気: `field`、`start_fuel_kg`、`wear`、`config` で指定できる。
- 計測: `LapTimer`（`lap_timer.rs:163` の `last_lap`）から周と区間の tick が取れる。3 回目の線の通過で出る周が計測の周。S/F は 0 で区間の境は 0.34 / 0.68 なので、区間は割れない。
- タイムなし: リタイア（止まり続けて 7200 tick = 120 秒）か、上限の tick まで 3 回目の通過が無い。
- **アプリのレースは、作成のあとに 2 つ設定を足している**: コースの壁（`sim_race_set_venue`）と接触の被害（`SimWorker.cpp:475-490`）。アタックも同じ 2 つを足さないと「同じ路面」にならない。

### 計算時間（測っていない）

別のセッションが KJPC で描画中だったので、検証の決まり 7 に従って測らなかった。第1段の最初に測る。
記録からの見積もり: 24 台で 1 tick 約 6.3 ms（`docs/driving/baseline.md:160`）→ 1 台あたり約 0.3 ms。GT3 の 2 周は約 1.1 万 tick なので 1 台約 3 秒、24 台を順に計算すると約 70 秒。**並べて計算することが必須**で、並べれば 5〜15 秒の見込み。1 台ぶんのレースを作る時間（全車種の走行線を張る）は分かっていない。

## 7. アプリの流れ

```
メニュー / 構成の画面 → 紹介の表（RaceMenuFlow.cpp:428。1 回描いてから）
  → Startup.StartRace（RaceStartup.cpp:244。ゲームのスレッド、途中で止まる）
       FillFromSetup（枠ごとの車種 = sim_race_setup_field、:492）→ PrepareCars（:595）
       → DrawNames（roster_seed と人物の並び、:627）→ StartWorker（:691。レースはワーカーで作る）
       → コースと会場の組み立て（数秒、画面は止まる）
  → TickPreroll（RaceSpectatorGameMode.cpp:236。先読み。GridWasRead で 2.7 秒待つ）
  → BeginPlayback → グリッドの場面 25 秒 → スタート
```

- 車の種類を決めるのは `FillFromSetup` なので、**予選はその前に終わっている必要がある**。紹介の表の段に、裏のスレッドで計算する段を足す。
- `DrawNames` の中の `BeginSeriesRace`（roster_seed を決める）は、予選より前に呼ぶ必要がある（人物の抽選が同じになるように）。
- 結果の表のあいだは、`TickPreroll` で `BeginPlayback` を待たせれば、先読みはワーカーで進む。
- 予選が on になりえない道: コマンドラインだけの直接の起動は `FRaceSetup` を使わない（`sim_race_create_with_setup`）。
- UE の ABI の判定が数字を直接見ている: `RaceStrategyAbi.h:16`（10 以外は不可）、`RacePenaltyAbi.h:22`、`RaceStartup.cpp:633`、`SimWorker.cpp:461,466`。ABI を 11 にするとき全部直す。

## 8. 途中から再開

`Resolved` は保存の中身に入る（`race_setup/checkpoint_schema.rs`、`checkpoint/inputs.rs:7`）。`Resolved` に項目を足せば予選の順も入る。そのかわり、予選 off でも今ある保存ファイルは合わなくなって断られる。

## 9. 結果の表

順位表（`RaceHud`）は `FHudModel` と一体で、24 行 2 列の表としてはそのまま使えない。使えるもの: `RaceText::LapClock`、`RaceRoster` のチームの色（Formula はチーム、ほかは車体の色。`RaceHudDesk.cpp:304` と同じ）、字の形と色。新しいファイル `RaceQualifyingBoard.*` を作り、紹介の表（Z 30）の上に重ねる。

計算のあいだは、車の番号と名前がまだ決まらない（順位が出て初めて枠が決まる）。

## 10. キー

レースの割り当て（`RaceControls.cpp:286-326`）に Enter は無い。Enter を使うのは、ガレージ、メニュー、構成の画面、確認の窓で、どれも予選の段には出ていない。紹介の表の段ではキーの割り当てもまだされていないので、`WasInputKeyJustPressed` で読める。

気を付けること: 構成の画面の Start を押した Enter を、そのまま「飛ばす」と読まない。Alt+Enter（全画面の切り替え）は除く。結果の表を閉じた Enter が、同じフレームでグリッドの場面の「どのキーでも始まる」（`RaceGridShow.cpp:174-184`）に届かないようにする。End と Backspace はレース中は使っていない。

## 11. 実況

出来事を足すことはできる（`ECall` の番号と `render_race_speech.py` の行）。名前は今の名前・番号の差し込みが使える。声は今ある手順（Kokoro → Chatterbox → 仕上げ、差分だけの追加）。4 種類 × 3 通り × 話者 2 なら 30 本前後で、数分の見込み（未確認）。
心配: 今の音声の配り方はレースの記録のフレームに沿っている。先読みの段（再生の前）で鳴らすには別の道が要る。4 行は 10 秒に入りきらないかもしれない。
