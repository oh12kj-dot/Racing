# Phase 4 — 多車 Perception + 衝突回避（TASK-4-7a 設計文書）

> **注記（TASK-4-7b・2026-09-24）**: 本文書は TASK-4-7a Architect ゲート裁定
> （`TODO.md` `## TASK-4-7a Architect ゲート裁定（Opus・2026-09-24）`、APPROVED WITH
> NOTES・拘束的是正 16 件）で承認された。**その裁定と `## TASK-4-7b` 実装契約が、
> 本文書の内容に優先する。** 式・定数・手順で本文書と契約が食い違う場合は契約を取る。
> 本文書は背景の設計根拠（R1〜R9・是正の理由）としてのみ有効。実装結果は
> 本文書末尾の §12「TASK-4-7b 実装結果」に記録する。

**状態**: 設計のみ。`crates/**/src/**` の diff はゼロ（`git diff --stat` で証明）。
**契約**: `TODO.md` `## TASK-4-7 — 多車 Perception + 衝突回避：設計（S-08）`
（Architect 起票 2026-09-24）。本文書は同契約の項目 1〜11 に answer する。
R1〜R9（拘束的裁定）は所与とし、選び直さない。番号はすべて契約側の番号に揃える。

---

## 1. 他車の真値の拡張（`NeighbourTruth`）

**方式**: 既存構造体へフィールドを追加する（並行する新構造体は作らない）。

理由: 構築箇所が `world.rs:474-480` の 1 箇所しかなく（R2 により前走車探索側の
消費コード `perception.rs:186-198` は一字一句不変のまま新フィールドを無視できる）、
並行構造体を作ると `DriverObservation` に 2 本目のスライスを通す配線が増えるだけで
利益がない。`sim-driver/tests/driver.rs` 側のリテラルは機械的な `..Default::default()`
的追加ではなく全フィールド明記なので、新フィールドの追加は下記 8 箇所すべてで
コンパイルエラーとして検出される（漏れが構造的に起きない）。

### 追加するフィールド

```rust
pub struct NeighbourTruth {
    pub s: f64,              // 既存・不変
    pub t: f64,               // 既存・不変
    pub speed: f64,            // 既存・不変（forward_speed。R2 により算出式も不変）
    pub id: u32,               // 新規
    pub s_dot: f64,            // 新規
    pub t_dot: f64,            // 新規
    pub yaw_rel: f64,          // 新規
    pub half_length: f64,      // 新規
    pub half_width: f64,       // 新規
}
```

- **`id`**: `self.vehicles` 内のスロット添字（`u32`）。`sim-core::World` は
  スポーン後に車を除去・並べ替えしない（`vehicles: Vec<VehicleEntry>` は
  push のみで `remove`/`swap_remove` が無いことを確認済み——リタイアは
  `sim-race::RaceClassification` 側のフラグであって `World::vehicles` から
  車を消さない）。したがって添字は車の生涯を通じて安定な識別子として使える。
  `sim-driver` は `VehicleId` 型を知らない（クレート境界）ので `u32` の裸値とする。
- **`s_dot`**: 世界速度をトラック接線へ射影した「トラック沿いの速度」
  （`driver.rs::assemble_truth` の `forward_speed()` とは異なる——スピン中・
  横滑り中は不一致になることが背景節で確認済み）。
- **`t_dot`**: 世界速度をトラック局所横方向（`frame.lateral`）へ射影した値。
  +t が左なので +t_dot は左へ動いている。
- **`yaw_rel`**: 車体ヨーとトラック接線ヨーの差（`wrap_angle` 済み）。
  `driver.rs::assemble_truth` の `heading_error` からトラジェクトリ接線オフセット
  分（`traj_heading`）を除いたもの——他車は「トラジェクトリではなくトラックに
  対して」どれだけ斜めを向いているかだけが重要（トラジェクトリはその車の
  ものではない）。
- **`half_length` / `half_width`**: `VehicleParams::dimensions` の半寸法
  （`contact.rs` が同じ量を使っている・既存の型と単位を流用するだけ）。

### 算出式（`world.rs:474-480` を置き換える。R2: 既存 3 行は変えず追記する）

```rust
for (i, entry) in self.vehicles.iter().enumerate() {
    let s = self.track.wrap_s(entry.coord.s);
    let frame = self.track.frame_at(s);
    let v = entry.vehicle.state().velocity;
    let track_tan_yaw = (-frame.tangent.z).atan2(frame.tangent.x);
    let dims = entry.vehicle.params().dimensions;
    neighbours.push(NeighbourTruth {
        s,
        t: entry.coord.t,
        speed: entry.vehicle.state().forward_speed(),
        id: i as u32,
        s_dot: v.dot(frame.tangent),
        t_dot: v.dot(frame.lateral),
        yaw_rel: wrap_angle(entry.vehicle.state().yaw() - track_tan_yaw),
        half_length: dims.length * 0.5,
        half_width: dims.width * 0.5,
    });
}
```

`frame_at` は既存 `Track` API（`driver.rs::assemble_truth` と同じ式・独立に呼ぶ
だけで新規追加ではない）。`wrap_angle` は `sim_math` から既存 import。

### 全構築箇所（8 箇所・機械的フィールド追加で足りる）

1. `crates/sim-core/src/world.rs:474-480` — 本番の唯一の構築箇所（上記のとおり書き換え）。
2. `crates/sim-driver/tests/driver.rs:601` — `neighbour_lat`
3. `crates/sim-driver/tests/driver.rs:614` — `neighbour_far`
4. `crates/sim-driver/tests/driver.rs:677` — `rearward`
5. `crates/sim-driver/tests/driver.rs:156` — `DriverObservation` リテラル
6. `crates/sim-driver/tests/driver.rs:202` — 同上
7. `crates/sim-driver/tests/driver.rs:287` — 同上
8. `crates/sim-driver/tests/driver.rs:438` / `:454` — 同上（2 箇所）

（`:510` は文字列比較アサーションで構築箇所ではないので数に入れない。）
`NeighbourTruth` の 3 箇所は新フィールドに物理的に妥当な値（`id` はテスト内で
一意な小さい整数、`s_dot`/`speed` は既存の `speed` と同値でよい、`t_dot`/`yaw_rel`
は `0.0`、寸法は `VehicleParams::default()` 相当）を明記する——挙動を変えない
ための機械的作業であり、TASK-4-7b の許可作業表に「リテラルへのフィールド追加」
として明記済み。

---

## 2. 近傍車リスト（`PerceivedTraffic`）の表現と知覚の規律

### 固定容量

```rust
const TRAFFIC_K: usize = 6;
```

