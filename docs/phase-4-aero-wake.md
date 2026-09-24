# Phase 4 — 空力ウェイク設計：スリップストリーム / ダーティエア（TASK-4-3）

> **本文書はコードを 1 行も含まない。設計のみ。** `crates/**/src/**` は無変更。
> TASK-4-6 の実装契約はこの文書が Opus ゲートを通過した後に Architect が
> 別途起票する。Phase 4 のスコープ裁定（`TODO.md`「Phase 4 のスコープ裁定」
> 裁定 8）に基づくスタブ契約（`TODO.md`「## TASK-4-3」）の詳細設計であり、
> TASK-4-2（`docs/phase-4-lateral-authority.md`）と独立（技術的依存はない）。

## 0. 設計方針の要旨

車車間接触（`docs/phase-3-contact.md`）と同じ分離規律に従う: **`sim-vehicle`
は他車を知らない。全車を見渡せるのは `sim-core` だけ**（原則 4・8）。
`sim-core` が他車との相対位置からウェイク係数を計算し、`ContactWrench`
（外力）ではなく**空力パラメータそのものへの中立値ビット等価な乗数**として
`Vehicle::step` へ渡す（裁定 8。理由は §2 で述べる）。

---

## 1. ウェイク係数モデル（`sim-core`）

### 1.1 幾何入力

車 `j`（フォロワー）に対し、各他車 `i` について:

- `gap_s = track.signed_delta_s(coord_j.s, coord_i.s)`（`i` が `j` の前方に
  いれば正）。
- `gap_t = coord_i.t - coord_j.t`（ウェイク中心線からの `j` の横オフセット）。

`gap_s <= 0`（`i` が前方にいない）の車は候補から除外する。

### 1.2 最も強いウェイク源だけを使う

Phase 4 のスコープでは、`j` に影響する車は**最も近い前方車 1 台のみ**とする
（複数車の重ね合わせはしない——多重ウェイクの物理的な重ね合わせ則は
文献でも定まった形がなく、Phase 4 の目的（S-02: 2 台追走でダーティエアの
存在を示す）に対して過剰設計になる。複数台の重ね合わせが必要になったら
Phase 4R 以降で再検討する）。

候補は「`gap_s` が最小の車」——`contact.rs` の sweep-and-prune が既に
`s` でソートした `order` 配列を構築している（`contact.rs:141-148`）ので、
同じソート順を再利用すれば `j` の直前の車を O(1) で特定できる（§7）。

### 1.3 縦方向の減衰関数

```
h(gap_s) = 1 - smoothstep(WAKE_NEAR_M, WAKE_FAR_M, gap_s)
```

`WAKE_NEAR_M = 5.0`（車間ゼロに近い領域を「ウェイクの芯」として飽和させる
下限。これより近い距離特有の非線形性はモデル化しない）、
`WAKE_FAR_M = 40.0`（GT3 級の car の後流が空力的に意味を持つ距離の初期
見積もり。文献値の目安——ドラフティングの実効距離は車格・コースで
2〜10 車体長程度とされ、`gt_proto_a` の車長 4.72 m の約 8 倍。**この定数は
較正対象**——S-02 の実測を見て Architect が調整してよい唯一の数値パラメータ
（原則 15 の例外として明記する。他のパラメータ・判定式は結果を見て変えない）)。

### 1.4 横方向の減衰関数

ウェイクは下流ほど幅が広がる（乱流プルームの拡散）:

```
sigma_t(gap_s) = WAKE_HALF_WIDTH_M0 + WAKE_SPREAD_RATE * gap_s
g(gap_t, gap_s) = 1 - smoothstep(0.0, sigma_t(gap_s), gap_t.abs())
```

`WAKE_HALF_WIDTH_M0 = 1.2`（車体半幅 1.025 m 相当・ほぼ真後ろのみ）、
`WAKE_SPREAD_RATE = 0.05`（40 m 下流で半幅が `1.2 + 2.0 = 3.2 m` まで
広がる——追い越し中のわずかな横オフセットでもウェイクが完全には切れない
という定性的挙動を作るための緩やかな拡散率。これも較正対象）。

