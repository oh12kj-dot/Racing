# Phase 3 — 車車間接触 設計文書（TASK-3-7a）

> **本文書はコードを 1 行も含まない。設計のみ。** `crates/**` は無変更
> （`git diff --stat` は本ファイルのみ）。TASK-3-7b の実装契約はこの文書が
> 承認された後に Architect が別途起票する。

## 0. 背景・制約

- `Vehicle::step(&mut self, input: &ControlInput, ground: &dyn GroundProbe, dt: f64)`
  には外力を渡す口が無い（`crates/sim-vehicle/src/vehicle.rs:183`）。
- `CLAUDE.md` 原則 8「`VehicleState` を `Vehicle::step()` 以外から書き換えない」
  により、**接触後に位置・速度を事後補正する実装は CRITICAL 違反**。
  → 接触力は `Vehicle::step` の**内部**（`integrate_body`）で他の力と同列に
  合算される形でなければならない。原則 1（AI は steering/throttle/brake/gear/
  clutch/drs しか出せない）とは独立の話——接触力は AI 出力ではなく物理入力。
- `sim-vehicle`・`sim-driver` は凍結中。本設計は `sim-vehicle` の
  凍結解除範囲を確定するためのものであり、承認が下りるまで実装しない。

---

## 1. ブロードフェーズの配置根拠

**`sim-core` に置く。** 理由は依存方向から演繹できる:

- `sim-vehicle` は他車の存在を知らない（`Vehicle::step` は自車の
  `ControlInput`/`GroundProbe`/`dt` しか受け取らない。他車を知る手段がない）。
- `sim-race` は `World` を知らない純関数層（`Classification::update` が
  `&[CarSnapshot]` のようなスナップショットしか受け取らないのと同型）。
  接触判定は「今どの車が物理的に重なりうるか」という **`World` の内部状態**
  （全車の `TrackCoord`・`VehicleState`）に対する操作であり、`sim-race` の
  責務（順位・タイミング）ではない。
- `World` は既に全車の `VehicleEntry { vehicle, coord, .. }` を
  `Vec<VehicleEntry>` として一箇所に保持している（`crates/sim-core/src/world.rs`）。
  近傍抽出はこの一箇所からしか効率的に行えない。

**近傍抽出の手順**（`World::step` の物理ループ内、`Vehicle::step` 呼び出しの
**前**に 1 回、当該物理 tick 分をまとめて計算する）:

1. 全車の `TrackCoord { s, t }`（前 tick 終了時点の値）を `VehicleId` 順に
   並べた配列を作る。
2. `s` でソートしたインデックス列を作る（O(n log n)。24 台規模では
   ソートコストは無視できる。将来 n が増えても空間ハッシュへの置き換えは
   本設計を変えずに済む——ブロードフェーズの出力は「候補ペア列」という
   契約だけを守ればよい）。
3. ソート順で隣接する車同士の `s` 差を `track.signed_delta_s(a.s, b.s)` で
   計算する。**`s` の単純な引き算ではなく `signed_delta_s` を使うことで
   S/F 跨ぎ（`s ≈ track_length` の車と `s ≈ 0` の車が隣接する場合）を
   自然に扱う**（`wrap_s` はスカラー正規化用、`signed_delta_s` は 2 点間の
   符号付き最短弧長を返す——`crates/sim-track/src/track.rs:351,357`）。
4. `|signed_delta_s| < broadphase_margin` の隣接ペアを候補とする。
   `broadphase_margin` は両車の `dimensions.length` の最大値 + 想定接触
   半径バッファ（下記 §2）から導出し、定数でハードコードしない。
   末尾から先頭への隣接（周回でつながる 1 ペア）も同じ判定に含める
   （リストが循環している前提でループさせる）。
5. `|t_a - t_b|` が両車の `dimensions.width` の和の半分未満のペアだけを
   残す（`t` は同一トラック上の横方向オフセットで単位が揃っているため、
   ここは単純差でよい——ねじれ座標変換が要らないのが `(s, t)` 空間を
   使う利点）。