根拠: 24 台中、危険な密集（ハザード車 1 台＋その前後左右に避けようとする車）が
同時に 6 台を超えて 1 台の知覚窓に入ることは、TASK-4-4/4-5 のグリッド幅・
車間モデルの密度感（`d_lat = 2.6 m`・目標車間 0.4〜0.9 s）から見て非現実的。
固定配列 `[Option<TrafficSlot>; TRAFFIC_K]` で tick ごとのヒープ確保を避ける。

### 窓

```rust
const R_REAR_M: f64 = 20.0;
const A_HAZ_REF_MPS2: f64 = 4.0;   // 保守的な制動能力の下限見積もり（envelope を使わない）
const HAZ_MARGIN_M: f64 = 20.0;    // LOOKAHEAD_MARGIN_M と同じ量の性格
const H_HAZ_MIN_M: f64 = 50.0;
const H_HAZ_MAX_M: f64 = 300.0;

fn h_haz(v: f64) -> f64 {
    (v * v / (2.0 * A_HAZ_REF_MPS2) + HAZ_MARGIN_M).clamp(H_HAZ_MIN_M, H_HAZ_MAX_M)
}
```

窓は `Δs ∈ [-R_REAR_M, +h_haz(v)]`（`v` は自車の認知速度）。`A_HAZ_REF_MPS2 = 4.0`
は `PerformanceEnvelope` を一切参照しない保守的な定数（実際の `deliverable_brake_decel`
は速度・スキルに応じて 6〜9 m/s² 程度に達するので、これは「本当に使える制動力の
半分以下」という안전側の値——窓を広く保って見落としを避けるためのものであり、
実際の制動力評価は項目 5 で `envelope` を使って正しく行う）。`R_REAR_M = 20 m` は
固定値（後方は自車の閉速度で決まるものではなく、「回避で避けようとしている側が
すでに塞がっていないか」を見るためのものなので、`FOLLOW_MIN_GAP_M` の 3 倍強＝
隣接車が急に幅寄せしてこない限り安全と判断できる距離感で足りる）。

### 選択順とタイブレーク

窓内候補全体（項目 3 の索引が返す粗い候補集合）を `|Δs|` 昇順、同値なら
`id` 昇順でソートし、先頭 `TRAFFIC_K` 件を採用する。決定論的（`f64` 比較に
`partial_cmp`+`unwrap_or(Equal)`、`contact.rs:142` と同じ安定ソートの流儀）。

### 遅延

既存の `Perception::preview_delay`/`buffer` と同じリングバッファ方式を
`PerceivedTraffic` 用に**別途**持つ（`perception.rs:137`・`:210-211` と同じ
段数計算・同じ `capacity`）。1 tick に 1 回、その tick の `TRAFFIC_K` 件の
スロット（`id` 付き）をバッファへ push し、`preview_delay` 段だけ遅れた
スナップショットを認知値として使う。**前走車探索の `gap_buffer` とは独立の
バッファ**（型が違う・R2 により既存バッファへ混ぜない）。

### ノイズ

識別子ごとに低域フィルタ状態を持つ。`TRAFFIC_K` 個のスロット
`(id: u32, noise_s_dot: f64, noise_t_dot: f64, noise_yaw_rel: f64)` を
`Perception` に持たせ、tick ごとに次の手順で更新する。

1. 今 tick 選ばれた `TRAFFIC_K` 件それぞれについて、直前 tick のノイズ状態
   スロットを `id` で線形検索する（`TRAFFIC_K` が小さいので O(K²) で十分）。
2. 見つかればその値を初期値として `approach_exponential` を 1 tick 進める
   （`PERCEPTION_NOISE_TAU` を流用・既存定数の再利用で新しい時定数を作らない）。
3. 見つからなければ（窓に新しく入った車）ノイズ状態を `0.0` から開始する
   （**この tick はまだノイズが乗らない**——`approach_exponential` は 1 tick では
   ほぼ 0 のままなので実害はなく、遷移における特別扱いを増やさない）。
4. 窓から消えた車のスロットは単純に捨てる（次 tick のリストに入らないので
   自然に消える。明示的な「削除」処理は不要）。

新しい σ（sigma）は次のとおり、既存の σ か物理量から導く（S-08 の結果から
逆算しない）。

```rust
const SIGMA_S_DOT_MAX: f64 = SIGMA_V_MAX;         // 1.0 m/s。同じ物理量（速度）の認知誤差なので既存 σ をそのまま転用
const SIGMA_T_DOT_MAX: f64 = 0.2 * SIGMA_V_MAX;   // 0.2 m/s。定常走行の横速度は縦速度よりおよそ 1 桁小さいので、認知誤差もそのスケールで小さいと仮定する
const SIGMA_YAW_REL_MAX: f64 = 0.25 * CLEAN_SIDESLIP_MAX; // 0.05 rad。「クリーンでない」判定閾値(0.20 rad)を SNR>=4 で弁別できる精度を要求する（標準的な検出限界の経験則）
```

`id` と `half_length`/`half_width` にはノイズを乗せない（自車の寸法自体が
モデルに認知誤差を持たない——原則 3 の「乱数は結果でなく原因に作用する」対象は
運動状態であって静的な車体形状ではない、という既存モデルの扱いに揃える）。

### 乱数消費の決定論

`traffic` 系列は `Driver::new` が新たに `derive("traffic")` する（既存 4 系列
`perception`/`decision`/`mistake`/`precision` に 1 本追加。`derive` は親状態を
変えず順序非依存——`sim-math/src/rng.rs:60`——なので既存系列は不変。R2）。
1 tick あたりの消費回数は「今 tick 選ばれた `TRAFFIC_K` 件（`0..=TRAFFIC_K`）
× 3 成分（`s_dot`/`t_dot`/`yaw_rel`）」で、選ばれた件数と選択順序は真値
（`neighbours` 引数と自車の `s`/`v`）だけで決まる純関数なので、同一入力列 →
同一消費列（T-AI-08）。消費順序は選択順（`|Δs|` → `id`）に固定する。

---

## 3. `sim-core` の `s` 順索引（R7）

### タイミングと構築場所

`world.rs:471` 付近、`neighbours` ベクタを組み終えた直後（Driver フェーズの
前・`step_sim_tick_with_overrides` 内・60 Hz 側）に 1 回だけ構築する。
`contact.rs:140-148` の `order` は **240 Hz の物理フェーズ内**で毎物理 tick
作り直される別物（タイミングが違う・流用しない。R7 の指示どおり明記する）。

```rust
let mut order: Vec<usize> = (0..neighbours.len()).collect();
order.sort_by(|&a, &b| neighbours[a].s.partial_cmp(&neighbours[b].s).unwrap_or(Equal));
```