### 1.5 抗力低減（スリップストリーム）とダウンフォース低減（ダーティエア）

```
wake_factor(gap_s, gap_t) = h(gap_s) * g(gap_t, gap_s)   // 0..1

cd_mult        = 1.0 - DRAG_REDUCTION_MAX        * wake_factor(gap_s, gap_t)
cl_front_mult  = 1.0 - DOWNFORCE_LOSS_FRONT_MAX   * wake_factor_dirty(gap_s, gap_t)
cl_rear_mult   = 1.0 - DOWNFORCE_LOSS_REAR_MAX    * wake_factor_dirty(gap_s, gap_t)
```

`DRAG_REDUCTION_MAX = 0.15`（GT3 級の近接走行で観測されるドラフト抗力
低減の目安・15%）。`DOWNFORCE_LOSS_FRONT_MAX = 0.10`・
`DOWNFORCE_LOSS_REAR_MAX = 0.20`（リアウイングは前車の乱流の影響をより
強く受ける——フロントより大きい低減率を割り当てる。非対称性は物理的に
妥当だが数値自体は較正対象）。

`wake_factor_dirty` は `wake_factor` と同じ式形だが、**ダーティエア
（乱流そのもの）はスリップストリームの空力コア（層流に近い低圧域）より
早く拡散する**という定性的事実を反映し、`WAKE_FAR_M` より短い
`WAKE_FAR_DIRTY_M = 25.0` を使う（抗力低減は 40 m まで残るが、ダウンフォース
低減は 25 m で概ね消える）。それ以外の式形（`h`/`g`）は共有する。

**すべての乗数は `[0.4, 1.0]` へクランプする**（`clamp` 済みの安全域。
係数が 0 に近づくと `aero_loads` が既存の不変条件——常に有限・非負の
ダウンフォース——を壊しうるため、下限を設けて構造的に保証する）。

### 1.6 中立値

前方車がいない・候補が `WAKE_FAR_M`/`WAKE_FAR_DIRTY_M` を超える・
`gap_t` がウェイク幅の外——のいずれかなら
`wake_factor = wake_factor_dirty = 0.0` で `cd_mult = cl_front_mult =
cl_rear_mult = 1.0`（`AeroWake::NEUTRAL`）。

---

## 2. `sim-vehicle` への受け渡し（中立値でビット等価な入力の形）

### 2.1 新規型

```rust
// crates/sim-vehicle/src/aero.rs（既存ファイルへ追加）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AeroWake {
    pub cd_mult: f64,
    pub cl_front_mult: f64,
    pub cl_rear_mult: f64,
}

impl AeroWake {
    pub const NEUTRAL: AeroWake = AeroWake { cd_mult: 1.0, cl_front_mult: 1.0, cl_rear_mult: 1.0 };
}
```

### 2.2 `aero_loads` の変更

```rust
pub(crate) fn aero_loads(p: &AeroParams, orientation: Quat, velocity: Vec3, wake: AeroWake) -> AeroLoads {
    ...
    let drag_magnitude = q * p.cd * wake.cd_mult * p.frontal_area;
    ...
    let df_front = q * p.cl_front * wake.cl_front_mult * p.frontal_area;
    let df_rear  = q * p.cl_rear  * wake.cl_rear_mult  * p.frontal_area;
    ...
}
```

`wake == AeroWake::NEUTRAL` のとき `p.cd * 1.0 == p.cd`・`p.cl_front * 1.0 ==
p.cl_front`・`p.cl_rear * 1.0 == p.cl_rear`（IEEE754 の乗算単位元は有限値・
`±0.0`・`±inf` すべてで厳密に恒等——本プロジェクトの値域では常に有限）。
乗算の順序を `q * p.cd * wake.cd_mult`（右結合で `wake.cd_mult` を最後に
掛ける）に固定することで、中立値のときは「既存の 2 項の積」に「`* 1.0`」が
後置されるだけになり、丸め誤差の入り込む余地がない。