この時点で残った候補ペアだけがナローフェーズに渡る。24 台なら最悪でも
候補ペアは一桁〜十数件程度に収まる想定（グリッド発進時が最も密集する
ケースであり、TASK-3-4 の千鳥 2 列配置の実測値から見積もり可能）。

---

## 2. ナローフェーズの形状選定

**OBB（Oriented Bounding Box、2D・水平面上）を採用する。**

- 車体は `dimensions.length × dimensions.width` の矩形に近似する
  （`height` は無視——接触は水平面内の押し出しのみを扱う。ロール/転倒は
  スコープ外）。
- カプセル（線分 + 半径）ではなく OBB を選ぶ理由: レーシングカーの
  接触は主にサイドバイサイド（横並び）とリア/フロントの端部接触であり、
  角のある矩形のほうが「幅いっぱいまで並んでも接触しない」実際の挙動に
  近い。カプセルは角を丸めるため、実車間隔が詰まっている場面
  （TASK-3-4 の `d_lat <= 2.117 m` 制約下）で偽陽性の接触を生みやすい。
- 車体寸法の出どころ: **`VehicleParams.dimensions.length`/`.width`
  （`crates/sim-vehicle/src/params.rs`）を各車から読む。定数でハードコード
  しない**（`CLAUDE.md` 原則 3 の精神——車種ごとに寸法が異なりうる将来を
  阻害しない）。
- OBB の中心・向きは `VehicleState.position`（水平面成分）と
  `VehicleState.orientation` から Yaw 成分だけを取り出して構築する。
- 交差判定は分離軸定理（SAT、2D・軸 2 本 × 2 = 最大 4 軸）で行う。
  貫入深度と法線はこの SAT の最小貫入軸からそのまま得られる
  （追加の幾何ライブラリを要さない・純粋関数として書ける）。

---

## 3. `Vehicle::step` への接触外力の受け渡し（API 形）

### 3.1 シグネチャ

```text
pub fn step(
    &mut self,
    input: &ControlInput,
    ground: &dyn GroundProbe,
    external: &[ContactWrench],   // 追加引数。空スライスなら現行と完全に等価
    dt: f64,
)
```

`integrate_body` の既存引数 `contacts: &[Contact; 4]`（サスペンション接地点。
`Contact` はタイヤごとの接地情報を表す既存の内部型）と名前が衝突するため、
新しい引数・型は `external`/`ContactWrench` のように別名にする
（`integrate_body(&mut self, contacts: &[Contact; 4], external: &[ContactWrench], dt: f64)`
のようにシグネチャへ追加する）。

`ContactWrench` は新設の公開型（`sim-vehicle` に置く。`GroundProbe` と同じ
「入力インターフェース」の位置づけ）:

```text
pub struct ContactWrench {
    pub force: Vec3,   // ワールド系 [N]。水平面成分のみ想定（y=0 を呼び出し側が保証）
    pub point: Vec3,   // 作用点のワールド座標（重心からの相対ではなく絶対位置）
}
```

力＋作用点（force + point）を選び、力＋トルクの直接指定にしない理由:
`integrate_body`（`crates/sim-vehicle/src/vehicle.rs:449`）は既にタイヤ力を
「力 + 接触点」から `torque += (contact.point - position).cross(f)` という
形でトルクに変換しており（同関数 467 行目）、**既存のタイヤ力と全く同じ
経路・同じ演算で合算できる**。力＋トルクの形にすると呼び出し側
（`sim-core`）が慣性テンソルの外で独自にトルクを計算する必要が生まれ、
`sim-vehicle` の内部表現（ワールド系トルクを重心周りに集約する）と二重に
なる。

### 3.2 呼び出し側の互換方針

**既存の `step` を残さず、シグネチャに引数を追加する。** 理由:

- **プロダクションコード上の呼び出し箇所は `crates/sim-core/src/world.rs` の
  `World::step` 1 箇所のみ**（`entry.vehicle.step(&input, &ground, PHYSICS_DT)`）。
  呼び出し側が実質単一なので、別名関数を増やして API を二重化するコストが
  互換性維持の利益を上回らない。