### 各 Driver の窓検索（O(log n + k)）

1. 自車の `order` 内での位置を二分探索で求める（`order` は `s` でソート済み
   なので `partial_point`/手書き二分探索。周回トラックなので `s` は
   `[0, length)` に `wrap_s` 済みの値——探索対象自体はソート済み平坦配列
   として扱えるので二分探索は通常どおり成立する）。
2. その位置から**両方向**へ、`order` を循環インデックス（`(idx + n) % n`）で
   歩きながら `track.signed_delta_s(self_s, candidate_s)` を評価し、
   `[-CORE_TRAFFIC_WINDOW_M, +CORE_TRAFFIC_WINDOW_M]`
   （`CORE_TRAFFIC_WINDOW_M = 300.0`・項目 2 の `H_HAZ_MAX_M` と同じ値＝
   sim-core 側は車種依存の精密な制動距離計算をしない「粗い」候補集合を返す
   だけでよい——精密な `h_haz(v)`/`R_REAR_M` によるトリムは sim-driver 側
   （項目 2）が行う）を出るか、`CORE_TRAFFIC_SCAN_CAP = 16` 件に達したら打ち切る。
3. 得られた粗い候補スライス（自車を除く。`signed_delta_s` が自車で `0.0` に
   なるので歩行時に自然にスキップする）を `DriverObservation` の新フィールド
   `traffic_candidates: &'a [NeighbourTruth]` として各 Driver に渡す。

この手順のコストは 1 台あたり O(log n)（二分探索）+ O(k)（k は
`CORE_TRAFFIC_SCAN_CAP` で頭打ち＝定数）。全 24 台で見ても
`order.sort_by` の O(n log n) が支配的で、n=24 では無視できる。

### 既存 `neighbours` フィールドとの関係（R2）

`DriverObservation::neighbours`（既存フィールド・前走車探索が使う全車配列）は
**一切変更しない**。`traffic_candidates` は完全に新しい別フィールドであり、
`perception.rs:186-244` の前走車探索コードはこれまでどおり `neighbours` の
全走査を続ける（ビット不変・R2）。`sim-driver::Perception` は
`traffic_candidates`（粗い候補・最大 16 件）を受け取り、項目 2 の
`h_haz(v)`/`R_REAR_M`/`TRAFFIC_K` で最終的な `PerceivedTraffic` へ絞り込む。

---

## 4. ハザード判定（R4）

3 類型はすべて「窓内の 1 候補ごとに独立評価し、いずれか 1 類型でも真であれば
その候補はハザード候補」として扱う。最終的にハザードとして採用するのは
（後述の横方向重なり判定も真である）候補のうち `gap_s`（`signed_delta_s` の
正方向最短距離）最小の 1 台。

### 4-1. 停止／低速異常

```rust
const STOP_RATIO_THRESHOLD: f64 = 0.5;
```

`s_dot_obj < STOP_RATIO_THRESHOLD * speed_profile.v_at(s_obj)` のとき真。
比率ベースなので `v_profile` の大小（直線／ヘアピン）に依らずスケール不変。
`STOP_RATIO_THRESHOLD = 0.5` は Q3 の不変条件（`s_dot >= 0.8 * v_profile` の車は
0 件でなければならない）に対し十分なマージン（0.5 < 0.8）を取った——0.8 と
0.5 の間（0.5〜0.8 倍で巡航している車）はどちらの述語にも触れない「対象外」
領域であり、Following（既存の前走車追従）がそのまま扱う。

### 4-2. スピン

```rust
const YAW_SPIN_THRESHOLD_RAD: f64 = 0.5;
const T_DOT_SPIN_THRESHOLD_MPS: f64 = 5.0;
```

`|yaw_rel_obj| > YAW_SPIN_THRESHOLD_RAD || |t_dot_obj| > T_DOT_SPIN_THRESHOLD_MPS`
のとき真。`YAW_SPIN_THRESHOLD_RAD = 0.5` は TASK-4-5 の「スピン」定義
（`|β| > 0.5`）と同じ数値を流用する（`β`＝車体スリップ角ではなく `yaw_rel`＝
トラック接線に対するヨーだが、どちらも「車が意図した向きから大きく外れて
いる」ことの尺度として同じ閾値を採用する——測定量が違うので物理的な等価性は
主張しない。単に前例と同じオーダーの「明らかに異常」の線を引く）。
`T_DOT_SPIN_THRESHOLD_MPS = 5.0` は「そのまま進むと 1 秒で 5 m 横に動く」
横速度——通常のコーナリングで生じる `t_dot`（オフセット遷移中でも
`|Δt'|` は数 m/s のオーダー）より明確に大きい値。

### 4-3. Following の制動では間に合わない接近

```rust
const CLOSING_SAFETY_FACTOR: f64 = 0.9;
```

自車から候補への `gap_s = track.signed_delta_s(self_s, obj_s)` と相対速度
`Δv = speed_self - s_dot_obj` から、Following が同じ物理で止まりきるために
必要な減速度 `a_needed = max(Δv, 0)^2 / (2 * max(gap_s, ε))` を求め、
`a_needed > CLOSING_SAFETY_FACTOR * deliverable_brake_decel(envelope, speed_self, 0.0, model.braking_skill, 1.0)`
のとき真。この式は項目 5 の `v_haz` と同じ物理（`deliverable_brake_decel` を
共有）を使うが、ここでは「起動するかどうか」の判定にのみ使い、実際の速度
指令は項目 5 が別途計算する（判定と応答を分ける R6 の層規律に沿う）。

### 横方向の重なり判定（3 類型に共通の追加条件）

候補が上記 3 類型のいずれかで「ハザード候補」になっても、**自車の走行予定
経路と横方向に重ならなければハザードとして採用しない**（停止していても
隣の白線区画にいる車は回避不要）。

- 自車の走行予定横位置: `t_plan(s_obj) = t_ref(s_obj) + (オフセット経路が有効ならその `dt(s_obj)`、無効なら 0)`。
- 候補の予測横位置: `t_pred(s_obj) = clamp(obj.t + obj.t_dot * dt_arrival, limit_bounds(s_obj))`
  （`dt_arrival = gap_s / max(speed_self, 1.0)`——到達までの概算時間。
  `limit_bounds` でクランプするのは、外挿がコース外へ発散しないようにするため）。
- 重なり条件: `|t_plan(s_obj) - t_pred(s_obj)| < half_width_self + obj.half_width + OVERLAP_MARGIN_M`
  （`OVERLAP_MARGIN_M = 0.3`——`E_CAPTURE_MIN_M` などと同じ性格の小さな安全マージン）。