### 2.3 `Vehicle::step` の変更

```rust
pub fn step(
    &mut self,
    input: &ControlInput,
    ground: &dyn GroundProbe,
    external: &[ContactWrench],
    wake: AeroWake,       // 新規引数（末尾に追加）
    dt: f64,
) { ... }
```

内部で `aero_loads(&self.params.aero, self.state.orientation,
self.state.velocity, wake)`（`vehicle.rs:480-484`）と呼ぶだけの変更。
`AeroWake` は `Copy` な小さい値型なので `ContactWrench`（スライス）とは
異なり所有権/借用の設計判断は不要——値渡しでよい。

**禁止事項（裁定 8）**: `ContactWrench`（外力）経由でドラフト抗力低減を
注入することは禁止。理由: `ContactWrench` は力とその作用点だけを持ち、
「圧力中心に作用するダウンフォースの低減」という**モーメント成分の変化**
（ピッチへの影響。`aero.rs:41-49` の `arm_front`/`arm_rear` によるトルク）
を表現できない。外力で抗力低減「らしきもの」を作ると、空力効果を接触力に
偽装する設計になり、原則 4（`sim-vehicle` は他車を知らない）の精神——
「他車の存在は明示的な入力チャネルを通してのみ影響する」——にも反する。

### 2.4 呼び出し元の更新（機械的・全箇所列挙）

`Vehicle::step` はシグネチャ変更の影響が `sim-vehicle` 外の複数クレートへ
及ぶ（`grep` で確認済み・2026-09-24 時点）:

- `crates/sim-core/src/world.rs:373`（本番経路。§1 の計算結果を渡す）。
- `crates/sim-vehicle/src/vehicle.rs:720`（クレート内 doctest/inline test）。
- `crates/sim-line/tests/envelope_vs_vehicle.rs`（5 箇所: 208/367/889/993/1067
  行）。**`sim-line` は凍結対象外だが `Vehicle::step` を直接呼んでいる**ため、
  シグネチャ変更に追随する機械的な引数追加が必要（`AeroWake::NEUTRAL` を渡す。
  これらのテストは車単体の物理検証でありウェイクは常に無関係）。
- `crates/sim-core/tests/core.rs` / `world_ai.rs` は `World::step`/
  `World::spawn*` 経由（`Vehicle::step` を直接呼ばない）なので無影響。

**すべての既存呼び出し元は `AeroWake::NEUTRAL` を渡す**（`sim-core/src/
world.rs` だけが §1 の実計算値を渡す）。§2.2 の恒等性より、これらの
呼び出し元の結果はシグネチャ変更の前後でビット不変。

---

## 3. Driver がダーティエアによるグリップ低下を知覚するか

**Phase 4 では知覚させない。** TASK-4-2 の `mu_s` スロット（`docs/
phase-4-lateral-authority.md` §4）は Phase 4 では常に `1.0` を渡す設計であり、
本設計もそれに合わせて `mu_s` を経由した知覚配線は追加しない。

**それでも物理効果は実在する**: ダウンフォース低減は `aero.rs` の
`df_front`/`df_rear` を直接下げ、それが `solve_suspension` の輪荷重
（`wheel.load`）を下げ、タイヤの摩擦円（Pacejka）の実際の上限を下げる。
これは**`Vehicle::step` 内部で創発する実際の物理**であり、
`PerformanceEnvelope`（Driver が計画に使う「見積もり」層・標準ダウンフォース
前提で事前計算）とは独立している。結果: **Driver は「いま自分がダーティ
エアの中にいる」ことを知らないまま、`PerformanceEnvelope` が示す見積もりより
実際には少ないグリップしか使えない状態になりうる。** これは意図した設計
——実車のドライバーも正確にはダーティエアの影響量を知らず、経験的に
車間を大きく取るか、限界の手前で走ることで対処する。TASK-3-8 の
Following 制御則（`desired_gap_m`・`FOLLOW_GAP_GAIN`）は既にこの「安全側の
車間」を作る機構を持っており、**本設計はそれに新しい知覚経路を足さず、
既存の Following 機構が自然に車間を保つことに委ねる**（§5）。