- `external: &[]`（空スライス）を渡す呼び出しは、`integrate_body` 内で
  追加ループが 0 回＝ **`force`/`torque` に何も加算されない**ため、既存の
  単独走行パス（接触が発生しない全テスト）は**ビット単位で不変**になる
  （§7 の「純加算」要件を満たす）。
- `sim-core` 側の変更は 1 箇所（`World::step` 内の呼び出し行に
  `&external_for(i)` を追加）で済む。
- **`crates/sim-vehicle/tests/**`（`vehicle.rs`・`scenarios.rs` 等、計 19 箇所）
  は `Vehicle::step` を直接呼んでおり、シグネチャ変更に伴い機械的な改変
  （`&[]` 引数の追加のみ）が必須。アサーション・期待値は一切変更しない**
  （既存テストの意図は不変・引数追加分だけの機械的差分であることが承認範囲）。

### 3.3 原則 8 を侵さないことの論証

- 原則 8:「`VehicleState` を `Vehicle::step()` 以外から書き換えない」。
  `ContactWrench` は `Vehicle::step` の**引数**であり、`VehicleState` を
  外部から直接書き換えるものではない。`integrate_body` は
  `self.state.velocity += force * (dt / mass)` という**既存の積分式**の
  `force` 項に接触力を足し込むだけであり、位置・速度を事後的に
  上書きする経路を新設しない。
- 原則 1（AI は steering/throttle/brake/gear/clutch/drs しか出せない）は
  **AI ↔ Vehicle 間**の契約であり、`ContactWrench` は
  **World（環境）↔ Vehicle 間**の入力である。`GroundProbe`（路面反力の
  入力）と同じ分類に属し、原則 1 が禁じる「AI がステートを直接操作する」
  経路ではない。
- 原則 3（乱数は結果でなく原因に作用させる）: 接触力の計算は決定論的な
  幾何演算（SAT の貫入深度）のみで乱数を含まない。

---

## 4. 貫通回避（固定タイムステップでの手法選定）

**ペナルティ法（バネ・ダンパによる押し出し力）を採用する。**
逐次インパルス法（Sequential Impulse Solver）は不採用。理由:

- 逐次インパルス法は反復収束が必要で、収束回数が固定でないと決定性が
  崩れやすく（反復打ち切り基準が浮動小数比較に依存しがちなため）、
  「固定タイムステップのみ・グローバル乱数禁止」という原則 5 の精神
  （再現性の絶対性）と相性が悪い。ペナルティ法は 1 tick 内で閉じた
  純関数（貫入深度→力）であり、反復もループカウントの分岐も要らない。
- レーシングカー同士の接触は「めり込んで弾き合う」程度の軽接触が大半で、
  剛体シミュレーションほどの厳密な非貫通保証を要求しない
  （TASK-3-7b の Acceptance は「貫通ゼロ」だが、これは**実用上のめり込み
  上限**の話であり、幾何的に完全な非貫通を数学的に保証する話ではない
  ——下記の定量見積りがその実用上限を担保する）。

### 4.1 力の式

```text
F = k * penetration_depth + c * closing_velocity   （penetration_depth > 0 のときのみ）
```

`k`（バネ定数）・`c`（減衰係数）は `VehicleParams` 由来ではなく接触モデル
固有の定数として `sim-core`（または新設 `sim-race` 純関数、§7 の TASK-3-7b
契約で確定）側に置く。作用点は SAT が返す最小貫入軸上の中点、方向は
分離軸（法線）。反作用は両車に等しく逆向きに適用（作用・反作用）。

### 4.2 240 Hz でのめり込み量の定量見積り

固定パラメータでの見積り（TASK-3-7b で実測により校正することを前提とした
設計時の概算）:

- 想定相対速度: グリッド発進の密集時で最大 `Δv ≈ 5 m/s`
  （TASK-3-4 の千鳥配置・スタート直後の速度分散から。60 分巡航中の
  接触はこれより低速）。