### 非空虚性の数値例（B2 の正常な隊列で判定が立たないこと）

B2（`varied_models(0xB2,24)`・balanced 系ドライバー多数）の定常追走では、
先行車の `s_dot` はほぼ `v_profile` 相当（比率 0.95 超）で 4-1 に触れず、
`yaw_rel`/`t_dot` は直線・通常コーナーで小さく（TASK-4-5 実測 `worst |β|=0.23`
から類推し `yaw_rel` も同オーダー未満）4-2 に触れず、目標車間
（0.4〜0.9 s・`MIN_GAP_M=6 m` 床）で `a_needed` は `deliverable_brake_decel`
の数分の一に収まるため 4-3 にも触れない。**この主張は今のところ TASK-4-5 の
関連実測値からの類推であり、B2 走行から `s_dot`/`yaw_rel`/`t_dot` を直接
再集計した実測ではない**。TASK-4-7b 実装フェーズの Q3 準備段階で、契約が
許可する純加算の診断テスト（既存 B2 走行から近傍車の真値相当量を再集計する
もの）を先に走らせ、この非空虚性の前提を数値で確認してから Q3 本体の実装に
進む（Opus ゲートはこの類推ベースの主張のまま判定を受ける——実測との乖離が
出た場合は項目 4 のしきい値を数値的に補正する余地を残す）。

---

## 5. 縦方向の応答（ハザード速度上限）

```rust
let d_delay = /* 知覚遅延中の走行距離 */ speed_self * (preview_delay_ticks as f64 * SIM_DT)
    + /* ペダル立ち上がり距離 */ 0.5 * speed_self * (1.0 / PEDAL_RATE_MIN_PER_S);
let a_plan = (deliverable_brake_decel(envelope, speed_self, 0.0, model.braking_skill, 1.0)
    * BRAKE_PLAN_SAFETY) .max(A_BRAKE_FLOOR);
let v_haz = (obj.s_dot.max(0.0).powi(2)
    + 2.0 * a_plan * (gap_s - margin - d_delay).max(0.0)).sqrt();
```

- `a_plan` は `controller.rs::deliverable_brake_decel` をそのまま呼ぶ（Planner
  は既にこの関数を import 済み・`planner.rs:12`）。追加の安全係数
  `BRAKE_PLAN_SAFETY = 0.9` を掛けて、実際に出せる量よりさらに少し保守的に
  計画する（TASK-2-32 の教訓——計画と実行の自己整合性は「実行可能量ちょうど」
  ではなく「実行可能量の内側」を狙うことで保たれる。`A_BRAKE_UTIL=0.95` の
  上にさらに 0.9 を掛けるのは二重に見えるが、`A_BRAKE_UTIL` は
  Controller が「ペダル指令→実減速度」で失う分、`BRAKE_PLAN_SAFETY` は
  Planner が「計画→ペダル指令」で使う見積もり自体の不確実性に対するもので、
  性格が異なるマージンなので二重計上ではない）。
- `d_delay` の 2 項:
  - 知覚遅延（`preview_delay_ticks * SIM_DT`、既定ドライバーで 0.25 s）中は
    現在速度のまま進むと仮定した走行距離。
  - ペダルのレート制限（`controller.rs:432-434` の `lerp(3,8,precision)` /s。
    最も遅い `PEDAL_RATE_MIN_PER_S = 3.0` /s を保守側に採用）でブレーキが
    0→1 まで立ち上がる時間 `1/3 s` の**半分**（線形立ち上がりの平均效力点）
    を掛けた距離。
- **適用位置**: `planner.rs:499`（Following ブロックの `}` の直後）と `:501`
  の最終 `clamp` の間に次の 1 行を挿入する。

  ```rust
  if let Some(req) = avoidance_request {
      v_target = v_target.min(req.v_cap);
  }
  v_target = clamp(v_target, 0.0, v_cap); // 既存 :501（不変）
  ```

  `avoidance_request` が `None`（ハザードなし）のときはこの分岐に入らず、
  既存コードがビット不変で動く（R3）。T-AI-04（`v_target <= v_cap` は既存の
  最終 `clamp` が担保する）は構造上変わらない——`v_haz` がどれだけ大きくても
  `.min(req.v_cap)` の後に必ず `v_cap` で再クランプされる。

### 自己整合性の数値例

既定ドライバー（`reaction_time=0.25`・`v=50 m/s`・`braking_skill=0.5`）で
`preview_delay_ticks ≈ 15`（0.25 s）、知覚遅延距離 `≈ 12.5 m`。ペダル立ち上がり
距離 `≈ 50 * (1/3) * 0.5 ≈ 8.3 m`。`d_delay ≈ 20.8 m`。`deliverable_brake_decel`
は同条件で概算 6〜7 m/s²（`controller.rs:591` の式に `A_BRAKE_UTIL=0.95` ×
`trail_brake_factor`(直線なら ≈1.0)を適用）なので `a_plan ≈ 5.4〜6.3 m/s²`。
停止車（`s_dot_obj=0`）に対し `gap_s=100 m` なら
`v_haz ≈ sqrt(2*5.4*(100-1-20.8)) ≈ sqrt(850) ≈ 29.2 m/s`——50 m/s から
100 m 手前でこの速度まで落とす指令になり、実際の制動能力の枠内に収まる
（設計上「間に合う」ことを示す最小限の具体例。正確な検証は Q4/Q2 の実測で行う）。

---

## 6. 横方向の応答（オフセット）

### (a) 成立判定

```rust
let candidate = start_offset_path(s, current_offset, target_amplitude, speed_self, model.reaction_time, envelope);
let clears = track.signed_delta_s(s, s_obj) >= candidate.l_trans;
```

`target_amplitude` は (b) で決めた避ける側・振幅。`clears` が真のときだけ
横回避を選ぶ（R5: 遷移がハザードに到達する前に完了する場合に限る）。
偽なら横回避を行わず、減速のみで対処する（項目 5 がそのまま効く）。

### (b) 避ける側の選択

```rust
const W_CLEAR_MARGIN_M: f64 = 1.0;
```

1. `s_obj` における自車半幅・候補半幅から必要振幅を決める:
   `w_clear = half_width_self + obj.half_width + W_CLEAR_MARGIN_M`。
2. `limit_bounds(s_obj) = (t_right, t_left)` から、左右それぞれの余地
   `room_left = t_left - obj.t`、`room_right = obj.t - t_right` を求める。