将来 F1（実グリップ配線）を Phase 4R で配線するとき、`mu_s` にダーティエア
由来の実効グリップ低下を含めるかどうかは Phase 4R のスコープ裁定で
Architect が判断する。

---

## 4. S-02 の事前登録述語（反証可能）

**シナリオ**: 2 台（先導車・追走車、同一 `DriverModel`）を同一トラックへ
`clean_reference_driver` 相当のモデルで発進させ、先導車がわずかに先行する
状態から 5 周させる。ウェイク**有効**（§1 の実計算）と**無効**
（`AeroWake::NEUTRAL` を `world.rs` に強制する一時的なテストフラグ、
または比較のため § 1 の呼び出しをコメントアウトした別ビルドではなく、
`World` にテスト専用の「ウェイク無効」コンストラクタ引数を 1 個追加して
比較する——実装詳細は TASK-4-6 が決める）の 2 通りを走らせる。

**事前登録**:

- **(a) 下限が破れない**: ウェイク有効時、`SETTLE_TICKS` 以降の全 tick で
  `gap_s >= FOLLOW_MIN_GAP_M`（6.0 m。既存定数・`planner.rs`）。破れたら
  FAIL（「詰まりきる」＝S-02 が禁じる事象そのもの）。
- **(b) ウェイクが物理的に効いている証拠**: ウェイク有効時の平均 `gap_s`
  （`SETTLE_TICKS` 以降・5 周分）が、無効時の平均 `gap_s` より**小さい**
  （スリップストリームで追走車が縮まりやすくなることの確認。何 % 縮まるかは
  事前登録しない——§1 の較正対象パラメータに依存するため、TASK-4-6 実装時に
  実測してから Architect が「小さすぎず・詰まりすぎない」較正値を確定する。
  この一点だけは原則 15 の例外として、実装後 1 回だけ較正パラメータを
  調整してよい。判定式・(a)/(c) の閾値は変更しない）。
- **(c) 接触ゼロ**: 両ケースとも `t_core_grid_b2` 系と同じ幾何チェックで
  クリーン接触エピソード 0 件（TASK-3-8b Stage 4 裁定の B2-4 と同じ基準）。

---

## 5. Phase 3 Following / T-RACE-10 への影響と再検証計画

**TASK-4-2 のオンライン不活性契約とは性質が異なる**: TASK-4-2 は「`Δt≡0`
のとき」という**常に成立させられる**条件で不活性性を要求したが、ウェイクは
違う——`sim-core::World::step` は本番経路で**常に実計算されたウェイク係数**
を渡す設計（§1）なので、**24 台が互いに近接する既存シナリオ
（T-RACE-10・`t_core_grid_b2_...`）では、TASK-4-6 実装後は非中立なウェイクが
常時作用し、挙動はビット不変ではなくなる**。これは想定内であり、
`AeroWake::NEUTRAL` のビット等価性が保証するのは**「配線そのものが正しい
（中立値を渡せば無害）」ことだけ**——「本番でも常に無害」ではない。

**再検証計画**（TASK-4-6 の受け入れ基準に含める）:

1. `t_core_grid_b2_ten_laps_varied_abilities_zero_contact_and_gap_report`
   を再実行し、B2-4（クリーン接触ゼロ）が維持されることを確認する。
   `gap_time` の分布（p10/median/p90/max）が変化すること自体は許容する
   （ウェイクで車間が詰まりやすくなるのは意図した効果）が、**B2-4（クリーン
   接触 0 件）と B2-4c（グリッド発進窓の貫入閾値 0.20 m）は不変条件のまま**。
