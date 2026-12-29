# 予選 Design Contract

状態: 第0段の案（2026-12-29）。KJ の「進めて」のあとに第1段へ。独立した点検はしていない（第1段のコードと一緒に行う）。前提は `00-inventory.md`。

## 0. KJ の決定

プロンプト（2026-12-28）のとおり。予選はレースと同じシミュレーション、結果の表だけを出す、キーで先へ進める、混走は「予選順」か「遅いクラスが前」を選べる。

## 1. 未決（KJ に聞く）

**未決 1: シリーズの点**（`00-inventory.md` 5 章）
- **案 A（推奨）: 点を「エントリー」の番号に付ける。** エントリー番号は、予選 off のときの車の番号と同じなので、`Series.txt` の形と今のシリーズは変わらない。UE はレースごとの「車 → エントリー」の表を持ち、結果の記録と順位の表で引き直す。人物の名前は人に付いていく。車の番号・色は、そのレースの枠のもの。
- 案 B: シリーズのレースでは、番号・色・名前もエントリーと一緒に動かす。見た目は一番自然だが、「番号と色は枠」の決まりを変え、直す所が多い。
- 案 C: シリーズでは予選をしない。一番小さいが、既定の値 11 と違う。

## 2. 既定の値（プロンプトの 1〜12）のうち、直すもの

| # | 直す内容 | 理由 |
|---|---|---|
| 1 | 「線の約 20 m 手前」ではなく、そのクラスのレースのポールの枠から出る | レースを作る道をそのまま使うため。助走の周は捨てるので、タイムへの影響は小さい |
| 2 | 並べ替えは `resolve_class` の**中**（`plan_tyres_and_fuel` の直前）で行う | 「あとで並べ替えて作り直す」と結果は同じで、コードが少ない。off の道は変わらない |
| 2 | アタックの燃料は、そのクラスの標準の開始の燃料（計画の前の値）、摩耗と燃費の倍率は無し、作戦担当は無し | 全車同じ条件にするため |
| 6 | 混走の表は**グリッドの順**に並べ、クラスの中の順位と、クラスのポールとの差を出す | 「遅いクラスが前」でも表とグリッドが一致する |
| 7 | 計算中の表は、車種（混走はクラス）とタイムだけ。番号と名前は結果の表で出る | 枠が決まるまで番号と名前が無い |
| 9 | 表を出した最初のフレームより後に押された Enter だけを読む。Alt+Enter は除く | 構成の画面の Start の Enter で飛ばないように |
| 10 | 直接の起動（`FRaceSetup` を使わない道）で on を渡したら、起動オプションから `FRaceSetup` を作って構成の道に通す。作れない組（昔の preset・mixed）は、ログに書いて予選をしない | その道にはグリッドの順を渡す先が無い |

ほか（3、4、5、8、11、12）はプロンプトのまま（11 は未決 1 しだい）。

## 3. Rust

### 3.1 足すもの

```
RaceSetup  末尾: qualifying: bool (false), mixed_grid: MixedGrid { Qualifying (既定), SlowFirst }
Resolved   末尾: entry_order: Option<Vec<u32>>        // 枠 i に置くエントリー。None = 今の並び
                 slow_first: bool                     // 混走の座標だけ
                 attack_driver: Option<(usize, DriverModel)>  // アタックの 1 台（doc(hidden)）

resolve(&setup, seed)                      // 今のまま。entry_order = None
resolve_qualified(&setup, seed, &order)    // order を使う。setup.qualifying が false なら resolve と同じ

qualifying.rs
  attack(track, spec, pit, venue, contact_damage, &entries: &Resolved, seed, e) -> Result<Attack, ..>
  run(..)   -> Qualifying { attacks: Vec<Attack>, order: Vec<u32> }   // std::thread::scope で並べる
  order(&entries, &attacks, mixed_grid) -> Vec<u32>                    // 並べる決まりはここだけ
  Attack { entry, lap_ticks: Option<u64>, sector_ticks: [u64; 3], no_time: Option<Retired | TimeOut> }
```

- **並べ替えは 1 か所。** `race_drivers`（`lib.rs:368`）が `entry_order` と `attack_driver` を見る。`build`、`build_mixed`、`persona_lineup` は同じ関数を通る。車種（`field`）は `resolve_class` の中で同じ順に並べる。
- 順: 1 周の tick が少ない順。同じならエントリー番号の小さい順。タイムなしは後ろ（番号の順）。混走はクラスの中だけ。`SlowFirst` は `slow_first = true` にするだけで、車の番号は変えず、`build_mixed` の `slot` を入れ替える。
- `Pb2Config` と今ある入口は変えない。予選 off の道は式も乱数の引き方も変えない。

### 3.2 アタック

- エントリー e の車種（`field[e]`）とドライバー（`race_drivers` の e 番目。調子・個性・Road の席はレースの種）で、1 台の `Resolved` を作る。混走は、そのエントリーのクラスの 1 クラスのレースとして作る。
- 設定はそのクラスのレースの `config` で、`total_laps = 2`、`length_rules = AnyLength`、ピットなし、`strategy_v2 = false`。
- 種: `Rng::from_seed(seed).derive("qualifying")` から、エントリー番号を使って派生する。
- 作成のあと、レースと同じく壁（venue）と接触の被害を設定する。
- 3 回目の線の通過で `last_lap` を読み、そこで打ち切る。上限は 36000 tick（10 分）。

### 3.3 決定性

車ごとに独立した `World` で、乱数は車ごとに派生する。共有する可変の状態は無い。試験で「並べた計算 = 順の計算」「2 回で同じ」を固定する。