3. 各側の候補振幅 `target_left = min(obj.t + w_clear, t_left - half_width_self)`、
   `target_right = max(obj.t - w_clear, t_right + half_width_self)`。
   どちらかの側で `|target_x - obj.t| < w_clear`（room 不足で必要振幅を
   確保できない）ならその側は不成立。
4. 各成立側について、窓内の**他の**候補（ハザード本人以外）がその側の
   走行予定経路と横に重なっていないか（項目 4 の横重なり判定と同じ式を、
   `t_plan` の代わりに候補側の `target_x` で評価）を確認する。重なって
   いればその側は「占有」として不成立。
5. 両側とも成立すれば、`|target_x - current_offset|`（現在オフセットからの
   変化量）が小さい側を選ぶ（遷移が穏やかな側を優先）。同値なら**左**を
   選ぶ（固定タイブレーク・決定論のため）。
6. どちらも不成立なら横回避を行わず、減速のみで対処する。

目標振幅はコリドー内の余地を上限とする（手順 3 が `limit_bounds` で
クランプ済みなので、aim 点クランプ `planner.rs:530-538` に別途頼らない）。

### (c) 保持と解除

候補が自車から見て**後方**（`track.signed_delta_s(s, obj.s) < -REAR_CLEAR_MARGIN_M`、
`REAR_CLEAR_MARGIN_M = 10.0`——`R_REAR_M` の半分。追い越し直後に早すぎる
復帰で幅寄せしないための余裕）へ抜けるまで目標オフセットを保持し、その後
`start_offset_path` で目標 `0.0` へ戻す（既存の A-3 状態機械がそのまま扱う。
`planner.rs:288-345` は不変・R5）。

**空白の定量化**: A-3 は遷移中の再ターゲットを禁止する（`:329-331`）ので、
横回避の遷移が始まってから完了するまで（最悪 `l_trans ≈ 122 m ≈ 2.4 s`・
TASK-4-4 P4 裁定の実測値）に新たなハザードが現れても、横方向では応答できない。
この間も項目 5 の減速チャネルは `avoidance_request.v_cap` を通じて**常に
有効**（横オフセットの状態機械とは独立に毎 tick 再評価される）ので、新しい
ハザードに対しても速度は落ちる。2.4 秒間の速度不足で衝突するかどうかは
Q2（S-08 実測・100 エピソード以上）で検証する。この空白を設計時点で
「理論的にゼロにする」ことは R5 により明示的にスコープ外（短い緊急遷移は
別提案）。

### (d) 調停（R8）

```rust
enum OffsetSource { Scenario, Avoidance /* , BlueFlag（予約・TASK-4-8） */ }
```

優先順位（高いほど勝つ）: **Avoidance > Scenario**。回避が非活性
（`avoidance_request.lateral_target == None`）のときは `obs.target_offset_m`
（Scenario）がそのまま `Planner::update` の `target_offset` 引数に渡る——
これは**現状の配線をそのまま維持する**ことを意味する（`driver.rs:156` は
今のまま）。回避が活性のときだけ、`driver.rs` 内で
`target_offset = avoidance_request.lateral_target.unwrap_or(obs.target_offset_m)`
のように差し替える。TASK-4-4 の P1〜P5 テストはすべて `avoidance_request`
が恒常的に `None`（回避ロジック不在）のシナリオなので、この差し替えが
入ってもビット不変（R3・Q1(a)）。

Blue Flag 用の第三の発生源は、`OffsetSource` に列挙子を**追加できる形**に
しておくだけで、優先順位・意味はここでは決めない（R8・TASK-4-8 の範囲）。

---

## 7. Decision の状態機械（R6）

### 進入条件

項目 4 のハザード判定（3 類型のいずれか）が真、かつ横重なり判定が真の
候補が存在する tick に、`DriverMode::Avoiding` へ**即時**（`MIN_DWELL_TICKS`
を免除して）遷移する。

**免除の安全上の根拠**: `MIN_DWELL_TICKS=30`（0.5 s）は 50 m/s で 25 m 相当の
遅れであり、項目 5 の `d_delay`（知覚遅延・ペダル立ち上がり）に**さらに
上乗せ**される。ハザード判定自体が既に「明確に異常」なしきい値
（4-1: 0.5 倍・4-2: 0.5 rad or 5 m/s・4-3: 安全係数 0.9 込みの物理限界）で
誤検出を抑えているため、モード遷移側の追加ヒステリシスは安全マージンを
遅れに変えるだけで安全マージンを増やさない。**退出**にはヒステリシスと
dwell を残す（下記）。

### 退出条件

候補が横重なり判定で不成立になり（避け終えた・あるいは相手が退いた）、
かつ `ticks_in_mode >= MIN_DWELL_TICKS` を満たした tick に `FreeAir` または
`Following`（`gap` が有効なら）へ戻る。ヒステリシス: 退出判定には項目 4 の
しきい値に `EXIT_MARGIN = 1.2` 倍の余裕を掛ける（`Following` の
`FOLLOW_ENTER_FACTOR`/`FOLLOW_EXIT_FACTOR` と同じ設計）——例えば 4-1 の
退出条件は `s_dot_obj > 1.2 * STOP_RATIO_THRESHOLD * v_profile(s_obj)`。

### 回避要求を運ぶ形

`DriverIntent` に 1 フィールドを追加する。

```rust
pub struct DriverIntent {
    // ...既存フィールド不変...
    pub avoidance: Option<AvoidanceRequest>,
}

pub struct AvoidanceRequest {
    pub v_cap: f64,
    pub lateral_target: Option<f64>,
}
```

（別の戻り値ではなく `DriverIntent` への追加フィールドを選ぶ——`Planner::update`
は既に `&DriverIntent` を受け取っており、新しい引数を増やすより既存の
「Decision が決め Planner が使う」データフローに素直に乗る。）

### Following ゲートの拡張

`planner.rs:486` の `if intent.mode == DriverMode::Following` を
`if matches!(intent.mode, DriverMode::Following | DriverMode::Avoiding)` へ
広げる。`Avoiding` 中に `gap`（既存の前走車認知）が `Some` なら、
Following の車間クランプと項目 5 の `avoidance_request.v_cap` の**両方**が
`v_target` に `.min()` で効く（どちらも下方修正なので合成は安全側）。
`Avoiding` が一度も立たない走行では `intent.mode` が常に `Following` か
`FreeAir` のままなので、この `matches!` 拡張は分岐先を増やさず**ビット不変**
（Q1(a)(b)）。

### 重みの平滑化

`w_reference`/`w_defensive`/`w_overtake` の平滑化（`:172-174`）は変えない。
横回避は重みブレンドではなくオフセット経路（項目 6）で実現するため、
`w_reference` は Phase 4 の他の状態と同じく常に 1.0 へ漸近したままでよい。