2. `t_race_60min_no_nan_bounded_memory`（T-RACE-10 相当）を再実行し NaN・
   発散が無いことを確認する。
3. TASK-3-8 の Following 受け入れ（追突ゼロ）はウェイク込みで再確認する
   （TASK-3-8 完了報告の元データはウェイク無しで取得されているため、
   「今も成立するか」は TASK-4-6 で改めて実測する——過去の実測値を
   ウェイクありに遡及適用しない）。

---

## 6. 性能（24 台のコスト見積もり）

`contact.rs` が既に構築する `s` 順ソート配列（`order`/`pos`、
`contact.rs:141-168`）を再利用すれば、各車の「直前の車」は隣接インデックス
参照で O(1)——ウェイク計算全体は **O(n log n)**（ソートのみがボトルネック。
24 台のソートは無視できるコスト）。`h`/`g`/`smoothstep` の評価は定数個の
四則演算・1 回の `smoothstep` 呼び出し × 2（縦・横）で、`contact.rs` の
候補ペア評価 1 回よりも軽い。TASK-4-1 実測（median 0.89 ms／予算 4.0 ms）
に対し、ウェイク計算の追加は無視できるオーダーと見積もる。TASK-4-6 実装後、
`t_perf_tick_budget_24_cars` を再実行して確認する。

---

## 7. 実装ノート（TASK-4-6 向け・拘束力なし）

`contact.rs::compute_external_forces` と同じ関数シグネチャパターン
（`fn(track: &Track, vehicles: &[VehicleEntry]) -> Vec<AeroWake>`）を
`sim-core/src/wake.rs`（新規・非凍結）に置き、`world.rs::step`
（`contact.rs` 呼び出しのすぐ後）で 1 回だけ計算してから各車の
`Vehicle::step` 呼び出しへ渡す設計を推奨する（`external_forces` と同じ
「tick 先頭でまとめて計算 → 各車へ配る」構成。`contact.rs:360-374` 参照）。

---

## 8. まとめ（Opus ゲート向け）

- 変更方針: `sim-core` が近接車の相対位置からウェイク係数
  （`cd_mult`/`cl_front_mult`/`cl_rear_mult`）を計算し、`sim-vehicle::
  AeroWake`（中立値 `NEUTRAL = {1.0,1.0,1.0}`）として `Vehicle::step` へ
  渡す。`ContactWrench` 経由の注入は禁止（モーメント成分を表現できず
  空力を接触に偽装するため）。
- 中立値のビット等価性: `x * 1.0 == x`（IEEE754 の乗算単位元）に依拠。
  乗算順序を固定して丸め誤差の入り込む余地を無くした。
- 凍結解除範囲: `sim-vehicle/src/aero.rs`（`AeroWake` 型・`aero_loads` 引数
  追加）・`sim-vehicle/src/vehicle.rs`（`Vehicle::step` 引数追加・
  呼び出し 1 箇所）。`sim-core/src/world.rs`（呼び出し配線）・新規
  `sim-core/src/wake.rs`（非凍結）。**`sim-line/tests/
  envelope_vs_vehicle.rs` の 5 箇所は凍結対象外だが機械的な引数追加が
  必要**（§2.4 に全箇所列挙済み）。
- Phase 3 の Following/T-RACE-10 は**ビット不変を要求しない**——TASK-4-2 とは
  異なる性質の契約であることを明記した（§5）。再検証計画を受け入れ基準に
  含める。
- 未解決リスク: (a) §1 の較正パラメータ（`WAKE_FAR_M` 等）は文献ベースの
  初期値であり実測での調整が前提（原則 15 の明示的な例外として §4(b) だけ
  許容）、(b) 複数車の重ね合わせをしない簡略化が S-02 のシナリオ（2 台）を
  超えて 24 台実走でどう振る舞うかは TASK-4-6 実測まで未検証、
  (c) `[0.4, 1.0]` のクランプ下限が保守的すぎる/緩すぎる可能性。