## 4. FFI（ABI 11。先にほかが上げていればその次）

足すだけ。進み具合を出せるように、**1 台ずつ呼ぶ形**にする（プロンプトの例の 1 回呼びでは、計算中の表にタイムを入れていけない）。

```
sim_qualifying_attack(track, spec, pit, venue_or_null, const SimRaceSetupV2*, persona, roster_seed,
                      entry, SimQualifyingAttack* out)     // スレッドから同時に呼んでよい
sim_qualifying_order(const SimRaceSetupV2*, const SimQualifyingAttack*, count, uint32_t* order, cap, written)
SimRaceSetupV2 の末尾: qualifying, mixed_grid, order_count, order[24]
```

- `read_setup` は、今の大きさ（予選の項目が無いもの）も受け付けて off と読む。
- 順は `SimRaceSetupV2` に入るので、`sim_race_setup_field`、`sim_persona_lineup_from_setup`、4 つの `sim_race_create_from_setup*` は、同じ読み込みを通って同じ順を使う。
- `qualifying = 1` で順が無い・台数と合わない・同じ番号が 2 回: 引数の誤り。ただし `check` と `facts` は順なしでよい。

## 5. 途中から再開

`entry_order` と `slow_first` は `Resolved` の一部として保存の入力に入る。予選そのもの（タイム）は保存しない。今ある保存ファイルは、項目が増えるので合わなくなり、断られる（今の決まりと同じ）。

## 6. アプリ

```
Start → 紹介の表（今のまま）
      → 予選の計算（裏のスレッド。「QUALIFYING」の表にタイムが入る）   見込み 5〜15 秒（未測定）
      → 順を構成に入れて StartRace（車、名前、ワーカー、会場）          今と同じ
      → 「QUALIFYING RESULT」（先読みは裏で進む）                       10 秒。会場の組み立ての時間も含めて数える
      → グリッドの場面（紹介の行に「Grid set by qualifying」とポール）   25 秒（今のまま）
      → スタート

Enter（計算中）: 計算が終わりしだい、表を出さずにグリッドへ
Enter（結果の表）: すぐグリッドの場面へ
```

- 新しい部品 `RaceQualifying.*`（段の進行と計算のスレッド）と `RaceQualifyingBoard.*`（表）。GameMode には足さない。
- 表を出す条件: 紹介の表が出る起動、または `-SimAppQualifyingBoard=` を渡した起動。それ以外の自動の起動は計算だけする。
- スレッドの数は「論理コア − 2」。画面を閉じるときは終わるのを待つ。
- 構成の画面: RACE に「Qualifying」（`RACE_ROW_TOGGLE`。個性・罰則の `RACE_ROW_FEATURE` は「ファイルに無ければ起動の既定」という意味なので使わない）。CARS に「Mixed grid」（`RACE_ROW_CHOICE`。選べないときは暗くして理由を 1 行）。
- 保存: `"qualifying": false`、`"mixed_grid": "qualifying" | "slow_first"`。無いファイルは左の既定。
- 起動オプション: `-SimAppQualifying=on|off`、`-SimAppQualifyingBoard=0..60`、`-SimAppMixedGrid=qualifying|slow_first`。どれも保存しない。

## 7. 結果の表

1 枚、「QUALIFYING RESULT」。2 列（左 1〜12、右 13〜24）。行: 順位、チームの色の帯、番号、名前、車種（混走はクラス）、タイム（`RaceText::LapClock`）、差（`+0.123`）。タイムなしは「NO TIME」。ポールは「POLE POSITION」として上に大きく 1 行。下に「Enter: continue」。字と色は順位表に合わせ、1920×1080 を基準に縮小して収める。紹介の表の上に重ねる。

## 8. 合格の値

| 記号 | 値 |
|---|---|
| Q1 | off で製品ダイジェスト 7 種と SIMAPP の S1 が同じ |
| Q2 | 同じ種で 2 回、並べた計算と順の計算が、1 tick も違わない |
| Q3 | 24 台の計算が KJPC で 15 秒以内（30 秒を超え、2 回直しても縮まらなければ止まる） |
| Q5 | スタートから 60 秒の接触（1 kN 以上の始まり）と止まった車が、今の並びの 1.5 倍以内（3 つの種、クラスごと） |
| Q6 | Enter を押しても、結果、グリッド、レースの最初の 30 秒が同じ |
| Q7 | Start からグリッドの場面までの延びを、クラスごとに記録する |

混走の「遅いクラスが前」は、第1段で最初の 2 周の数と、構成の契約 11 章の基準を当てる。外れたら止まる。走りの判断（`sim-driver`）は変えない。

## 9. 個性・作戦との分け方、あとで使う所（作らない）

- 個性 on: 誰がどのエントリーかは `personas::seated`、並び順は予選。
- 作戦 on: スタートのタイヤは、並べ替えた枠に対して `select_initial`（`race_setup.rs:622`）が選ぶ。
- 作戦（予選のタイヤ・燃料）: `qualifying::attack` が作る 1 台の `Resolved` の `initial_compounds` と `start_fuel_kg`。
- 罰則（グリッドの降格）: `qualifying::order` の出力を並べ直してから `resolve_qualified` に渡す。
- シリーズ（ポールの点）: `Qualifying.order[0]` を UE のシリーズの記録に渡す。

## 10. ほかの作業との順番

- #99 が `sim-ffi` と `SimWorker` を変えている。**第1段はそのまま進められる。第2段は、#99 のその段が master に入ってから**（または予選を先に入れる。ABI はあとの方が次の番号）。
- #95 と #97 は始まっていない。
- #102 とは起動オプションの表の行の追加だけが重なる。