---

## 8. 凍結解除範囲の厳密な列挙（TASK-4-7b 用）

Architect が定めた上限（TODO.md「凍結解除の上限」表）を**そのまま**使う。
本設計はその上限を狭める提案を持たない。

| ファイル | 変更する関数・構造体・フィールド |
|---|---|
| `sim-driver/src/perception.rs` | `NeighbourTruth` に 6 フィールド追加（項目 1）。`Perception` に `traffic` 系列・`PerceivedTraffic` リングバッファ・`TRAFFIC_K` 個のノイズスロットを追加。新しい `PerceivedTraffic`/`TrafficSlot` 型と、それを組む関数を追加。`:186-244` は不変。 |
| `sim-driver/src/decision.rs` | `DriverMode::Avoiding` の進入・退出条件、`AvoidanceRequest` 型、`DriverIntent::avoidance` フィールド、`Decision::update` のシグネチャに `traffic: &PerceivedTraffic` 相当の引数を追加。`:125-151`・`:162-174` は不変。 |
| `sim-driver/src/planner.rs` | `v_haz` 挿入（`:499`〜`:501` の間）、`:486` のゲートを `Following | Avoiding` へ拡張、`Planner::update` のシグネチャに `avoidance: Option<AvoidanceRequest>` 相当の引数を追加、`OffsetSource` 調停ロジック（項目 6d）。`:136-236`・`:288-345` は不変。 |
| `sim-driver/src/driver.rs` | `rng.derive("traffic")`、`traffic_candidates` の配線、`OffsetSource` 調停の呼び出し、`gap()` に相当する読み出しアクセサ（回避状態の外部公開）を追加。`update` の層順序（`:123-181`）は不変。 |
| `sim-driver/src/lib.rs` | `pub use` の追加のみ。 |
| `sim-core/src/world.rs` | `NeighbourTruth` 構築式の拡張（項目 1）、`s` 順索引の構築（項目 3）、`DriverObservation::traffic_candidates` フィールドの配線、（Q1(b) 用の）回避無効化スイッチの配線。非凍結。 |
| `sim-core/src/traffic.rs`（新規） | `s` 順索引の構築・窓検索の実装（項目 3 の二分探索＋循環歩行）。非凍結。 |
| `sim-driver/tests/driver.rs` | 8 箇所のリテラルへの機械的フィールド追加（項目 1）。 |

**差分ゼロを要求する範囲**（上限表と同一）: `sim-driver/src/controller.rs`・
`model.rs`、`crates/sim-vehicle/**`・`sim-line/**`・`sim-track`・`sim-math`・
`sim-race`、`sim-core/src/contact.rs`・`wake.rs`・`ground.rs`。

---

## 9. 事前登録の受け入れ述語（数値しきい値の一覧）

Q0〜Q8 の構造は契約側（TODO.md）が確定済み。本設計が追加で宣言する数値は
以下（実装前にこの表を確定値として扱い、実測結果を見て事後に変えない）。

| 定数 | 値 | 用途 |
|---|---|---|
| `TRAFFIC_K` | 6 | 近傍車リスト容量（項目 2） |
| `R_REAR_M` | 20.0 m | 後方窓（項目 2） |
| `A_HAZ_REF_MPS2` | 4.0 m/s² | 粗い窓の保守的制動見積もり（項目 2） |
| `HAZ_MARGIN_M` | 20.0 m | 窓マージン（項目 2） |
| `H_HAZ_MIN_M` / `H_HAZ_MAX_M` | 50.0 / 300.0 m | 窓クランプ（項目 2） |
| `CORE_TRAFFIC_WINDOW_M` | 300.0 m | sim-core 粗索引の窓（項目 3） |
| `CORE_TRAFFIC_SCAN_CAP` | 16 件 | sim-core 粗索引の打ち切り（項目 3） |
| `SIGMA_S_DOT_MAX` | 1.0 m/s（`SIGMA_V_MAX` 転用） | 認知誤差（項目 2） |
| `SIGMA_T_DOT_MAX` | 0.2 m/s | 同上 |
| `SIGMA_YAW_REL_MAX` | 0.05 rad | 同上 |
| `STOP_RATIO_THRESHOLD` | 0.5 | 4-1（項目 4） |
| `YAW_SPIN_THRESHOLD_RAD` | 0.5 rad | 4-2（項目 4） |
| `T_DOT_SPIN_THRESHOLD_MPS` | 5.0 m/s | 4-2（項目 4） |
| `CLOSING_SAFETY_FACTOR` | 0.9 | 4-3（項目 4） |
| `OVERLAP_MARGIN_M` | 0.3 m | 横重なり判定（項目 4） |
| `BRAKE_PLAN_SAFETY` | 0.9 | `a_plan`（項目 5） |
| `PEDAL_RATE_MIN_PER_S` | 3.0 /s（既存 `controller.rs:432-434` の下限を転用） | `d_delay`（項目 5） |
| `W_CLEAR_MARGIN_M` | 1.0 m | 横回避成立判定（項目 6a） |
| `REAR_CLEAR_MARGIN_M` | 10.0 m | 横回避の解除（項目 6c） |
| `EXIT_MARGIN` | 1.2 | Avoiding 退出ヒステリシス（項目 7） |

Q0〜Q8 本体（100 エピソード以上・二次事故率 <10%・非空虚性 ≥50%/≥30%・
B2 seed 7・T-RACE-06 の 100 件以上・4.0 ms 予算 等）は TODO.md の契約本文を
唯一の正とし、ここでは複製しない。

---

## 10. 性能見積もり（24 台あたり・予算 4.0 ms・現状 median 0.89 ms）

| 処理 | 見積もり |
|---|---|
| `s` 順索引の構築（`order.sort_by`、n=24） | O(n log n)、数 μs（`contact.rs` の既存 240 Hz ソートと同オーダーで、こちらは 60 Hz なので実効負荷はさらに小さい） |
| 窓検索（二分探索＋循環歩行、24 台分） | O(n log n + n·k)、k ≤ `CORE_TRAFFIC_SCAN_CAP`=16 頭打ち。数 μs |
| ノイズ更新（`TRAFFIC_K`=6 台分 × 3 成分 × 24 driver） | 432 回の `normal()` + `approach_exponential`。既存 Perception の `t`/`v` ノイズ（2 成分 × 24）と同オーダーの定数倍。1 μs 未満/driver |
| ハザード判定（最大 6 候補 × 3 類型 × 24 driver） | 432 回の比較的単純な算術。1 μs 未満/driver |
| 候補経路評価（`compute_l_trans` は 3 回反復 × `max_lat_accel`。ハザード活性時のみ、最大 2 側） | ハザードが立つ tick のみ発生（通常走行では 0 件）。TASK-4-4 実測（median 0.8933 ms、TASK-4-1 時点から実質変化なし）から `compute_l_trans` 1 回のコストは無視できる量と分かっている |