- `dt = 1/240 s`（`PHYSICS_DT`）。1 tick あたりの自由めり込み進行量
  （力が働く前に増える貫入深度の上限）は `Δv * dt ≈ 5 * (1/240) ≈ 0.0208 m`。
- ペナルティ法は「めり込んでから」反発するため、**1 tick 分のめり込みは
  常に発生しうる**。目標は「めり込みが `k` によって同オーダーの tick 数
  （2〜3 tick）で頭打ちになり発散しないこと」。臨界減衰に近い `c` を
  選べば、`k` は `F/depth` が「タイヤの垂直荷重と同オーダー
  （既存の `wheel.load` の桁）」になるよう校正する——これにより既存の
  タイヤ力と接触力が同じ力のスケールで合算され、`integrate_body` の
  加速度が既存の走行時と桁違いにならない（数値安定性の担保）。
- **実測による校正と収束確認は TASK-3-7b の Acceptance
  （T-RACE-06「接触 100 回で NaN ゼロ・貫通ゼロ・吹き飛びゼロ」）で行う。
  本設計文書は k/c の具体値を確定しない**（実装時にしか測れない値の
  先出しは原則 15「Tests verify the solution; they do not replace the
  actual requirements」の精神に反する）。

---

## 5. 決定性の担保

- ブロードフェーズの候補ペア列は `VehicleId` 昇順で確定した配列に対して
  `s` ソートを行うため、同一入力なら同一順序（`sort_by` は安定ソートを使う）。
- ナローフェーズ・力の計算は各ペアについて独立な純関数であり、ペア間の
  評価順は結果に影響しない（力は各車の `force`/`torque` アキュムレータに
  加算するだけで、ペアの処理順に依存する共有可変状態がない）。
  ただし**加算順による浮動小数の丸め誤差の順序依存を避けるため**、
  力の適用（アキュムレータへの `+=`）は必ず `VehicleId` 昇順で走査した
  ペア列に対して行う（TASK-3-7b の契約に明記する）。
- グローバル乱数・時刻依存乱数は導入しない（接触力は幾何とペナルティ法の
  純粋関数）。

---

## 6. `sim-vehicle` 変更範囲の厳密な列挙（承認申請の対象）

| ファイル | 変更内容 |
|---|---|
| `crates/sim-vehicle/src/vehicle.rs` | `pub fn step` のシグネチャに `external: &[ContactWrench]` を追加。`integrate_body` のシグネチャにも同じ引数を追加（既存の `contacts: &[Contact; 4]` とは別名・別型なので衝突しない）。力・トルク集計ループの後（アエロ加算の後）に `for c in external { force += c.force; torque += (c.point - position).cross(c.force); }` を追加。 |
| `crates/sim-vehicle/src/contact.rs`（**新設と確定**。Architect 裁定
  2026-09-22 N1-b——既存の `input.rs`/`state.rs`/`ground.rs` と同じ「1 モジュール
  1 概念」の慣例に従う。`lib.rs` への同居は不可） | `pub struct ContactWrench { pub force: Vec3, pub point: Vec3 }` のみを定義する。 |
| `crates/sim-vehicle/src/lib.rs` | `pub mod contact;` と `pub use contact::ContactWrench;` の 2 行のみ追加。 |
| `crates/sim-vehicle/tests/**`（`vehicle.rs` 17 箇所・`scenarios.rs` 7 箇所、
  `Vehicle::step` を直接呼ぶ**計 24 箇所**。Architect 裁定 N1-a——実測値に訂正。
  承認範囲は件数ではなく述語で定義する: `crates/sim-vehicle/tests/**` 内の
  全 `Vehicle::step` 呼び出しに `&[]` を追加。他の `.step`（プラント等、
  存在する場合）には触れない） | **機械的変更のみ**: 各呼び出しに `&[]`（空スライス）を引数として追加する。アサーション・期待値・テストの意図は一切変更しない——これにより全数ビット一致で緑を維持することが Acceptance。新規テスト（接触が実際に働く経路の検証）は TASK-3-7b で追加する。 |