---

## §9 — Architect ゲート正誤（Opus・2026-09-24）

`TODO.md`「## TASK-4-3 Architect ゲート裁定」N1〜N9 の要点（実装は本裁定と
`TODO.md`「## TASK-4-6」契約に従う。本文書と矛盾する箇所は契約が優先）:

- **N1**: 中立値ビット等価性の主張は真だが、根拠の記述（右結合）は誤り
  （Rust の `*` は左結合）。結論は変わらない——実装は `p.cd`/`p.cl_front`/
  `p.cl_rear` の直後に `* wake.<mult>` を字句的に挿入するだけとし、括弧の
  追加・事前計算・`mul_add` を禁止する。
- **N2（最重要）**: `Vehicle::step` の直接呼び出しは 6 箇所ではなく 33 箇所
  （凍結クレート内テスト 24 箇所を含む）。**確定する修正**: `step` のシグネチャは
  変えず、新規 `step_with_wake` へ本体を移し `step` は 1 行委譲にする。
- **N3**: `ContactWrench` 注入禁止は維持するが、理由（モーメント表現不可）は
  誤り——正しい理由は物理モデルの複製・tick 内スナップショットのずれ・
  テレメトリチャネルの汚染。
- **N4/N5**: 前方車の選び方は「`gap_s` 最小」ではなく「候補全車で `wake_factor`
  を独立に最大値」。相対速度比 `r_v` を両係数に掛ける。
- **N6**: 較正例外を撤回。§1 の 8 定数・クランプは TASK-4-6 で固定し、
  Sonnet は 1 つも変更しない。S-02(b) は非空虚性の hard gate + on/off 比較は
  報告のみへ組み替える。
- **N7**: 再検証計画は「再実行して報告」ではなく、B2-4/B2-4c/T-RACE-10/
  Following/性能を **hard gate** とする。
- **N8**: 「最も近い 1 台のみ」の簡略化は Phase 4 では許容（N4 の最大値選択で
  横の車が真後ろの発生源を隠す欠陥は解消済み）。
- **N9**: 凍結解除範囲は `TODO.md`「## TASK-4-6」契約の列挙で置き換え。
  ウェイク計算は tick 先頭のスナップショットから一括（車ループ内で逐次更新しない）。

## §10 — TASK-4-6 実装結果・G3 不成立（Sonnet・2026-09-24）

**実装**: `TODO.md`「## TASK-4-6」契約の凍結解除範囲 1〜6 を実装した。
`AeroWake` 型・`aero_loads` への字句的乗数挿入・`step_with_wake`（`step` は
1 行委譲）・`sim-core/src/wake.rs`（新規・`compute_aero_wakes`）・
`World::step` の配線・`set_aero_wake_enabled`/`aero_wake` アクセサ。
`crates/sim-vehicle/tests/**`・`crates/sim-line/**`・`crates/sim-driver/**`
の diff はゼロ。

**U1・U2・W（i〜viii）**: 全 PASS（`crates/sim-vehicle/src/aero.rs`・
`crates/sim-core/src/wake.rs`・`crates/sim-core/tests/
task4_6_aero_wake_s02.rs` の単体テスト）。

**G3（B2-4/B2-4c 24 台ロングラン）— 不成立**:
`t_core_grid_b2_ten_laps_varied_abilities_zero_contact_and_gap_report` が
B2-1（600 tick 以上の恒久停止ガード）で FAIL（車 6 が恒久停止）。詳細・
再現手順・推定メカニズムは `TODO.md`「TASK-4-6 G3 不成立の報告」参照。

**commit していない**: `crates/sim-vehicle/**`・`crates/sim-core/src/
wake.rs`・`crates/sim-core/src/world.rs`・新規テスト 2 本は working tree に
残したまま——G3 が通るまで TASK-4-6 は完了扱いにしない（契約の失敗時規律
どおり）。