合計で 24 台・全 driver 分の追加コストは一桁 μs〜十数 μs のオーダーと見積もる
（既存 median 0.89 ms に対し 2% 未満）。予算 4.0 ms に対し十分な余裕がある。
確定値は TASK-4-7b の Q7 実測（before/after 報告）で検証する。

---

## 11. TASK-4-8 / TASK-4-6b との境界

### TASK-4-7 が提供するもの

- **調停の枠**: `OffsetSource`（項目 6d）に列挙子を増やせる構造。
- **ハザード類型の拡張点**: 項目 4 の 3 類型判定関数群に「譲っている車は
  通過してよい」という第 4 の条件（Blue Flag で減速中の車を追い抜くのは
  ハザード回避ではなく通常の追い抜き扱いにする）を足せる場所——
  ハザード判定は自己完結した純関数群として書くので、TASK-4-8 が
  「この候補は Blue Flag 中」という追加フラグを渡せば、4-1〜4-3 のどれにも
  影響を与えずに除外条件を足せる。
- **側方・後方を含む近傍車リスト**: `PerceivedTraffic`（項目 2）自体が
  Blue Flag 判定（周回遅れかどうかは `(laps_completed, s)` から `sim-race` が
  決めるが、「その車が近くにいるかどうか」は本タスクの近傍車リストで
  すでに賄える）。

### 先送りするもの

旗状態の生成（`sim-race`）、譲る区間、周回遅れの判定、被周回車の応答は
一切設計・実装しない（項目 6d のとおり列挙子の予約のみ）。

### TASK-4-6b との重なり

`planner.rs`/`driver.rs` の両方を TASK-4-6b（空力ウェイク・Driver の知覚）も
変更しうる。契約の指示どおり、**後から着地する側が Q0（本タスクなら
`task4_4_inactivity.rs` の 3 シナリオ・T-AI-08）のハッシュ定数を取り直す**。
どちらが先に着地するかは実装順で決まるので、ここでは手順のみ確定し、
順序自体は決めない（TASK-4-6b は既に「既定無効」で TASK-4-6b 待ちの状態
なので、実際の着地順は Architect が実装フェーズの起票時点で判断する）。

---

## 上限超過提案

なし。R1〜R9 の枠内ですべての項目が数値的に成立することを項目 4・5・6 の
数値例で示した。短い緊急遷移（R5 が言及する「別提案」）が必要になるかどうかは
TASK-4-7b の Q2 実測（S-08・二次事故率）を見て判断する——現時点でその必要性を
示す数値的根拠はない。

---

## 12. TASK-4-7b 実装結果

### Q0（実装前ベースライン記録・src に触る前）

`crates/sim-core/tests/task4_4_inactivity.rs` 現行の期待ハッシュ（変更禁止）:

- `EXPECTED_A = 0x2a6c_9f0c_a147_8b00`
- `EXPECTED_B = 0xc0a6_61f8_2589_8c22`
- `EXPECTED_C = 0xf6d4_b6f9_4196_af52`

`crates/sim-core/tests/world_ai.rs::t_core_ai_08_determinism_and_spawn_order_independence`
（T-AI-08）は**ハードコードされた期待ハッシュ定数を持たない相対比較テスト**
（同一 seed の 2 ラン `a`/`b` を bit 比較・`driver_rng` の派生順不変性を
`state_hash()` で比較）。「全車 `ControlInput` ハッシュ」に相当する固定リテラルは
現行実装に存在しないため、本 Q0 では代わりに次を記録する: 本タスク着手前の
`cargo test --release -p sim-core t_core_ai_08_determinism_and_spawn_order_independence`
は green（ローカルで確認済み）。この特性（`a == b` の相対一致・`driver_rng` 不変性）
が実装後も保たれることを Q8 で確認する（絶対値の変化自体は許容——比較対象が
相対なため、回避ロジック追加それ自体は Q8 を壊さない）。

### Q0b（B2 非空虚性の実測）— **停止条件が成立（2026-09-24・Sonnet）**

`crates/sim-core/tests/task4_7_b2_hazard_census.rs`（`#[ignore]`・既存公開 API のみ・
`crates/**/src/**` は無変更）を B2（seed 7・`varied_models(0xB2,24)`・10 周・静止発進含む）
で実行した（release、90 000 tick 上限、実測 192 s）。

**結果**: `|Δs| <= 750 m` の全前方候補ペア・全 tick について、A-3 の**進入**述語
（正常走行ガード・接近ゲート・4-1/4-2/4-3・基準線上の横重なり）を真値で評価したところ、
述語が真だったのに対象車が真値で異常（`|beta| > 0.5` / リミット外 / `s_dot < 0.5·v_profile`
のスタック）でなかった件数が **200 件以上（サンプル上限 200 で打ち切り。実件数はそれ以上）**
見つかった。**契約の停止条件が成立したため、A-2 以降には着手していない。**

- 類型別の真の総件数（進入述語・全 tick 合計）: `type1（停止/低速）=19565`・
  `type2（スピン/横滑り）=15447`・`type3（間に合わない接近）=1084`。
- 周回別内訳は本文書のコミット履歴のテスト出力を参照（lap 0〜10 いずれも type1/type2 が
  数百〜数千件、type3 は概ね 2〜285 件/周）。
- **停止条件を成立させた違反の実体（サンプル精査）**: 大半は `ego=22,obj=21` や
  `ego=18,obj=17` のような**同じペアが連続 tick で繰り返す**パターンで、`s_obj` は
  概ね 3260〜3300 m 付近（コーナー区間と推定）に集中している。これらのサンプルでは
  `yaw_line`（|値| ≲ 0.05、閾値 0.5 の 1/10 以下）・`t_dot_line`（|値| ≲ 1.2、閾値 5.0 を
  大きく下回る）のどちらも 4-2 の閾値に遠く及ばず、`s_dot/v_p` は 0.5〜0.8
  （4-1 のしきい値 `STOP_RATIO_THRESHOLD=0.5` の上、Q3 ガードの `Q3_NORMAL_RATIO=0.8` の下
  という**ガードの空白域**）にある。すなわち対象車は「止まっても異常に遅くもスピンもして
  いない、単にプロファイル速度の 50〜80% で走っている車」であり、4-1・4-2 のどちらの
  条件でも真にならない。にもかかわらず「進入」述語が真になっているのは、**4-3（間に合わない
  接近）がこの空白域で単独に成立している**ため（`a_needed > CLOSING_SAFETY_FACTOR·a_plan` が
  ego 側の実測ブレーキ余力に対して相対的に決まる量であり、対象車の絶対的な「異常性」を
  問わない構造のため）。