**変更しない**: `apply_steering`・`solve_suspension`・`solve_wheels`・
タイヤ/駆動系モデル・`VehicleParams`・`GroundProbe` トレイト定義。

**`sim-core` 側の変更**（参考・`sim-vehicle` 凍結解除の範囲外だが呼び出し側
として不可避）: `World::step` 内の 1 行
（`entry.vehicle.step(&input, &ground, PHYSICS_DT)` →
`entry.vehicle.step(&input, &ground, &external_for(i), PHYSICS_DT)`）と、
ブロードフェーズ/ナローフェーズを実装する新規モジュール
（`crates/sim-core/src/contact.rs` 想定）。`sim-core` は凍結対象ではない
（`CLAUDE.md` の凍結クレート一覧は `sim-vehicle`/`sim-driver` のみ）ため
本申請の対象外だが、TASK-3-7b の実装範囲としてここに明記しておく。

---

## 7. 追加要求（Architect）

### (i) 接触が起きない場合のビット一致保証

`external: &[]` を渡す全ての既存呼び出し（現行の全単独走行テスト・
G-1〜G-5 ゲート・耐久テスト）で `integrate_body` のループが 0 回実行 = 
`force`/`torque` への加算が一切発生しない。これは「新しい分岐を追加する」
のではなく「既存の force/torque 計算の**後**に空ループを足す」という
構造で保証する（TASK-3-5 の `step_sim_tick_with` が薄いラッパとして
ビット一致を維持したのと同じパターン）。TASK-3-7b の Acceptance に
「既存の単独走行ゲート G-1〜G-5 が全数不変で緑」を含めることで検証する
（TODO.md の既存契約に既にこの文言がある）。

### (ii) TASK-3-7b で書く受け入れテストの一覧（実装はしない）

- T-RACE-06（既存契約）: 接触 100 回で NaN ゼロ・貫通ゼロ・吹き飛びゼロ。
- T-RACE-08（既存契約）: スタートでの多重衝突から全車が走行再開 or 正常
  リタイア。
- 決定性: 同一 seed → ビット一致。接触ペア走査順が `VehicleId` 昇順固定。
- 既存 G-1〜G-5 が全数不変で緑（§7(i)のビット一致の直接証拠）。
- **本設計文書で新規に特定した追加テスト**:
  - S/F 跨ぎ接触（`s ≈ 0` と `s ≈ track_length` に跨る 2 台）でブロード
    フェーズが候補ペアを見落とさないことを直接検証するテスト
    （`signed_delta_s` の使用が正しいことの直接証拠。TASK-3-6 の B1
    （周回カウンタ食い違い窓での誤判定）と同型の罠なので明示的に潰す）。
  - 作用・反作用の対称性（両車に加わる力の合計がゼロベクトルに近い
    ことを許容誤差内で確認）。
  - 静止した 2 台が横方向にわずかに重なった状態から開始した場合に
    発散しない（初期貫入からの回復）ことを確認する回帰テスト。

### (iii) 接触対象外の扱い

- **リタイア車（`CarInput.retired` / `World` 側のリタイア状態）は接触
  判定の対象から除外する**（ブロードフェーズの候補列に含めない）。
  リタイア車はコース脇に停止する想定であり、走行中の車と物理的に
  接触させる意味がない。TASK-3-6 が Classification の出力からリタイア車を
  除外したのと同じ理由づけ（表示上の除外ではなく、走行中の車との
  相互作用そのものを起こさない）。
- ピット車（Phase 3 時点ではピットレーン機構は未実装）は現時点で
  区別する状態が存在しないため、本設計では扱いを定義しない
  （ピットレーン実装時に本文書を改訂する）。

---

## 8. 凍結解除申請と承認（Opus 5 承認・2026-09-22）