**次**: Opus の bounded review・裁定を待つ。

### §10.1 — G3 切り分け確証・推定メカニズムの再検討（Sonnet・2026-09-24）

`crates/sim-core/tests/task4_6_g3_causation_check.rs`（新規・診断専用）で
B2 と同一構成をウェイク無効のみで再実行し、**ウェイクが車 6 の恒久停止の
原因であることを確証した**（ウェイク無効: 24 台全車完走・`stalled_ids=[]`・
車 6 の `max_stall_ticks=83`）。`crates/**/src/**`・§1 の定数は無変更。

当初の推定メカニズム（低速域でのダウンフォース低減→実グリップ低下）には
見落としがあった: `q=0.5·ρ·v²` はフォロワー自身の速度で決まるため、
`v≈0` 付近ではダウンフォースが既にほぼ 0 であり、そこを更に 20% 下げても
効果は無視できる——**発進固定点そのもの（`v≈0`）が直接原因ではありえない**。
真因は恐らく低速だが非ゼロの速度域（渋滞中の再加速等・ダウンフォースが
既に無視できない大きさになっている帯）での後輪グリップ低下と
`traction_throttle_cap`（ウェイクを知らない見積もり）の不整合と推測するが
**未確証**（詳細は `TODO.md`「TASK-4-6 G3 不成立の報告」追記）。

**次**: Opus の bounded review を待つ（前回は使用量上限で中断・未着手）。

### §10.2 — G3 Architect 第 2 回裁定: 機構の 2 層同定・B2-1 スコープ是正・既定無効化（Opus・2026-09-24）

**(1) 車 6 の停止はウェイクの機構ではない。** 車 6 はウェイクの有無にかかわらずグリッド
発進直後（tick 1,200）にコースアウトし、約 6 万 tick 砂利／芝を這った末、`s=2442, t=+26.6`
（limit の 18 m 外・外挿された捩れ地面・対角荷重）で止まる。停止直前 1500 tick を通じて
車 6 のウェイクは厳密に NEUTRAL。`q∝v²` のため `v≈0` でウェイクが停止に効く経路は無い。
別シードの停止（車 22）も「リミット外で、止まった車の後ろに Following `v_tgt=0`」。
ただしウェイクは事故・コースアウトを増やし（seed 7: コースアウト 12→20 台）、既存トラップに
落ちる確率を上げる（600 tick 停止: 無効 0/3 シード・有効 2/2）。
→ B2-1 を B2-2/3/4 と同じく `within_limits` の間の停止だけを数えるよう是正（テストのみ）。

**(2) ウェイク固有の残存問題は B2-4。** B2 seed 7 でクリーン接触がウェイク無効 0 件
（TASK-4-1 正典と完全一致）→ 有効 5 件。強いダーティエア下の事象は制動区間に集中し、
典型は「最大ウェイク（`cd 0.85`・`cl_rear 0.80`）で接近 → 48.6 m/s から制動 → スピン →
閉速度 27 m/s で接触」。機構は §3 で受容したリスクそのもの: Planner はウェイクを知らない
`PerformanceEnvelope` で制動を計画するが、実車は後軸 −9.7%・前軸 −4.7%（60 m/s）の
垂直荷重を失いオーバーステア側に振れる。

**(3) 決定**: §1 の 8 定数・`wake.rs` の物理は変えない（Driver の知覚欠如をウェイク物理の
改変で隠すのは原則 15 違反）。本番既定を `set_aero_wake_enabled(false)` に変更し、
TASK-4-6b（自車の実測ウェイクを制動計画・Following に知覚させる。§3 を**縦方向に限って**
改める設計・Opus ゲート付き。`r_v` の `v≈0` での 0/0 を除く速度下限もここで入れる）で
ウェイク有効の B2（seed 7・8・9）が green になってから既定を戻す。詳細・是正契約は
`TODO.md`「TASK-4-6 G3 Architect 裁定（第2回）」。