- **原因の分析**: 是正 1（Q3_NORMAL_RATIO ガード）は「対象車が `0.8·v_profile` 以上で
  リミット内」を要求するが、`0.5〜0.8·v_profile` の**空白域**（コーナー立ち上がりで
  加速中の車・単に慎重な varied 個体など、実際には正常走行の一部）を捕捉できない。
  4-3 はこの空白域でも、ego 側が「このままでは間に合わない」と判定しうる相対速度・車間の
  組み合わせに達すると真になる——これは「対象車が異常」という前提とは独立した、
  純粋にego側の追突リスク判定である。Q0b の停止条件（「対象車が異常でなかったら止める」）
  はこの構造的な性質と整合しない可能性がある: 4-3 は本来「対象車の異常性」ではなく
  「自車から見て間に合うかどうか」を測る類型として設計されているため、Q0b の非空虚性チェック
  自体が 4-3 に対して過度に厳しい可能性がある。**この判断（4-3 の設計意図と Q0b の検定基準の
  整合性）は Sonnet が自己判断で決めてはならない一点であり、Architect の裁定を仰ぐ。**
- 契約により、しきい値（`Q3_NORMAL_RATIO`・`STOP_RATIO_THRESHOLD`・`CLOSING_SAFETY_FACTOR`
  等）は結果を見て調整していない。A-2 以降の実装・Q1〜Q8 は未着手のまま。
- **Architect 裁定（2026-09-24）**: `TODO.md`「## TASK-4-7b Q0b 裁定」。原因は 4-3 の式が R4 より広かったこと
  （Architect 側の述語の欠陥）で、Q0b の検定が厳しすぎたのではない。4-3 に対象条件 `slow_or_off`
  （リミット外 or `s_dot < 0.5·v_p`・保持は 0.6）を追加した。Q0b の違反定義は、対象車が ±2 s 以内に異常になる
  ヒットを正当とみなす形に改訂した。**Q0b は改訂後の述語で再実行が必須**で、結果はこの下に追記する。

### Q0b 再実行（裁定反映後）— **停止条件が成立（2026-09-24・Sonnet）。上の初回計測を置き換える**

`crates/sim-core/tests/task4_7_b2_hazard_census.rs` を裁定どおりに改訂して再実行した
（B2・seed 7・`varied_models(0xB2,24)`・10 周・静止発進含む、release、90 000 tick 上限、
実測 約 217 s）。4-3 の進入条件に `slow_or_off_in`（リミット外 || `s_dot < STOP_RATIO_THRESHOLD·v_p`）
を追加し、違反判定は「対象車がヒット tick の ±120 tick（±2.0 s）以内に真に異常だったか」に
改訂した。上限は撤廃し、総数・類型別内訳を上限なしで計測した。

**進入述語の真の総件数（改訂後の 4-3・上限なし）**:

| 類型 | 総件数 |
|---|---|
| type1（停止/低速） | 19565 |
| type2（スピン/横滑り） | 15447 |
| type3（間に合わない接近・`slow_or_off_in` 込み） | 682 |

参考: 旧 4-3（対象条件なし・overlap/ゲート等は同一条件）なら 1084 件の組-tick で真になっていた
（うち 682 件が改訂後も残り、402 件が `slow_or_off_in` で落ちた——初回計測の `type3=1084` の
大半がガードの空白域〔`0.5〜0.8·v_profile` で正常走行中の車〕にあったという分析どおり、
対象条件の追加で除去されたことを確認）。

周回別内訳（type1/type2/type3）: lap0 304/71/137、lap1 2771/2649/20、lap2 3935/2557/179、
lap3 173/162/0、lap4 727/616/51、lap5 2361/2284/281、lap6 1694/1375/10、lap7 1331/1137/0、
lap8 1747/990/4、lap9 802/631/0、lap10（周回境界の overflow bucket）3720/2975/0。

**Q0b 違反判定（改訂後の基準・上限なし）**: 進入述語が真だった組-tick 35694 件（全類型合計）を
事後照合したところ、**違反 12 件**（すべて type2〔4-2〕、type1/type3 は 0 件）。

- 全 12 件が同一ペア `ego=18, obj=17` に集中し、2 つのクラスタ（`tick=19763〜19770` の 8 件と
  `tick=43943〜43946` の 4 件）をなす。両クラスタとも `s_obj ≈ 181〜189 m`（S/F ストレート付近、
  コーナーではない）。
- 標本の量: `s_dot/v_p ≈ 0.74`（ガードの 0.8 未満・4-1 の 0.5 以上という空白域の上端寄り）、
  `yaw_line ≈ 0.19〜0.23`（閾値 `YAW_SPIN_THRESHOLD_RAD=0.5` の半分以下・スピンではない）、
  `t_dot_line ≈ 5.0〜5.15`（閾値 `T_DOT_SPIN_THRESHOLD_MPS=5.0` をわずかに上回る——横速度が
  閾値をまたいだだけで、`|β|` は非対象・4-2 は `t_dot_line` のみで真になっている）。
- ±120 tick 以内に対象車 `obj=17` が真に異常（`|β|>0.5`・リミット外・スタック）だった tick は
  無かった。すなわちこれはスピンの前兆でも立ち直り直後でもなく、**通常走行中に横速度成分
  `t_dot_line` だけが閾値を僅かに超えた**ケースである（ライン変更・グリッド隊列内での小さな
  横移動と推定）。
- 契約により、しきい値（`YAW_SPIN_THRESHOLD_RAD`・`T_DOT_SPIN_THRESHOLD_MPS`・
  `Q0B_EPISODE_TICKS` 等）は結果を見て調整していない。A-1 以降の実装・Q1〜Q8 は未着手のまま。

**結論**: 違反 ≥ 1 のため、契約の停止条件により **A-1 以降には着手しない**。この再実行結果
（改訂テスト・違反サンプル 12 件）を Architect へ返す。

- **Architect 裁定 2（2026-09-24）**: `TODO.md`「## TASK-4-7b Q0b 裁定 2」。4-2 は設計した量（速い横滑り）で
  立っており、述語の欠陥ではない。1 組・計 0.2 s の境界ケースとして受理し、**Q0b は合格**とした。
  述語と定数は不変で、再実行はしない。A-1 以降へ進む。Q3 に「4-2 の `t_dot_line` 単独起動」の報告項目を追加した。