`CLAUDE.md`「## 役割」の 2026-09-22 ルール変更により、凍結クレート
（`crates/sim-vehicle/**`・`crates/sim-driver/**`）の凍結解除は人間承認ではなく
**Opus 5 の承認で足りる**。以下 3 件を Opus 5 が審査し、**全件 APPROVED**
（最終判定 2026-09-22）。

### 8.1 `crates/sim-vehicle` の凍結解除 — APPROVED WITH NOTES → 反映済み

変更範囲は本文書 §6 の表に厳密に限定する（Architect 裁定 N1-a/N1-b を反映
済み: 呼び出し箇所は実測 24 箇所・`ContactWrench` は新設 `contact.rs` に確定）。

### 8.2 `crates/sim-driver` の部分解除 — APPROVED WITH NOTES → 範囲確定

**当初申請の `{perception,decision,planner}.rs` だけでは最小 Following は
実装不能と判明**（`driver.rs` の `DriverObservation`/`Driver::update` 配線が
他車情報の入口を持たないため）。Opus 5 が `driver.rs` の実装を直接確認した
うえで、`driver.rs` を含めて次の範囲で解凍を承認する
（この範囲を超える `crates/sim-driver/**` の変更は Sonnet の判断で行っては
ならず、再度 Opus 承認を要する）:

1. `perception.rs`/`decision.rs`/`planner.rs`: TASK-3-8 契約
   （本 HANDOFF/TODO.md 記載）どおりの変更を許可する。
2. **`driver.rs`（新規に解凍。許可範囲は以下 4 点のみ）**:
   1. `DriverObservation<'a>` に他車情報の読み出し専用フィールドを
      **1 個だけ**追加する（例 `pub neighbours: &'a [<型>]`。型定義は
      `perception.rs` 側に置く）。既存 6 フィールドの型・名前・可変性は
      変更不可。
   2. `Driver::update` 内で `self.perception.update(...)` の**引数に
      上記フィールドを渡す**（`Perception::update` のシグネチャ変更は
      `perception.rs` 側の解除範囲に含まれる）。
   3. `Driver::update` 内で `self.decision.update(...)` および
      `self.planner.update(...)` に渡すのは **`Perception` が返した／
      保持する認知後の他車ビューのみ**とする（`obs` のフィールドを
      decision/planner へ直接渡すことは禁止——生の他車真値が認知の遅延・
      ノイズをバイパスして下流に届くことを防ぐ。原則 4・5 に適合し、
      新規 RNG 消費は既存 `perception` 副系列に限る）。
   4. 必要なら `last_*` と同列の読み出し専用アクセサを 1 個追加してよい
      （`&self` のみ）。
   - **変更不可**: `Driver` の RNG 派生構造（`Driver::new` 内の `derive`
     4 本・`update` 内での新規 `derive` 禁止）、`stab_buffer`/
     `stab_capacity`/安定化経路、`assemble_truth`、`maybe_make_mistake`、
     `clean` 判定、`update` の 4 層呼び出し順序、`update` の戻り値
     `ControlInput`、`&mut self` 公開メソッドを `update` 1 本に限る規律、
     `VehicleState` を `&` でのみ受ける規律。
3. `controller.rs` は凍結継続（変更不可）。Following は既存 `Plan`
   フィールド（`t_target`/`v_target`/`lookahead_m`/`aim_s`）だけで表現する
   ——`v_target` の下方クランプ（`0 <= v_target <= speed_profile.v_at(s)`
   の不変条件を維持したまま前車由来の上限をさらに下げる）と `t_target`
   の調整のみ。`Plan` に新フィールドを追加して `controller.rs` に読ませた
   時点で凍結違反＝ CRITICAL。
4. `Planner::update` は既に 9 引数（`#[allow(clippy::too_many_arguments)]`）。
   他車情報はスカラを増やさず**借用構造体 1 個**で渡すこと。

### 8.3 PLAN.md の整合 — APPROVED WITH NOTES → 反映済み

