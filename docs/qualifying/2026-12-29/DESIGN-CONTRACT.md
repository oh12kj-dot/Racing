# 予選 Design Contract

状態: 第2版（2026-12-29）。第1版（車の枠を並べ替える形）は、KJ の決定で置き換えた。KJ の「進めて」のあとに第1段へ。独立した点検は第1段のコードと一緒に行う。前提は `00-inventory.md`。

## 0. KJ の決定

- 2026-12-28: 予選はレースと同じシミュレーション、結果の表だけを出す、キーで先へ進める、混走は「予選順」か「遅いクラスが前」を選べる。
- 2026-12-29: 「1番現実に近い方式にしてほしいです。B案でしょうか」「作業時間かなりながいですね。短縮してください」

## 1. 形: 番号はドライバーのもの、予選はスタート位置だけを決める

**車の番号（`VehicleId`）＝エントリー。予選が on でも、番号、チーム、色、名前、車種、能力、無線の声、ピットの枠は変わらない。変わるのはグリッドの座標だけ。** 実際のレースと同じで、ポールが 1 号車とは限らない。

プロンプトの「車の番号とチームと車の色は、レースの枠に付いたまま」は、この決定で置き換える。単発のレースにも同じ決まりを使う（シリーズだけ別にはしない）。

これで次は**何も変えなくてよい**: `race_drivers`、`persona_lineup`、`sim_race_setup_field`、車の用意（`PrepareCars`）、名前の抽選、`RaceRoster`、シリーズの点と記録。第1版の未決 1（シリーズ）は無くなった。

## 2. 既定の値のうち、直すもの

| # | 直す内容 | 理由 |
|---|---|---|
| 1 | アタックは「線の約 20 m 手前」ではなく、そのクラスのポールの枠から出る | レースを作る道をそのまま使う。助走の周は捨てる |
| 2 | アタックの燃料はクラスの標準の開始の燃料、摩耗と燃費の倍率は無し、作戦担当は無し | 全車同じ条件 |
| 5 | 番号は動かない（§1） | KJ 2026-12-29 |
| 6 | 混走の表はグリッドの順。順位とポールとの差はクラスの中のもの | 「遅いクラスが前」でもグリッドと一致する |
| 9 | 表を出した最初のフレームより後に押された Enter だけを読む。Alt+Enter は除く | 構成の画面の Start の Enter で飛ばないように |
| 10 | 直接の起動で on を渡した場合はログに書いて予選をしない（実装で変更。当初は起動オプションから `FRaceSetup` を作る案）。予選ができるのは構成を使う起動（メニュー、`-SimAppRaceSetup=`）だけ | その道には順を渡す先が無い |

ほか（3、4、7、8、11、12）はプロンプトのまま。

## 3. Rust

```
RaceSetup  末尾: qualifying: bool (false), mixed_grid: { Qualifying (既定), SlowFirst }
Resolved   末尾: grid: Option<Vec<u32>>      // grid[車] = グリッドの位置。None = 今の通り（車 i は位置 i）
                 attack_driver: Option<(usize, DriverModel)>   // アタックの 1 台（doc(hidden)）

resolve(&setup, seed)                        // 今のまま
resolve_qualified(&setup, seed, &order)      // order[位置] = 車。qualifying が false なら resolve と同じ

qualifying.rs
  attack(.., venue, contact_damage, &entries, seed, car) -> Attack { lap_ticks, sector_ticks, no_time }
  run(..)                                   // std::thread::scope で並べる
  order(&entries, &attacks, mixed_grid) -> Vec<u32>   // 並べる決まりはここだけ
```

グリッドの位置を読むのは次の 4 か所だけ。
- `build` と `build_mixed` の座標（`coords[grid[i]]`）。
- 燃料の計画の「後ろほど軽い」（`race_setup.rs:442`）。
- 作戦の `preferences` のクラスの中の位置（`team_strategy_v2.rs:82`）。
- 作戦担当のいないときの止まる周の割り振り（`lib.rs:2082`）。

順は 1 周の tick が少ない順。同じなら番号の小さい順。タイムなしは後ろ。混走はクラスの中で並べ、`SlowFirst` は遅いクラスの位置を前にして間を 1 列あける。`Pb2Config` と今の入口は変えない。off の道は式も乱数も変えない。