「Following モード/車間維持」の削除単独は不可（削除するとどのフェーズにも
存在しない Deliverable になる）と Opus 5 が指摘。**同一編集で** Phase 3
Deliverables に「最小 Following（TASK-3-8）」を追加し、Phase 4 Acceptance
の「追突が発生しない」を Phase 3 側へ吸収した上で Phase 4 側は「高密度
トラフィック下でも」に限定——`PLAN.md` に反映済み。

**結論**: 8.1〜8.3 は全件 APPROVED。TASK-3-7b（車車間接触の実装）と
TASK-3-8（最小 Following）へ着手してよい。実装後は本文書 §7(ii) の
テスト一覧・TODO.md の既存契約に基づき Opus 5 が監査する。

## 9. F5 修正（TASK-4-1・2026-09-24）

**背景**: TASK-3-8b Stage 4 裁定 §2 F5。ブロードフェーズの横ゲート
`t_gate = (width_i + width_j) * 0.5 + LATERAL_BUFFER_M` は車体幅だけで
候補を切っていた。大ヨー（スピン中・真横向き）の車は `t` 方向の実半径が
`half_length` 側に達するため、実 OBB が重なっていてもゲートで捨てられ
SAT に到達しないことがあった。Phase 4 の衝突回避（S-08）はスピン車を
日常的に扱うため、Phase 4 の最初に塞いだ（TASK-4-1）。

**修正**: `crates/sim-core/src/contact.rs` の横ゲートを、車体幅ではなく
各車の水平外接円半径 `r = 0.5 * sqrt(length² + width²)` の和 +
`LATERAL_BUFFER_M` へ変更した（`t_gate = r_i + r_j + LATERAL_BUFFER_M`）。
外接円は全ヨー角で実 OBB を内包するため保守的。`s_margin`（縦方向ゲート）・
`sat_overlap`・ペナルティ法（`k`・減衰）・力の適用・候補のソート/dedup は
一切変更していない。

**不活性性**: ゲートを保守化する変更は候補ペアを**増やすだけ**で、SAT が
最終判定するため、従来ゲートを通っていたペアの結果は不変。回帰テスト
（`crates/sim-core/src/contact.rs` の `#[cfg(test)] mod tests`——
`compute_external_forces` が `pub(crate)` のため `crates/sim-core/tests/`
からは呼べず、同一クレート内のユニットテストとして置いた）で以下を確認:
- 旧ゲート以上・外接円ゲート未満（`Δt = 3.2 m`。`gt_proto_a`: 旧ゲート
  3.05 m・新ゲート 6.146 m・真の SAT 境界 3.385 m）かつ yaw 差 90° の配置で、
  新ゲートは候補を残し SAT が非ゼロの接触力を返す。
- 同じ `Δt` で両車とも yaw ≈ 0（通常姿勢）なら、新ゲートでも「重ならない」
  と正しく判定される（過検出しないことの確認）。

**実測（24 台 10 周・`t_core_grid_b2_ten_laps_varied_abilities_zero_contact_and_gap_report`）**:
`clean_episodes=0`・`grid_start_episodes=42`・`grid_start_worst_depth=0.0933 m`・
`incident_episodes=7`・`incident_worst_depth=0.5110 m` —— **B2-4c の正典値
（0.0933 m / 42 件 / 7 件 / 0.5110 m）と完全に一致**。このシナリオでは
旧ゲートが見落としていた高ヨー重なりは発生しなかった（見落としの window
自体に入る配置が今回の乱数系列では生じなかった）ため、結果は変化しなかった。
B2-4c の閾値 0.20 m は変更していない。

**性能**: `t_perf_tick_budget_24_cars`（release）で Total(Driver+Physics+Contact)
median 0.8897 ms・p95 1.0797 ms・max 1.4904 ms。予算 4.0 ms/tick に対し
十分な余裕を維持。

**検証**: `cargo test --release`（workspace 全体）全緑・`cargo clippy
--workspace --all-targets --release` 0 警告・`cargo fmt --check` clean。
`crates/sim-vehicle/**` / `crates/sim-driver/**` / `crates/sim-line/**` の
diff は空。
テスト一覧・TODO.md の既存契約に基づき Opus 5 が監査する。