アタックの条件: 車 `car` の車種と能力（調子・個性・Road の席はレースの種）で、その車のクラスの 1 台のレースを作る。`total_laps = 2`、`length_rules = AnyLength`、ピットなし、作戦なし。種はレースの種の `derive("qualifying")` と車の番号から作る。レースと同じ壁と接触の被害を設定する。3 回目の線の通過で打ち切る。上限は 36000 tick。

## 4. FFI（ABI 11。先にほかが上げていれば次の番号）

```
sim_qualifying_attack(.., const SimRaceSetupV2*, persona, roster_seed, car, out)   // 1 台ずつ。同時に呼んでよい
sim_qualifying_order(const SimRaceSetupV2*, attacks, count, order, cap, written)
SimRaceSetupV2 の末尾: qualifying, mixed_grid, order_count, order[24]
```

`read_setup` は今の大きさも受け付けて off と読む。順を使うのは 4 つの `sim_race_create_from_setup*` だけ。

## 5. 途中から再開

`grid` は `Resolved` の一部として保存の入力に入る。予選のタイムは保存しない。今ある保存ファイルは項目が増えるので断られる。

## 6. アプリ

```
Start → 紹介の表 → 名前を決める（今の DrawNames） → 予選の計算（裏。表に番号・名前・タイムが入る）
      → StartRace（今のまま。順を足すだけ） → 結果の表 10 秒（先読みは裏） → グリッドの場面 → スタート
Enter（計算中）: 表を出さずにグリッドへ。Enter（結果の表）: すぐグリッドへ
```

- 新しい部品は `RaceQualifying.*`（進行と計算）と `RaceQualifyingBoard.*`（表）の 2 組。GameMode には足さない。
- 表は紹介の表が出る起動か、`-SimAppQualifyingBoard=` を渡した起動で出す。
- 構成の画面: RACE に「Qualifying」（`RACE_ROW_TOGGLE`）、CARS に「Mixed grid」（`RACE_ROW_CHOICE`、選べないときは暗くして理由 1 行）。
- 保存と起動オプションはプロンプトの既定のまま。
- UE の ABI の判定（`RaceStrategyAbi.h:16`、`RacePenaltyAbi.h:22`、`RaceStartup.cpp:633`、`SimWorker.cpp:461,466`）を 11 に対応させる。
- 結果の表: 2 列、順位、色の帯、番号、名前、車種（クラス）、タイム、差、タイムなしは「NO TIME」。上にポール、下に「Enter: continue」。

## 7. 合格の値

| 記号 | 値 |
|---|---|
| Q1 | off で製品ダイジェスト 7 種と SIMAPP の S1 が同じ |
| Q2 | 同じ種で 2 回、並べた計算と順の計算が同じ |
| Q3 | 24 台の計算が 15 秒以内（30 秒を超え、2 回直しても縮まらなければ止まる） |
| Q5 | スタートから 60 秒の接触と止まった車が今の並びの 1.5 倍以内（3 つの種、クラスごと） |
| Q6 | Enter を押しても結果、グリッド、最初の 30 秒が同じ |
| Q7 | Start からグリッドの場面までの延びを記録する |

混走の「遅いクラスが前」は最初の 2 周の数と、構成の契約 11 章の基準を当てる。速いクラスは 1 周目のあいだ遅いクラスを競う相手として扱うので、ここが一番の心配。外れたら止まる。`sim-driver` は変えない。

第1段で確かめること: Formula の 2 列の並びとグリッドの走行線が、番号と位置が食い違っても正しく働く。

## 8. あとで使う所（作らない）

- 作戦（予選のタイヤ・燃料）: アタックの `Resolved` の `initial_compounds` と `start_fuel_kg`。
- 罰則（グリッドの降格）: `qualifying::order` の出力を並べ直してから渡す。
- シリーズ（ポールの点）: 順の先頭の車の番号を記録に渡す。点は番号に付くので、そのまま足せる。

## 9. ほかの作業との順番

#99（`driver-20261229`）が `sim-ffi` と `SimWorker` を変えている。第1段は進められる。第2段は #99 が master に入ってから。#95 と #97 は未着手。#102 とは起動オプションの表の行の追加だけが重なる。
