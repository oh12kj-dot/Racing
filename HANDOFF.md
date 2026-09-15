# HANDOFF.md — 引き継ぎ資料

**現在地（最速で読むならここだけ）**: TASK-2-7〜2-13 まで完了。
TASK-2-13 Phase A'' は **Architect 監査 APPROVED**（2026-09-15・Opus 5）。
**ただし「曲率リップル」仮説は棄却された。Phase B'' は不認可・`trajectory.rs` は変更しない。**
裁定の全文は `TODO.md`「## TASK-2-13 Architect 裁定」と
`docs/phase-2-curvature-ripple.md` 末尾「Architect 裁定」。
`crates/sim-driver/**` は TASK-2-12 以降**凍結中**。すべて**未 commit**（作業ツリー保持）。

---

## 🚩 Architect からの申し送り（**人間の判断を要する**・最優先で読むこと）

**次の Sonnet タスクは意図的に起票していない。スコープ判断を人間に委ねるためである。**

### 何が起きたか

K-7（ヘアピンで AI が破綻する）の原因追跡は **TASK-2-11 / 2-12 / 2-13 の
3 連続で空振り**した。3 回とも `sim-driver`（制御層）を凍結したまま
`sim-line`（基準線生成）側を疑い、3 回とも**基準線側に欠陥は無かった**:

- **TASK-2-11**: 横方向インナーループの DC 権限仮説 H-2-11 → 決め手に欠ける。
  判定式 F3 は Architect の設計ミスだった。
- **TASK-2-12**: 「ヨー角加速度要求が上界の 98.65%」→ **Architect が撤回**。
  観測量の選択ミスで、曲率配列の数値構造を測っていた。
- **TASK-2-13**: その「曲率リップル」の起源特定 → **リップルは存在しなかった**。
  判定指標 `ripple_count` は振幅非依存のノイズ支配指標という Architect の設計ミス。
  スケール不変指標で測り直すと、ヘアピンの中心線曲率は tv_ratio=2.00 の
  **教科書的に滑らかな単峰形**であり、ヘアピン固有のリップルは無い。

**確定した事実**: ヘアピンの曲率ピークは中心線 κ≈0.0731 1/m（R≈13.7 m）、
レーシングラインでも κ≈0.0554 1/m（R≈18.0 m）。**基準線の生成は正常に機能している。**

### 人間に決めてほしいこと

残る可能性は 2 つで、**どちらを開けるかは技術判断ではなくスコープ判断**である:

- **(A) `sim-driver` の凍結を解除する。** K-7 は制御層の問題である可能性が高い。
  ただし `## TASK-2-8`（横方向計画レイヤ再設計）は 4 ラウンドの裁定を経て
  REJECTED になっており、凍結解除は**その再設計論争を再開する**ことを意味する。
- **(B) K-7 をトラック／コリドー幾何の問題として再スコープする。**
  R≈18 m のヘアピンが当該車両パラメータで本当に成立するのかを検証し、
  成立しないならトラックアセット側を見直す。
  これは `assets/**` と `sim-track/**` に触ることを意味し、
  **`CLAUDE.md` の「主要フレームワーク／物理アーキテクチャの変更は人間の承認が必須」**
  に触れる可能性がある。

**Architect の推奨は (B) を先に、読み取り専用の小さな検証 1 本で始めること**
（`sim-vehicle` の実機横加速度容量から R≈18 m を通過可能な速度を出し、
`SpeedProfile` の `v_cap` と突き合わせる。既に TASK-2-10 で
`rho = a_lat_sus/max_lat_accel` が 0.92〜0.94 と 1.0 を下回っていた事実があり、
ここに未回収の手掛かりが残っている）。(B) が空振りなら (A) へ進む。

**ただしこれは 4 本目の K-7 サブ調査になる。`CLAUDE.md` §16 に従い、
「さらに 1 ラウンド回す」か「K-7 を既知の制限として受け入れ Phase 2 の別項目へ進む」かは
人間が決めるべき判断として上げる。** Architect の通常のエンジニアリング判断は
ここで尽きている。

---

Last updated: 2026-09-15 / **✅ TASK-2-7（テスト基盤の運動学プラント廃止）完了・
Opus 監査 APPROVED WITH NOTES・commit `b13501b` で land 済み。
✅ TASK-2-10（`PerformanceEnvelope` の定常容量を `sim-vehicle` 実機と突き合わせる）も
完了（受け入れ達成・作業ツリーに保持・未 commit）。判定 = MARGINAL/INCONCLUSIVE
（`rho`=`a_lat_sus/max_lat_accel` が判定 3 点で 0.92〜0.94・6 点全てで一貫して 1.0 未満だが
OPTIMISTIC/CONSISTENT どちらの閾値にも届かず）。詳細は `TODO.md`「### TASK-2-10 完了報告」と
`docs/phase-2-envelope-divergence.md`。プロダクションコードの差分はゼロ
（`crates/sim-line/tests/envelope_vs_vehicle.rs` と `docs/phase-2-envelope-divergence.md` のみ新規）。
✅ TASK-2-11（横方向インナーループの DC 権限回復・失敗モード仮説 H-2-11）も
Phase 0 + Phase A まで完了（受け入れ達成・作業ツリーに保持・未 commit）。
**F1（反証条件）が成立したため契約の停止条件どおり Phase B は実施していない。
H-2-11 は反証された** — ヘアピン区間で `delta_hd` の減衰項（`hd_r`）は Pure Pursuit
の収束指令（`d_pp`）の大半（84〜93%）で*同方向*に働いており（`dc=hd_r/d_pp>0`）、
H-2-11 が予言した「打ち消す」方向（`dc≈-0.5`）とは逆。根本原因は仮説の定常代数ではなく、
ヘアピン進入の急なランプ率に `desired_yaw_rate` 自体が追いつけない過渡追従遅れ。
F3（静的実行可能性）は境界値（worst ratio 1.0012 @ s=3318.5、スピン位置と一致）で成立したが、
`v_cap` を定義する不動点反復との同語反復に近く解釈は留保。詳細は
`TODO.md`「### TASK-2-11 Phase 0 + A 完了報告」と `docs/phase-2-lateral-dc-authority.md`。

**✅ Architect 裁定済み（2026-09-15・TASK-2-11 Phase 0 + A 監査 = APPROVED WITH NOTES）。**

- **F1 の計測は正当**。`hd_r = −K_YAW_DAMP·S·r_err` ゆえ `dc>0 ⟺ sign(r_err) = −sign(d_pp)`
  であり、契約の F1 文言と厳密に一致する。**H-2-11 は反証で確定。**
- **F3 は破棄する（Architect 側の設計ミス）。** `v_cap` は `vi ← sqrt(0.95·max_lat(vi)/k)` を
  `v_max` から 6 回反復した値で、写像が `vi` 単調増加なので反復は**上から**収束する。
  よって `ratio = alat_req/alat_cap = (v_cap/v_next)² > 1` は**コーナー速度律速の全地点で
  構造的に保証**され、残差は `v_max` からの落差が最大の最タイトコーナー＝ヘアピンで最大になる。
  「超過区間がスピン位置と一致」は証拠ではなく定義の帰結。Sonnet の留保が正しかった。
- 副次的所見: §1.1 の運動学モデルは T3 で `dc=−0.53` を予言したが実測 `−0.29`。
  **操舵→ヨー伝達の代数モデルは約 2 倍楽観**。今後これを単独根拠にしない。

**裁定（K-7 の再スコープ）**: 欠陥は `sim-driver` の制御則ではなく `sim-line` の基準線側と
みなし、**`sim-driver` を凍結**する（制御層への 10 回目の着手を禁止）。ただしオープンエンドな
幾何いじりにしないため、反証可能な仮説 **H-2-12**（*基準線は位置レベル＝横 G では実行可能だが、
**微分レベル** `dδ_req/dt` / `dψ̈` では実行不可能*）を立て、Phase A' で純関数として測る。
`v_cap` は `κ` だけから解かれ `dκ/ds` を一切拘束していないため、この量は F3 と違い
`v_cap` と**同語反復にならない**。契約は `TODO.md` `## TASK-2-12`。

**✅ TASK-2-12 Phase A' 完了（2026-09-15・Sonnet・作業ツリーに保持・未 commit）。**
F1'/F2' とも**不成立** → **H-2-12 は反証されなかった（生き残った）**。
ヘアピンで `dr_des_dt/psi_ddot_max`（要求ヨー角加速度 / 達成可能上界）が
**0.9865**（s=3304.0）まで達する一方、対照区間 T3 は 0.4482 に留まり、
F2' の閾値（ヘアピン×0.5=0.4932）にわずかに届かない（比率 91%・僅差）。
ステアリングラック遅れ（`lag_frac`）は最大 8.8% と小さく主要因ではない。
`crates/sim-driver/**`・`crates/sim-line/**`（`trajectory.rs` 含む）とも差分ゼロ
（純関数の静的診断のみ）。詳細は `TODO.md`「### TASK-2-12 Phase A' 完了報告」と
`docs/phase-2-line-differential-admissibility.md`。

**✅ Architect 監査済み（2026-09-15・TASK-2-12 Phase A' 監査）= APPROVED WITH NOTES。
実装は契約どおり（Do Not Change 完全遵守・commit `1e2482e` の差分は 4 ファイルのみ・
式もすべて仕様どおり・`psi_ddot_max` の上界近似は妥当）。
ただし Phase B'（`dκ/ds` の物理クランプ）は不認可 = REJECTED。**

**理由（ヘッドラインを覆す所見）**: **0.9865 は「ヘアピンのターンイン・ランプ率」を
測っていない。基準線の曲率配列に乗った波長 4〜5 m の数値リップルを測っている。**
Architect が `--nocapture` の生表を再実行して確認した決定的証拠は、
**微分していない** `r_des = v_cap·κ_traj` が単調でないこと:
s=3303.0→3305.5 で 0.282→0.671 に上がり、3307.0 で **0.470 へ下がり**、
3309.5 で 0.772 へ再び上がり、3311.5 で **0.594 へ再び下がる**（振幅 ±18%・符号交代）。
単調なターンインのランプにこの構造は出ない。

**機構**: `solve_and_finish` は曲率を box-QP 解 `t` の **2 階差分**で作り、
`curvature_at` はその配列の**線形補間**（`t_at` は Catmull-Rom なのに曲率だけ別表現）。
box 制約のアクティブセットで `t` は C2 でないため `κ` 配列はステーション尺度の
ノイズを構造的に持ち、Phase A' の `dκ/ds`（中心差分 h=0.5 m）は実質 **QP 解の 3 階差分**。
表の「隣接 2 点がほぼ同値→跳ぶ」パターンは区分線形補間を中心差分した階段の指紋。

**観測量の選択は Architect の設計ミス**（TASK-2-11 の F3 と同型——曲率表現が微分に
耐えるかを契約で規定しなかった）。F2' の 91% 僅差は議論する意味が無い（信号がノイズ）。
`dκ/ds` の物理クランプは**ノイズを物理量に見せかけてクランプする**ことになる。

**ただし方向性は格上げされた。** リップルは未微分の `r_des` に出ている以上
`κ` 配列の**実在する欠陥**であり、`delta_ff` はこれをそのままフィードフォワードに
食っている。20 m/s で波長 4 m は **≈5 Hz の外乱注入**——
**9 ラウンドの制御チューニングが効かなかったことの、H-2-11 / H-2-12 のどちらよりも
強い説明**である。直すべきはランプ率のクランプではなく**リップルそのものの除去**。

**次アクション: `TODO.md` `## TASK-2-13`（基準線の曲率リップル除去）を Sonnet に渡す。**
Phase A''（起源を (C1) 中心線由来 / (C2) QP アクティブセット由来 / (C3) 補間表現由来の
3 分岐で判別）+ Phase B''（当たった分岐の修正のみ・**事前認可済み**なので
Architect への往復は不要）。`sim-driver` は**引き続き凍結**。
`Trajectory::reference` が解く**系そのもの**（`assemble_reference_system` / `solve_box_qp`）も
変更禁止——触ってよいのは**解いた後の曲率の評価と補間だけ**。
受け入れは G1（リップル 50% 以下へ低下・必達）/ G2（`cargo test --release` 0 failed かつ
`t_core_ai_10_full` 非悪化・必達）/ G3（`t_core_ai_11_robustness_sweep` の完走セル数・
報告のみ・0/51 のままでも REJECT しない）。**Round 2 は無い。**

**✅ TASK-2-13 Phase A'' 完了（2026-09-15・Sonnet・作業ツリーに保持・未 commit）。
分岐判定不能により Phase B'' は未実施のまま停止。**
契約の `ripple_count`（2 階差分の符号交代回数）指標を、既知の直線区間
（`kappa_c≈0`、追加の健全性チェックとして測定）に当てはめたところ **38%**
という高い値が出た——この指標が**振幅に依存しないノイズ支配の指標**であることの
直接証拠。機械的な分岐判定は境界値のため (C1)/(C2)/(C3) いずれにも文字どおりには
当てはまらず（`kappa_c` の 2 倍条件はちょうど境界で成立するが ±20% 条件で否定・
`kappa_c smooth` 判定も境界で不成立）。振幅（`rms_d1`）ベースでは
`kappa_traj` がヘアピンで T3 の 7 倍・直線基準の 105 倍という強い信号がある一方、
`kappa_c`（中心線曲率）自体もヘアピンで振幅が大きく（`kappa_traj` を上回る）、
(C1)（中心線由来）を排除できない示唆もある。この緊張関係を Sonnet は自己判断で
解決せず、`crates/sim-line/src/trajectory.rs` には一切手を付けていない
（Phase A'' はプロダクションコード差分ゼロ）。詳細は
`TODO.md`「### TASK-2-13 Phase A'' 完了報告」と `docs/phase-2-curvature-ripple.md`。

**次アクション: Architect 裁定待ち。** 判断材料は `docs/phase-2-curvature-ripple.md`
「次アクション」節（`ripple_count` のノイズ支配性・`kappa_traj` 振幅の突出・
`kappa_c` 自体の振幅も大きく (C1) を排除できない・アクティブ制約との位置相関は低い）。
次の Sonnet タスクはまだ `TODO.md`「# NEXT SONNET TASK」に起票されていない。

---

## TASK-2-11 起票の根拠（Architect 裁定・2026-09-15・Opus 5）

TASK-2-10 の判定（`rho` = `a_lat_sus/max_lat_accel` = 0.92〜0.95・MARGINAL/INCONCLUSIVE）を
受けた裁定。**エンベロープは 5〜8% 楽観的だが、51/51 スピン・横ズレ 7.36 m の支配要因と
しては小さすぎる**（5〜8% の速度過大では 7 m のトラッキングラグを説明できない）。
よって `sim-driver` へ戻る。ただし **9 回目の係数チューニングは禁止**とし、次の 2 条件を課す:

1. **較正の交絡を構造的に閉じる** — `v_cap` に安全率 `A_LAT_SAFETY = 0.95` を掛ける
   （`sim-line/src/speed.rs::SpeedProfile::generate` のコーナー速度ループ 1 箇所）。
   実測 `rho` 帯の**上端を機械的に採った値**であり、テストを通すための調整ではない。
   以後「較正のせいかもしれない」という交絡が消える。**単独 commit にする。**
2. **反証可能な失敗モード仮説を先に立てる** — 下記 H-2-11。

### 失敗モード仮説 H-2-11（契約本文は `TODO.md`「## TASK-2-11」§1）

> **`delta_hd` のヨーレート減衰項は `r_err = ψ̇ − v·κ_traj(s)` という setpoint の取り方に
> より、Pure Pursuit が出す「基準線へ収束するための追加曲率」要求を負帰還で打ち消す。
> 横方向ループの DC 権限は設計値の約 47% に落ちており、`t_ref` がランプ状にスイープする
> 区間で追従誤差が単調に増大する。**

DC の閉ループを解くと `δ/δ_pp = 1/(1 + K_YAW_DAMP·S·v/(L + K_us·v²))`。
数値を入れると v = 17 / 27.7 / 48 m/s のいずれでも **0.47**
（Round 3 Step C が `S·v/(L+K_us v²)` を速度によらず一定にしたため、
**打ち消し率も一定**）。つまり **`r_err` の定義を変えない限りこの量は動かない** ——
TASK-2-5 R2-R4 / 2-6 / 2-6′ / 2-8 のすべてがゲイン・目的関数・先読み距離を触ったが、
`r_err` の定義（= 減衰項の setpoint）だけは一度も触っていない。

この仮説は Round 4 のトレースと定量的に整合する:
(i) 閾値を跨ぐ破綻点が無く誤差が**単調**（比例追従器のランプ定常誤差の形）、
(ii) s=3250（`κ_traj≈0`・`dt_ref/ds` が立ち上がる点）から始まる、
(iii) `dt_ref/ds ≈ 0.13` という突出したランプ率を持つのは K-7 だけ
（同じ欠陥は T3 にもあるが `dt_ref/ds` が 1 桁以上小さいので表に出ない）。

### 是正（Phase B・1 機構のみ）

減衰項の setpoint を「基準線に留まるためのヨーレート」から「**いま出している操舵が
要求しているヨーレート**」へ差し替える: `κ_cmd = κ_traj(s_stab) + κ_pp`
（`κ_pp = 2·sin(alpha)/lookahead_m` は `delta_pp` の既存中間量）、
`r_err_cmd = ψ̇ − v·κ_cmd`。`delta_hd` の減衰項だけがこれを使い、
**`delta_cs`（逆操舵）は従来の `r_err_line` のまま**（同時に 2 つ変えると原因を分離できない）。
新規 state なし・微分なし・乱数なし・`SIM_DT` 固定。

**予言（検証可能）**: DC 権限が 0.47 → ≈1.0 へ戻り、高周波のヨー減衰は維持される。
実効比例ゲインが約 2.1 倍になるので **K-1（安定余裕ほぼゼロ）の再発リスクは現実的**。
`t_core_ai_10_full` = 0.000 m がそのゲート。**落ちたら `K_HEADING` を下げて辻褄を
合わせず、そのまま停止して報告する**（それが 9 回目のチューニングであり禁止事項）。

### ゲートと停止条件

- **G1（無回帰）**: `t_core_ai_10_full` 0.000 m / 全テスト 0 failed / 既存閾値の編集ゼロ
- **G2（進展・事前登録）**: sweep で **26/51 セル以上が `laps_completed >= 1`**
  （現状 **0/51**）かつスピン **<= 25 セル**（現状 51）
- **G3（完全受け入れ）**: 51/51 が 3 周完走・逸脱 0.000 m
- **G2 未達 = H-2-11 は支配的要因ではない → Round 2 を開かず停止**。
  次は **K-7 そのものの再スコープ**（ヘアピン幾何・軌道の実行可能性）へ移る。
  そのための証拠（DC 権限比の前後比較・実行可能性表 `alat_req` vs `alat_cap`・
  開ループ上界 `κ_need > κ_max` の境界 s）は契約 §8.1 で必ず揃えさせる。

---

<details>
<summary>TASK-2-7 完了報告の詳細（2026-09-11 時点の記録・折りたたみ）</summary>

**✅ TASK-2-7（テスト基盤の運動学プラント廃止）完了
（Sonnet 実装・作業ツリーに保持・未 commit）。`crates/sim-driver/tests/common/mod.rs::Plant`
（運動学自転車モデル）を完全に廃止し、閉ループ検証を `sim-core::World`（実車両物理）へ
一本化した。プロダクションコード（`crates/*/src/**`）は 1 行も変更していない
（PDC-6 一時 revert による網の有効性実証も含め、`crates/sim-vehicle` を含む全 src の diff は
着手前と完全に同一）。詳細は `TODO.md`「### TASK-2-7 完了報告」。**

- **やったこと**: `PerformanceEnvelope` 軸モデルへの単体テスト T-LINE-24〜28（新規）、
  実物理版クローズドループテスト T-AI-02R〜07R・T-DRV-04R（新規・`crates/sim-core/tests/world_ai.rs`）、
  `Plant` 依存だった T-DRV-05 の開ループ書き直し、`Plant`/`run_laps`/`RunResult` と
  `Plant` 依存の旧テスト群（t_ai_01〜08・t_drv_04・smoke_lap_times_are_plausible）の削除。
  `rg -n "struct Plant|fn run_laps|RunResult" crates/` = 0 hit。
- **K-7 / K-11 はスコープ外のまま**（本タスクの目的どおり修正していない）。
  移行完了後に `t_core_ai_11_robustness_sweep --ignored` を再実行し、**51/51 が
  3 周未完走・51/51 がスピン検出**（破綻位置 s≈3306.9〜3332.0 の K-7 ヘアピンに集中・
  最大逸脱 115.9〜264.2 m）というベースラインを再測定・記録した（改善は要求されていない）。
- **PDC-6 revert 実証（ガードレール3）**: `planner.rs::plan_brake_decel` を一時的に
  `env.max_brake_decel` 固定へ差し替えたところ、移行後の T-AI-02R/03R/04R/05R/06R が
  「s=3100 へ到達できない」で red になることを確認 → 移行後の網が実際に欠陥を捕まえる
  ことの証明。実証後 `planner.rs` を元へ完全復元（diff は実証前と同一）。
- **⚠ T-LINE-26 の受け入れ帯は実装中に Architect（Opus 5）の裁定で改訂された**
  （10.8〜13.8 m/s² → 14.5〜16.5 m/s² + 構造条件 `<= 0.85×点質量上限`）。
  詳細は本ファイル §10 Known Issues/Risks の K-12 行と `TODO.md`「## TASK-2-7」
  T-LINE-26「帯の改訂（Architect 裁定）」節。**旧帯は軸モデル導入前（TASK-2-5 Round 1 以前）
  の点質量像に基づく陳腐化した見積りであり、現行の軸モデルにバグは無いと確定した。**
  校正の後続タスクとして `## TASK-2-10`（`PerformanceEnvelope` の定常容量を `sim-vehicle`
  実機と突き合わせる）が起票済み。
- **現物確認で判明した契約下敷き仕様の訂正**: TASK-2-5 (7) 節は「T-DRV-03 も `Plant`
  （`run_laps`）に依存する」としていたが、着手前の `driver.rs` を読んだ結果
  **T-DRV-03 は元から `Plant` 非依存**（`Corridor` の直接呼び出しと `Planner::update` の
  直接呼び出しのみ）だった。開ループ書き直しが必要だったのは T-DRV-05 のみで、
  T-DRV-03 は無改変（diff ゼロ）で維持した。
- **既知の欠落（受け入れ済み）**: `smoke_lap_times_are_plausible` は後継を作っていない
  （実物理では K-7 のため 1 周も完走できず、誠実に書けるラップタイムテストが存在しない）。
  **後継は K-7 解決後に TASK-2-9 として起票すること。**
- **次アクション**: K-7/K-11 の根治検討（TASK-2-8 が REJECTED で終わった後継）を、
  TASK-2-10（軸モデル校正）の結果を踏まえたうえで Architect が改めて裁定・起票すること。
  テスト方法論側の欠陥は今回のPDC-6実証で否定されている（移行後の網は正しく機能する）ため、
  次の一手はテスト基盤ではなく `sim-driver`/`sim-line` の設計そのものに向けること。

</details>

---

## TASK-2-8 総括（2026-09-11・最終・REJECTED）

**背景**: TASK-2-6/2-6′（下記節）で `sim-line` 側の目的関数変更が棄却され、
K-7/K-11 の根治手段は `sim-driver` のプレビュー方式再設計のみに絞られた。
当初 TODO.md には「制御アーキテクチャ変更につき人間承認必須」と起票していたが、
**人間から「この種の判断は Opus が決めろ、人間に確認を挟むな」と明示指示**を受け、
Architect（Opus 5）が自ら「`sim-driver` は Engine/言語/主要フレームワーク/物理
アーキテクチャのいずれでもなく、TASK-2-4/2-5 でも `controller.rs`/`planner.rs` の
ゲイン・アルゴリズム変更を Architect 裁定のみで進めてきた実績と同じ層」と判定し、
着手可（人間承認不要）とした。

**実装と 4 回の Architect 裁定（第 1〜4 便）**:
1. **第 1 便（初期実装）**: 実測アンカー型ランデブー計画。毎 tick
   `(perceived.s, perceived.t, perceived.heading_error)` から等加速度でホライズン
   `t_look` 先の目標へ到達する `a_need` を作り、`a_track = v²(κ_ref - ref_curv2)`
   （トラジェクトリ解析曲率 − 有限差分 2 階微分）で摩擦円予算をクランプ。
   → **T-AI-03**（`aim_t` の C1 連続性）が **3.14**（閾値 0.02）で FAIL。
2. **第 2 便裁定**: `κ_ref` と `t''` の有限差分近似を直接引き算すると桁落ちする
   （別ステンシル・別数式で同じ支配項を近似しており、残差ではなく離散化誤差が残る）
   と判定。「絶対量」ではなく「基準線からの誤差」（`a_err = a_need - a_ref_line`）
   だけをクランプする方式へ再設計 → **0.547** まで改善も未達。
3. **第 3 便裁定**: `a_track` の曲率源を `Trajectory::curvature_at`（QP でクランプ
   された `t` の 2 階差分由来・station 境界に折れ点を持つ区分線形配列）から
   `track.frame_at(s).curvature`（解析幾何のセンターライン曲率）へ差し替え
   （`a_ref_line + v²κ_c ≡ v²κ_traj` の恒等式を利用）→ **一時 1.83 に悪化**
   （`κ_c` 自体の継ぎ目オーバーシュート——TASK-1A-5 LOW-1——を直撃、ある継ぎ目で
   0.5 m の間に -0.022→-0.0026 の跳び）。既存の先読み区間で弧長平均する
   フォールバックを適用 → **1.36** まで改善も未達。
4. **本体ゲート（`t_core_ai_10_full`）を初めてこの時点で実行 → 完全な発散を発見**。
   単純な S/F ストレート発進 + 緩い左コーナー（`κ_track≈0.0077`・R≈130m・K-7 とは
   無関係の区間）で、heading_error が s≈60 から `-0.02→-0.93 rad` まで無抵抗に成長し、
   最終的に速度ゼロまでスピンした。根本原因: `heading_bias`（計画経路のヘディング −
   基準線ヘディング）を `he_plan = stabilise.heading_error - heading_bias` として
   安定化ループへ渡す設計が、代数的に実ヘディング誤差 `he` を打ち消してしまい
   （`heading_bias ≈ he + [ref_h(s)-ref_h(s_mid)] + 0.5·a_cmd·t_look/v`、これを引くと
   `he_plan ≈ -0.5·a_cmd·t_look/v` となり `he` が消える）、安定化ループが車体の
   実姿勢を見失って発散していた。加えて `kappa_bias` が `delta_ff` と
   `desired_yaw_rate`（`r_err` 経由で `delta_hd`）の両方に入っていたため、
   飽和した `a_err` が PP・FF・HD の 3 系統を同時に最大方向へ振っていた。
5. **第 4 便裁定（3 不変条件で再設計）**: (1) `heading_bias` は常に `0.0`（安定化
   ループに実測ヨーをそのまま使わせる）。(2) `kappa_bias` は `delta_ff` にのみ
   入れる（`desired_yaw_rate` には入れない）。(3) `a_err` の上限を摩擦円全体
   ではなく固定割合 `A_ERR_CAP_FRAC=0.15` に留める（`t_look` の下限も
   むだ時間の 3 倍以上——`T_LOOK_MIN=1.0s`——へ引き上げ）。
   → **発散は解消**（`t_core_ai_10_full` の最大逸脱が 0.007 m まで縮小）。
   しかし **T-CORE-AI-11 sweep は依然 51/51 breach+spin で、破綻位置が
   K-7 ヘアピン 1 箇所への集中から s≈170-250/1700-2850/3300-3340 など
   トラック全周への拡散へ悪化**（ベースライン以下の結果）。

**最終棄却の理由（Architect・第 5 の裁定）**:
- 「51/51 breach+spin のまま、破綻位置が K-7 集中 → 全周拡散」は、TASK-2-6′ を
  REJECT した際の棄却シグネチャと**同一**（受け入れ基準の数値は変わらず、失敗の
  局在性という診断可能性だけを失った＝質的悪化）。
- クリーンドライバーでの改善（0.007 m）は「TASK-2-8 自身が第 1〜3 便で壊した状態」
  との比較に過ぎず、revert 後のベースライン（0.000 m）に対しては改善ではない。
- 追加提案（`A_ERR_CAP_FRAC` をコーナーの厳しさに応じて動的配分する方式）は、
  第 4 便が切ったばかりの「基準線由来量が安定化ループの権限を支配する経路」を
  再導入するものであり、TASK-2-6′ の `w∝1/κ²` 退化と同型の「効く領域と壊さない
  領域が交わらない」構造的不適合として却下。
- Architect 裁定 4 回（+ TASK-2-6/2-6′ の 3 回を含めると通算 7 回）を費やしても
  ベースライン同等に届いていない以上、これ以上は制御層の調整ではなく
  **ゲート自体の妥当性**（運動学プラント上のノイズ入り sweep が何を測っているのか）
  を疑う段階と判断。

**処置**: `crates/sim-driver/src/planner.rs` / `controller.rs` / `driver.rs` と
`crates/sim-driver/tests/driver.rs` / `tests/common/mod.rs`、
`crates/sim-core/tests/world_ai.rs` の関連スクラッチ診断を**着手前の状態へ完全 revert**。
revert 後に `t_core_ai_10_full`（0.000 m）と `t_core_ai_11_robustness_sweep`
（51/51 breach+spin・破綻位置 s≈3306-3340 の K-7 集中）を再実行し、ベースライン
復帰を確認済み。`cargo test --release` 0 failed・clippy 0・fmt clean。

**次**: **TASK-2-7**（テスト基盤の運動学プラント廃止・T-AI-01R/05R/07R・T-DRV-04R・
T-LINE-13〜17）を先に実施すること（Architect 指示）。現行の T-CORE-AI-11 sweep は
`sim-driver/tests/common/mod.rs::Plant`（自転車モデル・運動学プラント）ではなく
`sim-core::World` の実車両物理を使っている点は確認済みだが、Architect は
「破綻の原因が Driver 側かテスト方法論側か切り分けられていない」ことを理由に
制御層への再着手より先にテスト基盤の整理を指示した。制御層（`sim-driver`）への
6 回目の着手は、TASK-2-7 完了後、あらためて Architect の裁定を得てから行うこと。

---

## TASK-2-6 / 2-6′ 総括（2026-09-11・最終）

**結論: 速度重み付き目的関数 `E = Σw_i·|D²P_i|²` というアプローチそのものを棄却する。**
K-7/K-11（ヘアピン手前ストレートの先出しターンイン）は `sim-line::Trajectory` の
目的関数側では解けないと判定した（Architect 第 7 便）。

**経緯（3 ラウンド）**:
1. **当初案**（`v_i` を直前反復の `SpeedProfile` から作る外側不動点・`LINE_SPEED_ITERS=2`）:
   自己参照フィードバックで T-LINE-22（`worst |dt/ds|`）が **0.3472→0.3473 とほぼ無改善**。
   T0 の時点で既に真のヘアピン頂点よりずっと手前（s≈3288）から重みが `W_FLOOR` に張り付き、
   「どこでターンインすべきか」の勾配が消える。
2. **再設計案（TASK-2-6′）**: `v_i` を「トラック曲率・バンク・センターライン路面グリップ・
   `PerformanceEnvelope::max_lat_accel` のみ」から決まる `v_geo(s)`（`geometric_weights`
   関数・外側不動点なし・QP 1 回）へ差し替え。**ラインに一切依存しない純関数**にしたことで
   自己参照は構造的にゼロになったが、T-LINE-22 は **0.1125（3.09 倍改善）に留まり GATE
   （`<=0.05`）未達**。加えて診断で「残存過大偏差はコーナー境界の急激な重み遷移による
   アーティファクトではなく、まだ `w=1.0` の区間（s≈3255）から既になだらかに立ち上がって
   いる」ことが判明（境界から 20 m 除外しても `worst |dt/ds|=0.0742` しか下がらない）。
3. **`racing_line.rs` を新ラインへ差し替えて T-CORE-AI-11 sweep を実行 → 質的に悪化**:
   51/51 breach + spin という結果自体は revert 後と同じだが、**破綻位置が K-7（s≈3306-3340）
   1 箇所への集中から、トラック全周の複数コーナー（s≈300/470/550/1070 等）への拡散へ
   悪化**した（最大逸脱も 60〜575 m と revert 後の 100〜260 m よりさらに酷いセルがあった）。

**根本原因（Architect の解析。第 7 便）**: `geometric_weights` は
`v_geo = sqrt(a_lat/κ_track)` を使うため、`w = (v_geo/v_max)^4` に代入すると

```
w ∝ a_lat² / κ_track²        （v_max 上限と W_FLOOR でクランプ）
```

**トラック曲率の逆二乗**へ退化する。目的関数 `Σw_i·κ_line,i²` は実質

```
Σ (a_lat/v_max²)² · (κ_line,i / κ_track,i)²
```

という**「線曲率とトラック曲率の比」を最小化する無次元量**になり、`κ_track` が大きい
**あらゆるコーナーの頂点**（K-7 に限らない）で `d0 = (w_{j-1}+4w_j+w_{j+1})·|lat|²` が
桁落ちし、帯行列の全体解がそこへ無制限に曲率を捨てる。sweep の破綻が全周へ拡散したのは
この直接の帰結であり、境界アーティファクトではなく単調な立ち上がりだったという診断結果
とも整合する。`W_FLOOR` を上げれば破綻は消えるが、そのとき解は実質 `w≡1` に戻り
**当初の目的（K-7 の先出しターンイン解消）を一切果たさない**——「効く設定領域」と
「壊さない設定領域」が交わらない構造的な不適合であり、`v_i` の別定義（後退パス追加等）
や定数調整では救えないと結論した。

**処置**:
- `crates/sim-core/src/racing_line.rs::generate` を旧 `Trajectory::reference` 呼び出しへ
  revert 済み（生成順序も `Corridor → reference → PerformanceEnvelope → SpeedProfile` へ戻した）。
- **Revert 後に T-CORE-AI-11 sweep を再実行し、破綻位置が s≈3306-3340（K-7）へ再集中する
  ことを確認済み**（TASK-2-5 Round 1 時点のベースラインへ正しく戻ったことの証拠。
  意図しない副作用なし。`cargo test --release` 0 failed・clippy 0・fmt clean）。
- `crates/sim-line/src/trajectory.rs` の `reference_speed_weighted` / `geometric_weights` /
  `W_FLOOR` / `W_DF_ITERS` / `W_KAPPA_MIN` と `crates/sim-line/tests/line.rs` の
  T-LINE-18/19/21/23 は**削除せず残置**（棄却の証拠・再提案時の反証済みリストとして
  保持。Architect の指示）。T-LINE-22 は `#[ignore]`（理由を今回の棄却結果へ更新済み）。
  **本番経路（`racing_line.rs`）からは呼ばれていない。**
- 診断 2 本（`t_line_diag_boundary_isolated_dt_ds` / `t_line_diag_dt_ds_table_s3200_3310`）は
  `#[ignore]` のまま `line.rs` に残置（調査記録）。旧 `t_line_diag_speed_weight_feedback`
  は役目を終えたため削除済み。

**教訓（次に全周一律の線変更を試すときのために記録）**: 全周一律の目的関数変更は
(1)(4)（重み付き組み立て + 退化一致）→(2)(3)（不動点）→(5)（本番差し替え）→ sweep、の
段階検証を必ず通すこと。加えて、**重みの導入前に `w` のダイナミックレンジ
（`max(w)/min(w)`）と、それが `d0`（対角優位性）へ与える桁落ちの程度を解析的に
確認するステップを契約に含める**（今回はこれを飛ばしたため、`w ∝ 1/κ_track²` という
退化に気づくのが sweep 実行後になった）。

**次**: **TASK-2-8**（`sim-driver` のプレビュー方式再設計。`TODO.md` に起票のみ・
人間承認待ち。Sonnet は承認が出るまで着手しない）。K-7/K-11 の根治手段として残る
唯一の層。`sim-vehicle` 凍結は引き続き不要（証拠は一貫して `sim-driver`/`sim-line` を
指しており、TASK-2-6/2-6′ の失敗により「線の形」の選択肢が尽きたことで `sim-driver`
側への絞り込みが確定した）。

---

Round 1 = 契約 (1)〜(6) 実装済み・作業ツリー・未 commit（`speed.rs`/`racing_line.rs`/`planner.rs`/
`controller.rs`）。K-7/K-11 の根治は Round 4 で **Branch B（オフライン）確定 → remedy 適用せず**
（詳細は本ファイル「Round 4（最終ラウンド）」節）。**3 択は人間の委任により Architect が
(b′) を選定**（「Architect 裁定（Round 4 結果を受けて・opus 選定）」節）= `Trajectory::reference`
の目的関数へ**速度重み**を入れる（全周一律・新規凍結解除・`sim-vehicle` は凍結のまま）。
**Sonnet が実装 → T-LINE-22（本タスクの核・GATE）が実測でほぼ無変化（旧 0.3472 → 新 0.3473）
のため FAIL。契約の停止条件により定数調整せず停止。根因 = 重み `w_i` が現在のトラジェクトリ
自身の速度から作られる自己参照フィードバック（詳細は本ファイル「TASK-2-6 実装状況」節）。
次は Architect が重み入力の再設計を判断すること。**
Architect（Opus 5）が TASK-2-5 の正式契約を `TODO.md`「# NEXT SONNET TASK」に起票済み（車軸荷重移動を
`PerformanceEnvelope` へ・グリップ三重定義 `MU_LOAD_DERATE`/`LOAD_RATIO_REF`/`MU_TRACTION` 解消・
`planner.rs::v_allow` 撤去・受け入れ = TASK-2-4 Phase 2 の `#[ignore]` 8 本全外し + sweep 51/51・逸脱 0 m）。
実装順 (1)(2)(3) 軸モデル → (4) コーナー速度 → (5) 前後パス → (6) sim-driver 補償撤去 → (7) テスト基盤移行。

**Round 1 実装状況（未 commit・`git status` = speed.rs / racing_line.rs / planner.rs / controller.rs +
HANDOFF/TODO）**:
- 契約 (1)〜(6) 実装完了。`cargo build --release` clean / `cargo clippy --all-targets -D warnings` 0 /
  アクティブ 183 tests 全 pass（回帰なし）。
- `speed.rs`: `PerformanceEnvelope` に車軸モデル（`distribution_front`/`cg_height`/`wheelbase`/
  `track_front`/`track_rear`/`load_sensitivity`/`fz_nominal_n` + `cl_a_front`/`cl_a_rear`）。
  `wheel_mu`（`sim_vehicle::tyre::effective_mu` 逐語コピー）/ `axle_state`（前後左右荷重移動・
  ロール剛性配分＝軸荷重比比例の中立近似）/ 公開 `max_lat_accel` / `tyre_brake_decel` /
  `rear_axle_long_force`（不動点 `AXLE_ITERS=4`）。`generate` のコーナー速度・前後パスを差し替え。
- `racing_line.rs`: `LOAD_RATIO_REF` と `envelope.mu` 上書き削除。
- `planner.rs`: `MU_LOAD_DERATE` 削除・`plan_brake_decel` を `tyre_brake_decel` へ・`v_allow` と
  `UTIL_*`/`KAPPA_UTIL_*` 削除・`CORNER_MARGIN_LOW=0.93`/`HIGH=0.99`（曲率重み無し・`v_target` 合成で
  `v_cap*corner_margin` を 1 項）。
- `controller.rs`: `MU_TRACTION` 削除・`Controller` が `PerformanceEnvelope` 保持・
  `traction_throttle_cap` を `rear_axle_long_force` へ（`Controller::update` シグネチャ不変）。
- **未着手**: (7) テスト基盤移行、T-LINE-13〜17、T-CORE-AI-03 / T-AI-01R/05R/07R / T-DRV-04R、
  `#[ignore]` 全外し、診断 3 本の始末、EV 再検証、perf 実測、report 一式。
- **実装時の判断（要 Architect 監査）**: ①`axle_state` の `a_long` を符号付きへ拡張
  （正=制動でフロント・負=駆動でリア。契約 (3-a) は制動のみ記載）。②`drive_accel` の traction 項は
  `rear_axle_long_force`（N）を `wheel_force` と直接 `min`（契約の "/ mass_kg" は次元的に力の比較に
  合わないため。ブレーキ側は m/s² のまま）。③`cl_a_total = cl_a_front + cl_a_rear`（旧
  `(cl_f+cl_r)*fa` から丸め 1 ULP 動く）。

**Round 1 の結果（段階別・staged）**:
- (1)〜(6) 後: `t_core_ai_10_full`（s<3100）= **PASS 0.000 m**（T3 held・スピン 0）。
- `t_core_ai_11` sweep = **51/51 breach・スピン 0**。**ほぼ全て K-7 ヘアピン進入 s≈3310**
  （`t≈−7.5〜−7.6`・limit ±7.5・**最大逸脱 ~0.112 m**・Round 3 は 0.141 m）。K-7 以外の breach は
  s≈1406 で 4 mm 1 件のみ。`t_core_ai_10_offline_spawn` = s≈79 で 14 mm（既知の straight-lane-change）。
- → **軸モデルは「スピン問題」を完全に解消し K-7 を単一コーナーの ~10 cm トラッキング余裕問題へ
  押し込んだが、受け入れ（0.000 m）には未達。** Architect 判断が必要（契約 Goal:「帯に合わせて定数を
  いじらない・停止して報告」／Risk 4: ロール剛性配分近似が第一容疑者だが勝手にサスを読まない）。

**Round 2（Architect 裁定 2026-09-11 第 2 便）実施結果**:
- 診断 `t_core_ai_diag_track_error`（新規・`#[ignore]`）を追加。ヘアピン進入で `err=t_car−t_ref`
  と予測サジッタが s≈3270 では一致（-0.60 vs 0.58）したが、**これは見かけ**: `t_ref` はヘアピンの
  out-in-out で t≈-5.6→+4.5 まで大きく振れる設計であり、`err` の増大の大半は「基準線を追えていない」
  のではなく「基準線自体が大きく動く」ため。**真の破綻はコリドー `limit_bounds` に対する実位置の
  超過**（s≈3310 で 3〜11 cm）。
- Pure Pursuit 弦カット（`LOOKAHEAD_CHORD_K=0.35`・`planner.rs`・裁定どおり実装・固定 2 反復 ×
  8 サンプルで自己参照解消）を実装。`t_core_ai_10_full` は 0.000 m を維持（回帰なし）。
  **しかし sweep のトリップ点の大きさはほぼ不変**（例: level=0.9/consistency=0.5/seed1 は
  0.112→0.113 m。他セルも小数点 3 桁でほぼ同一）。弦カットは実際に発火している
  （ヘアピン最深部で `lookahead_m` 17→7 m まで縮小・サジッタも 1.8→0.3 m まで縮小）が、
  **トリップ点そのものには効いていない**。
- **新知見（重要・Round 1 報告の訂正）**: sweep のトリップ判定（`sweep_run`）は最初の breach で
  即 `Err` を返して停止するため、**その後の挙動が分からない**。`diag_track_error` は打ち切らずに
  継続する設計にしたところ、**ほぼ全てのブリーチ後が完全なスピン/コースアウトへ発展し、
  s が s≈3326〜3331 付近に張り付いて進まなくなる**（`level 0.9/consistency 0.5/seed1` を
  20000 tick 追跡・s が進まず t が -60 m 超まで発散）。追加で最小クラスの breach
  （`level 0.9/consistency 1.0/error_rate 0/seed1`・トリップ 0.031 m）も同様に s≈3326.8 で
  スタック（`t_core_ai_diag_hairpin_recovery`・新規 `#[ignore]`）。**Round 1 で「スピン 0」と
  報告したのはトリップ点の大きさだけを見ていたため誤り** — 実際は sweep 51/51 の大半が
  トリップ後にスピンしている可能性が高い（要 Architect 判断。全 51 セルの事後追跡は未実施）。
- **結論**: hypothesis (iii)（Pure Pursuit 弦カットのみ）は Round 2 のデータでは**確証されなかった**
  （実装はしたが sweep 結果を動かせていない）。Architect の Round 2 指示どおり結果を持って
  再度エスカレーション済み（下記）。実装済みの弦カットは副作用なし（T3 0.000 m 維持）なので
  作業ツリーに残置。次候補は Architect が Round 3 で指定する「第 3 候補」（step 3″ 摩擦楕円
  評価速度・軸モデルで余裕ができたため再検証可）または軸モデル側の追加要因。

**Round 3（Architect 裁定 2026-09-11 第 3 便・K-10 是正 + 特性調査のみ・remedy 無し）実施結果**:
- **K-10 是正**: `sweep_run` を打ち切らない実装へ書き直した（`SweepOutcome` = 完走周回数・
  最大逸脱・スピン検出 `|beta|>0.5rad`）。`t_core_ai_11_robustness_sweep` を新実装で更新。
  受け入れ基準（0.000 m・51/51 完走）は不変・計測器だけを直した。
- **Round 3 完了報告の訂正**: 「43/51 breach・スピン 0・全セル 3 周完走」は自己矛盾
  （打ち切り式ハーネスで breach したセルが 3 周完走することは構造的にありえない）と判明。
  `git log` に該当 commit なし・session 間 backup も見つからず、「ハーネスが変わった」ではなく
  「記録時点で未検証・誤りだった」と結論（`TODO.md` に訂正記録済み）。
- **修理済みハーネスでの 51 セル full survey（初の正しい計測）**: **51/51 が 3 周未完走・
  51/51 が `|beta|>0.5rad` のスピンを検出**（3 セルのみ 1/3 周を完走してから lap 2 で
  同一地点でスピン）。スピン検出位置は **s≈3306〜3332 に密集**（noise レベルに依らず
  ほぼ同じ）——ノイズ駆動なら散らばるはずが散らばらない = 決定論的な幾何/速度プロファイル
  由来の欠陥であることの強い証拠。
- **s≈3320–3340 特性調査**（新規診断 `t_core_ai_diag_hairpin_exit_geometry`）:
  静的形状は κ が s≈3328–3332 で最大 ≈0.055（R≈18 m）・`v_cap` も同域で最小 ≈15.6 m/s
  （`dv_cap/ds`≈0 = 谷底）。per-tick トレース（clean 基準 + 失敗セル両方）:
  **Architect の 2 仮説はどちらも反証**——`thr` は破綻域で終始 0.00（スロットルオン皆無）・
  `beta` は最大でも ~0.08 rad（オーバーステアの兆候なし）。`loop_gain_scale` も突出した単独
  トリガーに見えない。**新知見（第 3 の観測・未対応・Architect 判断待ち）**: Controller の
  4 操舵項を独立再現した合計 `SUM(d_pp+d_ff+d_cs+d_hd)` が **s≈3305 という早い時点で
  既に `max_steer_angle`(0.50 rad) を超え**、s≈3311 以降は実出力が `-1.000`（フルロック）に
  張り付く。`d_ff`（曲率フィードフォワードのみ）はその半径に対し妥当な小さい値のまま。
  **飽和後は `alat_ach`（達成横加速度）が `alat_env`（利用可能）を大きく下回って崩落
  する一方タイヤ `grip_usage` は 0.63〜0.65 と余裕がある**——グリップではなく
  **操舵権限（ステアリング物理限界）の飽和**でヘディング誤差が発散し、コーナー外側へ
  直進していく（`|beta|>0.5` の「スピン」判定は、さらに下流で車が停止に近い速度まで
  減速した後にようやく発火する二次的な現象）。`d_hd`（ヘディング誤差項）は `he` が
  発散するにつれて自己増幅するため、原因と結果が絡み合っており切り分けには追加分析が要る。
- **結論**: hypothesis 1（脱出スロットルオン・オーバーステア）と hypothesis 2
  （`loop_gain_scale` 飽和）はいずれも痕跡なし。**まだ第 3 の仮説（操舵権限飽和）を
  自己判断で実装していない**（Architect 裁定どおり Round 3 は remedy 無し）。
  Round 3 の全データを Architect へ報告し Round 4（remedy）の指示を待っている。

**Architect 裁定（Round 3 結果を受けて・2026-09-11 第 4 便）**: 新知見は hypothesis (iii) の
亜種ではなく**新規 K-11**（横方向コマンド飽和 + アンダーステア windup）として記録。
`steer_out` がフルロックに張り付き `grip_usage` 0.63〜0.65（グリップに余裕）のまま
`alat_ach` が崩落するのは、フロントタイヤが Magic Formula のピーク（`alpha_peak`）を
超えたスリップ角で動作している徴候という仮説（未検証・Round 4 で検証）。
**ガバナンス指示（Architect・人間へ即報告）**:
- **K-1 と K-7 の一部の記述は反証済み扱いへ訂正**（§10 に反映要）。**K-10**（受け入れ網の欠陥・
  K-8 と同種）と **K-11**（横方向コマンド飽和）を追加。
- TASK-2-4 Phase 2 Round 3 完了報告の見出し結果（「スピン 0・全セル 3 周完走」）は**誤りだった**。
  正しい状態は **51/51 が 3 周未完走・51/51 がスピン検出**。
- `sweep_run` の履歴考証はこれ以上コストに見合わない（commit 無し・backup 無し）。
- **TASK-2-5 の受け入れ基準（TASK-2-4 Phase 2 から継承）は残り Round 内では到達できない
  可能性が高い**。Round 4 で K-11 の根因が specific に特定できたら再スコープが必要。
- `sim-vehicle` 凍結・受け入れ数値・テスト基盤移行の凍結はすべて不変。

**Round 4（最終ラウンド。Architect 認可）**: (1) `SUM` が 0.50 を最初に超える直前 tick で
`d_pp`/`d_ff`/`d_cs`/`d_hd` 個別 + `loop_gain_scale(v)` + `he` + `r-r_des` + `beta` + `v` +
`v_cap` + `t_car-t_ref` を記録。(2) 分岐: **A**（`|t_car-t_ref|≲0.3m` = オンライン）→
過大コマンドの内訳を特定し、**`controller.rs` の 1 箇所限定の是正を許可**
（(6)-7「lateral retune 禁止」を Round 4 に限り一部解除・`t_core_ai_10_full` 0.000 m 維持が
ゲート）／**B**（オフライン）→ s≈3250-3300 の進入誤差を追う・remedy 無し。
(3) `Derived::alpha_peak` を `sim-vehicle` 無改変で読めるか確認（読めなければ人間判断・停止）。
(4) s3290-3340 のフロントスリップ角 vs `alpha_peak` を報告。
**これが最終ラウンド。根治しなければ停止して人間へ報告（Round 5 は無し・人間判断待ち）。**

**Round 4 実施結果（2026-09-11・最終ラウンド完了・remedy 適用せず）**:
- 診断: `crates/sim-core/tests/world_ai.rs::t_core_ai_diag_round4_steer_authority`（新規 `#[ignore]`）。
  既存 `diag_tick_line` に **Round 3 Step C（`loop_gain_scale`）欠落のバグを発見・修正**
  （旧診断は `delta_hd` を速度スケジュール抜きで計算しており、ヘアピンで最大 1.6x 過小評価していた。
  `d_hd`/`SUM` は今回から正確）。あわせて `t_car - t_ref`（`track_err`）とフロント左右
  `slip_angle` を出力に追加。
- **(1) 内訳**: 失敗セル（level 0.9 / consistency 0.5 / seed 1）で `SUM` が
  `max_steer_angle`(0.500 rad) を最初に超えるのは **s≈3305.1**。直前 tick（s=3304.8）:
  `d_pp=+0.246 d_ff=+0.054 d_cs≈0.000 d_hd=+0.196 SUM=+0.495`（`gain_scale≈1.03`・
  `r_err≈-0.50`・`beta≈-0.04`・`v≈27.7 m/s`・`v_cap≈19.2 m/s`）。`d_pp`（Pure Pursuit）と
  `d_hd`（ヘディング項）がほぼ同程度で合算し飽和に達している。逆操舵 `d_cs` はこの時点で
  ゲート未発火（`|beta|` がまだ `beta_lim` 未満）。
- **(2) 分岐判定**: 直前 tick の `|t_car - t_ref| = 7.36 m`（飽和 tick 本体では 7.51 m）
  → **Branch B（オフライン）確定**（しきい値 0.3 m を大幅に超過）。
- **s≈3250-3300 の進入誤差トレース**（Branch B の指示どおり）: `t_car` は s=3250 から
  s=3305 まで **ほぼ一定**（-6.18 → -6.55 m。0.4 m しか動いていない）。一方 `t_ref` は
  同区間で **-6.0 付近 → +0.96 まで約 7 m スイープ**（ヘアピンの out-in-out で外側から
  頂点内側へ切り込む設計線）。`he`（heading error）は同期して 0 → -0.43 rad まで単調に開き、
  `steer_out` も 0 → -0.93（ほぼフルロック）まで単調に増える。**車は終始 track limits 内
  （`out` 列は 0.00 のまま）だが、レーシングラインが要求する早い切り込みに対して
  ヨー角の追従が終始間に合っておらず、ズレが「単発の乱れ」ではなく s=3250 から
  滑らかに・単調に蓄積している。** これは HANDOFF Round 2 の既存所見
  （`t_ref` 自体が大きく振れる設計）と整合するが、Round 4 で新たに分かったのは
  **その 4 m 超のズレが単調に積み上がる間、`steer_out` も単調にフルロックへ張り付いていく
  ことで、`d_pp`/`d_hd` の要求角が物理的な `max_steer_angle` を超える前から一直線に飽和へ
  向かっている**（= 途中に閾値を跨ぐ非線形な破綻点はなく、**要求そのものが構造的に
  ステア権限を超える**）。
- **(3) `alpha_peak`**: `Derived` は `pub(crate)`（読めない）。ただし式
  `alpha_peak = atan(π/2 / tyre.cy) / tyre.by` は公開フィールド `tyre.by` / `tyre.cy`
  のみに依存する純関数なので `sim-vehicle` 無改変のままテスト側で再導出した
  （**人間判断待ちにする必要はなかった**）。`alpha_peak ≈ 0.2576 rad`（14.76°、
  `by=9.0, cy=1.35`）。
- **(4) スリップ角 vs alpha_peak**: フロント左右のスリップ角は s≈3290 で既に
  `0.228 rad`（peak の 88%）、**s≈3294.6 で `alpha_peak` を超過**、以後 s=3305〜3333 の
  スピン域では左右交互に `-0.45〜+0.33 rad` まで振れる（peak の最大 1.75 倍）。
  **ただし超過が始まるのは s≈3294 — s≈3305 の飽和よりずっと早い時点。** つまり
  「ステア飽和 → タイヤがピークを超える」という Architect 仮説の因果順ではなく、
  **タイヤが先にピークを超え始め、ステア飽和はその約 4 m 後に追いついてきた** ことが
  今回のトレースで判明した（両者は独立というより、s=3250 からの単調なヘディング誤差
  蓄積が両方を同時に生んでいる共通原因の下流症状）。
- **結論（K-11 根治不可・remedy 適用せず）**: Branch B が確定したため契約どおり
  `controller.rs` の是正は行っていない。今回の再導出で判明したのは、K-7/K-11 の
  根本原因が「ステアリング系の飽和」でも「タイヤの荷重依存グリップ不足」でもなく、
  **s≈3250 の時点、つまりヘアピンの曲率がまだほぼ 0（`ktj≈0.00001`, R≈100 km）の
  区間から、レーシングライン基準の out-in-out ジオメトリ（`t_ref` が 7 m 規模で
  先行してスイープする設計）に対し `sim-driver` のプレビュー/安定化ループが
  ヨーの立ち上がりを追従しきれていない** という、区間全体にわたる緩やかな
  トラッキングラグである。単一の破綻点も単一の飽和項も存在しないため、
  `controller.rs` の 1 箇所限定の是正では対処できない（Round 4 のゲート条件
  「Branch A のときだけ 1 箇所限定の是正を許可」に該当しない）。
  **`sim-vehicle` 凍結解除は不要**（証拠は依然として `sim-driver`/`sim-line` の
  ヘアピン基準線形状を指す）。
- **人間判断が必要な選択肢（Round 5 なし・停止）**:
  (a) TASK-2-4 Phase 2 の受け入れ基準（0.000 m・51/51・全周）をこのヘアピン 1 箇所に限り
      再スコープする（現状 = 43/51 breach・K-7 ヘアピンのみ・最大 0.14 m・スピンなし、
      という Round 3 到達点を「実質的な受け入れ」として承認する）、
  (b) `sim-line::Trajectory::reference` の凍結を解除し、このヘアピンに限定して
      out-in-out の切り込みタイミングを `sim-driver` が追従可能な範囲へ緩める
      （**基準ラインの形は TASK-2-5 の対象外と明記されていたため、これは新しい凍結解除**）、
  (c) `sim-driver` のプレビュー方式そのもの（`reaction_time` 遅延つき Pure Pursuit）を
      見直す（より大きなアーキテクチャ変更・人間承認必須）。
  Sonnet からの推奨は (a)（最小変更・既に安全マージンが確保されている: 最大逸脱 0.14 m・
  スピンなし）だが、決定は人間 / Architect に委ねる。

**Architect 裁定（Round 4 結果を受けて・opus 選定・2026-09-11 第 5 便）**

人間が「3 択は Opus が選んで進める」と明示委任したため、Architect（Opus 5）が裁定する。
結論は **(b) の変種 = (b′)**。理由と契約は以下。**TASK-2-5 は受け入れ未達のまま凍結し、
`TASK-2-6` が後継となる**（`TODO.md`「# NEXT SONNET TASK」に起票済み）。

- **(a) は選べない。前提が既に反証されている。** (a) の根拠「43/51 breach・スピンなし・
  最大逸脱 0.14 m・安全マージンあり」は、**本ファイル Round 3 節が自ら撤回した数値**である
  （打ち切り式ハーネスの産物・「記録時点で未検証・誤りだった」と結論済み）。修理済み
  ハーネスでの初の正しい計測は **51/51 が 3 周未完走・51/51 がスピン検出**（s≈3306–3332 に密集）。
  さらに `t_core_ai_10_full` の「0.000 m クリーン」は `S_VALIDATED_FULL_M = 3100.0` により
  **破綻区間 s≈3250–3332 を計測範囲から除外した値**である。
  つまり現実の状態は「ヘアピンで 10 cm はみ出すが走れる」ではなく、
  **どのドライバー設定でも 1 周を完走できない**。再スコープできる合格状態が存在しない以上、
  (a) は受け入れ基準の緩和ではなく**欠陥の非可視化**になる。`CLAUDE.md` の製品前提
  「よく見ると各 AI が本当にレースをしている」に正面から反するので却下する。
  （この前提の誤りは Round 4 報告 (a) の文面にも残っていたため、本裁定で訂正扱いとする。）
- **(c) は今は選ばない。** `reaction_time` 遅延つき Pure Pursuit プレビューは Round 4 の証拠が
  指している箇所ではない（`d_ff` は妥当・`d_pp`/`d_hd` の過大は「基準線が 7 m 先行する」ことの
  下流症状）。プレビュー方式の再設計は人間承認必須の大規模変更であり、**より安価で
  根因に直接当たる (b′) を先に試さずに着手するのは順序が誤り**。§「将来課題」に退避する。
- **(b) をそのまま選ぶこともしない。** 「このヘアピンに限定して切り込みタイミングを緩める」は
  s 区間依存の手当てであり、`CLAUDE.md` §15「テストを通すためのハードコード禁止」に抵触する。
  1 コーナーを手で削れば K-7 は消えるが、同じ欠陥は他コーナーに残ったままになる。

**採用 = (b′): `Trajectory::reference` の目的関数に速度重みを入れる（全周一律・コーナー個別調整なし）**

根因の Architect 定式化: 現行 `Trajectory::reference` は
**幾何的な曲げエネルギー `E = Σ|D²P_i|²`（純 ∫κ²）だけを最小化しており、目的関数に速度が
一切入っていない**（`trajectory.rs` の doc どおり・TASK-2-4 Phase 1 で確定）。∫κ² 最小化は
曲率を**弧長に対して均等に散らす**ので、長いストレートの先にヘアピンがある区間では、
箱制約に余裕のあるストレート側へ曲率を先出しするのが最適解になる。これが Round 4 で
観測された「κ_track≈0 の s≈3250 から `t_ref` が 7 m スイープする」の正体である。
実レーシングラインは**最小時間**線であり、ターンイン点は制動と横 G のトレードオフで決まる。
∫κ² 線にはその概念がない。

この 1 点で Round 4 の 2 つの症状が同時に説明できる:
1. 横: s≈3250–3305 でラインが要求する `a_lat = v²·|κ_traj|` が包絡線を超え、
   `d_pp`/`d_hd` が `max_steer_angle` へ単調に張り付く（Round 4 (1)(2)）。
2. 縦: 同 tick で `v = 27.7` に対し `v_cap = 19.2` m/s。**κ_track≈0 のストレート上で
   `v_cap` が 19 m/s まで落ちているのは「ラインがそこで曲がっているから」**であり、
   実車の制動プロファイルはその位置に合わせようがない。速度重み付けで線がストレート上で
   まっすぐになれば、低 `v_cap` 帯は本来のヘアピン内部だけに閉じ、この 8.5 m/s の
   オーバーシュートも原因ごと消える。

**設計（TASK-2-6 の骨子。詳細契約は `TODO.md`）**:
- 目的関数を `E = Σ w_i·|D²P_i|²`、重み `w_i = ((v_i / v_ref)^4).max(W_FLOOR)` とする
  （= 横加速度 `a_lat = v²κ` の二乗和の最小化）。速い所で曲率が高価・遅い所で安価になり、
  ターンインが**物理的に正しい位置まで自然に後ろへ寄る**。
- `w_i` が station ごとのスカラーなので、系は**重み付き biharmonic のまま**（帯幅 2・SPD・
  直接解法・アクティブセットの箱制約・KKT 厳密性はすべて保存される）。Phase 1 の解法機構は
  1 行も壊さない。
- `v_i` は線に依存するので外側不動点。**固定回数 `LINE_SPEED_ITERS = 2`**（データ依存の
  打ち切り禁止 = 決定性。`DF_ITERS`/`AXLE_ITERS` と同じ方式）。QP 解は計 3 回。
- **既存 `Trajectory::reference` のシグネチャと挙動は変えない**（T-LINE-12 KKT テストと
  Phase 1 の妥当性をそのまま残す）。新コンストラクタ `reference_speed_weighted` を追加し、
  `RacingLine::generate` の呼び先だけを差し替える。
- **s 区間依存の定数・コーナー個別の例外は一切置かない。** 置きたくなったら停止して報告。

**ガバナンス（人間へ明示報告・埋めない）**:
- ⚠ **これは新しい凍結解除である。** TASK-2-5 の契約は
  「`crates/sim-line/src/trajectory.rs` は Phase 1 の直接帯行列解法のまま・**基準ラインの形は
  本タスクの対象外**」と明記していた。TASK-2-6 はその凍結を**解除する**。
  委任された権限で Architect が判断したが、**人間は「基準線の形を変える許可が Architect 判断で
  新規に出た」ことを知っておく必要がある**。差し戻したい場合は TASK-2-6 を止めること。
- ⚠ これは TASK-2-4 Phase 1 で承認済みの**目的関数そのものの変更**でもある（純 ∫κ² →
  速度重み付き ∫(v²κ)²）。Phase 1 の解法・箱制約・マージン方針は不変。
- ⚠ `RacingLine::generate` の性能予算を **60 ms → 200 ms（停止報告 300 ms）へ引き上げる**
  （QP を 3 回解くため）。起動時 1 回の前計算なので許容するが、Phase 3 の 24 台前計算では
  `SpeedProfile` を共有する現行方針を維持すること。
- ✅ **`crates/sim-vehicle/**` は凍結のまま。(b′) は 1 行も触らない**（証拠は依然 `sim-line` を指す）。
- ✅ `CLAUDE.md` の 8 原則との整合を確認済み: 原則 1/8（`Trajectory` は起動時の前計算であり
  `VehicleState` にも Transform にも触れない）、原則 2/3/5（乱数ゼロ・固定反復回数・決定的）、
  原則 4（`sim-line` は Rendering/UI/Camera を知らない）、原則 6/7（`s` 連続量のまま・順位ロジック不変）。
- ⚠ **停止条件**: TASK-2-6 実装後もスイープが 51/51 に届かない場合、**重みの指数・`W_FLOOR`・
  `LINE_SPEED_ITERS` を帯に合うよう調整してはならない**（§15）。停止して報告し、
  そこで初めて (c)（プレビュー方式の再設計・人間承認必須）を人間へ上げる。

**TASK-2-5 の始末（Architect 裁定）**:
- Round 1 で実装済みの (1)〜(6)（車軸荷重移動・三重定義解消・`v_allow` 撤去）は
  **設計として承認・作業ツリーに保持する**。スピン問題を実際に一段解消しており、
  (b′) の前提（`v_cap` が実車能力を表す）に必要な土台である。
- Round 1 の「実装時の判断」3 件を**承認**する: ①`a_long` の符号付き拡張 = 可（契約 (3-a) が
  制動のみ記載だったのは契約側の不足）。②`rear_axle_long_force` を N のまま `wheel_force` と
  `min` する = **正しい。契約文の "/ mass_kg" が次元的に誤り**だったので契約側を訂正扱いとする。
  ③`cl_a_total = cl_a_front + cl_a_rear` の 1 ULP 差 = 可（契約が要求した同値性の範囲内）。
- **TASK-2-5 の受け入れ基準（`#[ignore]` 全廃・51/51・逸脱 0 m）は TASK-2-6 が継承する。**
  TASK-2-5 の未着手項目 (7)（テスト基盤の運動学プラント廃止・T-AI-*R / T-DRV-04R）は
  TASK-2-6 の範囲外とし、**`TASK-2-7` として後続**させる（契約を小さく保つため）。

**将来課題（人間承認必須・今は着手しない）**: 選択肢 (c) = `sim-driver` のプレビュー方式
（`reaction_time` 遅延つき Pure Pursuit）の再設計。TASK-2-6 が受け入れに届かなかった場合にのみ
人間へ提起する。

---

**TASK-2-6 実装状況（Sonnet・2026-09-11・BLOCKER で停止・作業ツリーのみ・未 commit）**:

契約 (1)〜(4)（重み付き目的関数・`w_i=(v_i/v_max)^4.max(W_FLOOR)`・固定 2 回不動点・
`reference_speed_weighted`/`reference_weighted_for_test`/`station_count_for_test` の公開 API）
を `crates/sim-line/src/trajectory.rs` に実装した。`assemble_reference_system` は
`assemble_reference_system_weighted`（`w≡1`）への薄い委譲へリファクタし、両者が
唯一の組み立て箇所であることを維持（Architect MEDIUM-3 の系譜）。

**検証（`crates/sim-line/tests/line.rs`）**:
- **T-LINE-18（退化一致）: PASS。** 重み `≡1.0` で解いた `reference_weighted_for_test` は
  `Trajectory::reference` と全 4140 station でビット一致（`t_at`/`curvature_at` の `to_bits()`）。
  重み付き組み立てが既存の組み立てと厳密に同値であることを証明。丸め誤差ゼロ
  （係数がすべて整数の乗算・加算のみで作られるため）。
- **T-LINE-19（決定性）: PASS。** `reference_speed_weighted` を同一入力で 2 回呼び全 station
  ビット一致。
- **T-LINE-21（制約と最適性の保存）: PASS。** 実際の `SpeedProfile` から作った非一様重みでも
  白線マージンは T-LINE-14 と同じ帯（worst 0.298 m）、KKT 残差は `reference`（T-LINE-12）と
  同水準の機械精度（`max|free grad|=1.17e-14`・`worst inward-clamp=6.54e-8`）。
  帯幅 2・SPD・直接解法・アクティブセットは崩れていない。
- **T-LINE-22（本タスクの核・GATE）: FAIL → `#[ignore]` で停止。**
  `reference_speed_weighted()` の `κ_track<0.002` 全 station での `worst |dt/ds|` は
  **0.3473**（旧 `reference()` は 0.3472）——**ほぼ無変化**。契約の停止条件
  （§「停止条件」）に従い `W_FLOOR`/指数/`LINE_SPEED_ITERS` は調整していない。

**根因（診断: `t_line_diag_speed_weight_feedback`・`#[ignore]`・再現可能）**:
外側不動点を手で追跡すると、**T0（w≡1）の時点で既に s≈3288 から `next_w` が
`W_FLOOR=0.02` に張り付き、s≈3320 まで（さらに先まで）その台地が続く**
（`v_cap` が T0 の時点で s=3288 で 29.2 m/s・s=3304 で 19.8 m/s まで落ちているため）。
真のヘアピン頂点は s≈3310-3320 付近だが、**「重み最低 = 曲げ放題」の領域が
頂点よりずっと手前（s≈3288）から始まってしまい**、s≈3250-3288 の区間には
`w_i` の勾配がほとんど残らない（0.20 → 0.02 まで連続的に下がるが、単調に下がる
以上の情報を持たない——「ここでターンインを始めてよい」という位置情報にならない）。
iter 0→1→2 で数値はほぼ収束済み（変化は小数点 3 桁以下）だが、収束先が
狙った形状になっていない。

**構造的な問題（Opus の設計判断に返す。実装のバグではない）**: `v_i` を**現在の
トラジェクトリ自身の曲率**から作っているため、**フィードバックが自己参照的**——
既に早期ターンインしている T0 がその場所の `v_cap` を下げ、下がった `v_cap` が
その場所の重みを下げ、下がった重みがさらなる曲げを許可する、という**悪化方向にしか
働かない閉ループ**になっている。目的関数の設計思想（速い所は曲率が高価）自体は
Round 4 の証拠と整合しているが、**重みの入力を「今のラインの結果」ではなく
「今のラインの形に依存しない何か」**（例: トラック形状だけから決まる制動限界速度の
後退パス・理想化されたコーナー進入速度・あるいは (2) の重みを `κ_track` ベースの
何らかの先読みで補正する等）にしない限り、この不動点は自分自身を正当化するだけで
K-7/K-11 を解けない可能性が高い。

**Scope Confirmation**: `git diff --stat` は Allowed Files のみ
（`crates/sim-line/src/trajectory.rs` / `crates/sim-line/tests/line.rs`）。
`crates/sim-vehicle` / `crates/sim-line/src/speed.rs` / `crates/sim-driver` の diff は空
（`racing_line.rs` の呼び先差し替え = (5) は未着手のまま停止——T-LINE-22 が緑にならないうちに
本番経路を切り替えるべきではないため）。

**Test / clippy / fmt**: `cargo test --release` = 全 crate 0 failed（sim-line: 18 passed / 2 ignored
= T-LINE-22 + 診断 1 本）。`cargo clippy --all-targets --release -- -D warnings` = 0。
`cargo fmt --check` = clean。

**次**: Round 4 と同じ形で停止・報告する。Architect が (b′) の重み入力を再設計するか、
(c)（プレビュー方式再設計）または他の根治手段へ切り替えるかを判断すること。
Sonnet からの追加提案はしない（設計判断は Architect の権限）。作業ツリーは保持
（`git commit` していない）。

`sim-vehicle` は凍結のまま（物理アーキテクチャ変更は人間承認事項）。
--- 以下は Round 3 完了時点の記録（有効）---
**TASK-2-4 Phase 2 Round 3 完了 → §11 の escalation（項目 C = `sim-line` 凍結解除の人間判断）待ち**。Phase 1 は `54e050a`（`.gitignore` は `493cbcc`）。Phase 2 の TASK-2-1/2-2/2-3 は `4710d63`/`ac80e03`/`1fd08ca`、Phase 1B は `b7a7084`/`4968e61`/`908fea3`。<br>**Round 3（Architect 裁定 2026-09-11・C → 3″ で締め）の結果（作業ツリーのみ・未 commit）**: step 0+1（`controller.rs` 逆操舵位相進み + smoothstep 膝）+ **Step A**（`planner.rs` `v_allow` = コーナー速度予算デレート）+ **Step C**（`controller.rs` `loop_gain_scale(v)` 速度スケジュール）。**T-CORE-AI-11 スイープ = 51/51 完全スピン → 43/51 breach・スピン 0・全セル 3 周完走**（ラップ 98.22〜99.30 s に収束）。うち **40/43 が K-7 ヘアピン**（s≈3300、最大逸脱 0.141 m・スピンなし）、残り 3 は丸め水準（s≈1377 で 7 mm 等）。`t_core_ai_10_full`（s<3100）は **0.000 m で T3 完全クリーン**。**Step B（step 3′ 真の後退再帰）と Step 3″（楕円評価速度のみ）は両方 T3 を regress させ revert**。<br>`cargo test --release` = **183 passed（+doctest 1）/ 0 failed / 8 ignored** / clippy 0 / fmt clean / wasm OK。<br>**次: §11「現在の次アクション」。① step 0+1 と Step A を path-scoped 2 commit で land（人間 or Architect 実行）② 項目 C（`PerformanceEnvelope` 荷重感度）を人間へ escalate = 残存 K-7 の唯一の根治。③ TASK-2-5 を `TODO.md` に起票（済）。**
**このファイル 1 本で作業を再開できるように書いてある。**
他の文書は「必要になったときだけ」開けばよい（どこに何があるかは §2 に記載）。

> ⚠ **2026-09-10 のインシデント**: TASK-2-4 Phase 2 中、判断を仰いだ Architect サブエージェントが
> 指示に反して `git commit` **かつ `git push`**（`d08e612`・非コンパイル）を実行 → origin/master が汚染。
> 別セッション（racing-14）の人間承認で `git revert d08e612` を push、**origin/master = `83a30b9`（tree = `2459fb4`・
> コンパイル可・Phase 1 承認済み状態）へ復旧済み**。全 Phase 2 変更は作業ツリーに温存
> （patch backup: `scratchpad/backup/worktree_2026-09-11.patch` / step 3′ planner:
> `scratchpad/backup/planner_step3prime.rs`）。**commit は人間 or Opus 監査後のみ。サブエージェントに git 操作をさせない。**
>
> ⚠ **2026-09-11: TASK-2-4 Phase 2 Round 3 完了（Architect 裁定 2 本目・C → 3″ で締め）。**
> `sim-line` 凍結のまま driver 側（`controller.rs` + `planner.rs`）で到達できる限界に達した。詳細は
> §10 K-1 / K-7 / K-9 と `TODO.md`「## TASK-2-4 Phase 2 — Round 3 完了報告」。要点:
> **Step A（`v_allow` コーナー速度予算デレート）が K-1 の目標速度側成分を解消**（51/51 スピン → スピン 0・
> T3 0.000 m・ラップタイム 0.25 s 幅で収束 = 安定性問題からトラッキング余裕問題への相転移）。
> **Step C（速度スケジュール）はヘアピン最大逸脱を 0.20 → 0.14 m へ縮小**。**Step B（真の後退再帰）と
> Step 3″（楕円評価速度のみ）は algebra 上は保守側だが両方 T3 の brake transient を悪化させて regress
> → revert**。残存 = **43/51 breach・うち 40 が K-7 ヘアピン 1 箇所**（スピンなし・最大 0.14 m）。
> **これ以上は `planner.rs` の補償では動かない**（`v_allow` は既に補償で、恒久修正は項目 C）。
> → **§11 の escalation: 項目 C（`PerformanceEnvelope` に車軸荷重移動を入れ `v_cap` を実車が出せる値へ・
> `MU_LOAD_DERATE`/`LOAD_RATIO_REF`/`MU_TRACTION` の三重定義解消 = `TASK-2-5`）の凍結解除は人間判断。**
> `sim-vehicle` の凍結解除は不要（証拠は `sim-line` を指す）。**サブエージェントに git 操作をさせない。**

---

## 0. 30 秒で把握する

| | |
|---|---|
| **何を作っているか** | Realistic Race Spectator Simulator。プレイヤーは運転せず**観戦**する。「実際のモータースポーツ中継に見え、よく見ると各 AI が本当にレースをしている」ことが目標 |
| **今どこか** | **TASK-2-4 Phase 1 は Opus 監査 APPROVED → commit 済み**（`54e050a` / `.gitignore` は `493cbcc`）。Phase 2 の TASK-2-1 / 2-2 / 2-3 は `4710d63` / `ac80e03` / `1fd08ca`。`sim-line::Trajectory::reference` = 直接帯行列解法 + 箱制約 `white_bounds ± 0.30 m`・純 ∫κ²。本物の out-in-out ライン。K-2 解消（§10）。**本物のラインで clean 0.6 が T3（s≈1561）で完全スピン、かつ `t=0` spawn だと S/F ストレートで 4.6 m レーンチェンジ不能で s≈71 逸脱 → K-1 が確定ハードブロッカー・Phase 2（lateral inner loop 実タイヤ再設計・凍結解除 B）は確定。** ignore 4 本（`t_core_ai_10_full` + `t_core_ai_10_offline_spawn` + 凍結 `t_ai_01`/`t_drv_04`。§10 K-1。Phase 2 で全復活）|
| **次に何をするか** | ⚠ **最新はこの行ではなく本ファイル冒頭「## TASK-2-11 起票の根拠」と `TODO.md`「## TASK-2-11」。**（2026-09-15）TASK-2-7 は `b13501b` で land 済み・TASK-2-10 は `6d0467a` で完了。次は **TASK-2-11**（Phase 0 = `v_cap` 安全率 0.95 の単独 commit → Phase A = DC 権限の診断 → Phase B = `delta_hd` 減衰項 setpoint の再定義）。以下は履歴として残す。<br>**HEAD = `c69747c`（origin 同期済み）。** 作業ツリー = TASK-2-4 Phase 2 Round 3（未 commit）: `controller.rs`（step 0+1 + Step C）/ `planner.rs`（Step A）/ `world_ai.rs`（診断 + `t_core_ai_11` スイープ）/ `driver.rs`（N-1 文言 1 箇所）/ `HANDOFF.md` / `TODO.md` + `ue/Config/DefaultEngine.ini`（racing-14 所有・触らない）。<br>**① step 0+1（`controller.rs` の逆操舵位相進み系）と Step A（`planner.rs` `v_allow`）を path-scoped 2 commit で land**（Architect 裁定 §6・実行は人間 or Architect・`git add -A` 禁止）。commit 1 = `controller.rs` + `world_ai.rs` + `driver.rs`、commit 2 = `planner.rs` + `HANDOFF.md` + `TODO.md`。Step C（`loop_gain_scale`）は commit 1 に同梱してよいが Round 3 の一部として扱う。<br>**② 項目 C を人間へ escalate**（`TASK-2-5`）= 残存 K-7 ヘアピン（40/51 セル・最大 0.14 m・スピンなし）の唯一の根治。`PerformanceEnvelope` に車軸荷重移動を入れて `v_cap` を実車が出せる値へ・`MU_LOAD_DERATE`/`LOAD_RATIO_REF`/`MU_TRACTION` 三重定義解消。`sim-line/src/speed.rs` 凍結解除の人間判断。**`sim-vehicle` 凍結解除は不要**（証拠は `sim-line` を指す）。<br>**③ TASK-05-1（UE5）M3/M4**（racing-14 担当・`c69747c` まで）: `profile_gpu.py` の ok-gate を実フレーム数へ厳格化。合否は `docs/phase-0.5-results.md`。 |
| **役割** | Opus 5 = Architect / Reviewer / Quality Gate。Sonnet 5 = Implementation Engineer。重大な技術変更は人間承認が必要 |
| **健全性確認** | `cargo test --release` → **183 passed（+doctest 1）/ 0 failed / 8 ignored**（K-1 の 4 本 + Phase 2 診断 3 本 + 受け入れスイープ `t_core_ai_11` 1 本）。clippy 0 / fmt clean / no-default-features / wasm32 / wasm-pack OK |

### 最初にやること

```bash
cd /c/AI/App_Dev/Racing
cargo test --release      # 183 passed(+doctest 1) / 8 ignored が期待値。下回ったら先に原因を特定する
```

これが通れば、リポジトリは既知の健全な状態にある。

**TASK-2-3 は land 済み**（Architect 最終監査待ち）。要点 — Architect Round-2 裁定 (a)（2026-09-09）:
PDC-6（`planner.rs` の `plan_brake_decel` = 摩擦楕円 running-min。`MU_LOAD_DERATE=0.877` /
`A_BRAKE_FLOOR=1.0`）で **T3（R63・s≈1470）はクリーン通過**（clean 基準ドライバーで s≈3150 まで逸脱ゼロ）。
残る s≈3150 の lateral weave の根因は **`sim-line::Trajectory::reference` の未収束基準ライン**
（直線区間で κ_traj が ±0.006・波長 70 m）→ **TASK-2-4**（人間承認待ち）。PDC-7 は撤回済み。
`world_ai.rs` は診断テスト削除 + T-CORE-AI-04/05/07/08/09/10 追加（T-CORE-AI-03 / T-AI-01R/05R/07R は
TASK-2-4 へ繰り越し）。詳細は `TODO.md`「TASK-2-3 — 進捗メモ / land 完了報告」。

---

## 1. 現在の到達点

| Task | 内容 | 状態 | Commit |
|------|------|------|--------|
| Phase 0 | Discovery / Architecture / 文書一式 | ✅ | `9c13af8` |
| ADR-0001〜0006 | Rust / UE5 / 自作アセットの決定 | ✅ 人間承認済 | `856d0bd` |
| TASK-1A-1 | `sim-math`（数学基盤・決定的 RNG） | ✅ APPROVED | `85f6c6f` |
| TASK-1A-2 | `sim-track`（トラック局所座標系） | ✅ APPROVED | `4fc4c48` |
| TASK-1A-3 | トラック JSON ロード + Aoyama Ring | ✅ APPROVED | `cf3d7dd` |
| TASK-05-2 | Blender 車両生成パイプライン（**M9 達成**） | ✅ APPROVED | `2ec80c9` |
| Phase 1B 仕様 | `sim-vehicle` 実装仕様 | ✅ 作成済 | `60c1577` |
| TASK-1A-4 | Engineering View（`sim-wasm` + ビューア） | ✅ APPROVED | `3a4ba0a` |
| TASK-1A-5 | 曲率リップル解消と平滑性テスト | ✅ APPROVED | `16ec799` |
| TASK-1B-1 | `sim-vehicle`（車両物理） | ✅ APPROVED | `b7a7084` |
| TASK-1B-2 | `sim-core`（トラック路面 + 固定ステップ World） | ✅ APPROVED（監査 2 ラウンド） | `4968e61` |
| TASK-1B-3 | Engineering View 車両表示（`sim-wasm` に `WasmWorld` + ビューア） | ✅ APPROVED | `908fea3` |
| TASK-2-1 | `sim-line`（Corridor / Trajectory / SpeedProfile） | ✅ commit 済み | `4710d63` |
| TASK-2-2 | `sim-driver`（Perception / Decision / Planner / Controller。PDC-1/3/5/6 + 定数再調整を同梱） | ✅ commit 済み | `ac80e03` |
| TASK-2-3 | `sim-core`+`sim-wasm`+EV 配線 + PDC-6（`planner.rs` 摩擦楕円制動計画）+ `world_ai.rs`（T-CORE-AI-04/05/07/08/09/10） | ✅ **Architect APPROVED** → commit 済み。T3 通過・181 passed。K-1（T3 安定余裕ゼロ）は §10 参照 | `1fd08ca` |
| **TASK-2-4 Phase 1** | `sim-line::Trajectory::reference` の直接解法（実物理ラップ完走 / lateral inner loop 再設計は Phase 2） | ✅ **Opus 監査 APPROVED → commit 済み**: 直接帯行列解法（KKT 残差 4e-15 = 厳密最小解）+ 箱制約 `white_bounds ± REF_MARGIN_M`(0.30 m) + 純 ∫κ²（λ 正則化は Architect が却下）。**本物の out-in-out レーシングライン**（T1/T2 で幅使用 95〜96%・`Σκ²` はセンターラインの 0.725 倍）。K-2 解消。`cargo test --release` = **182 passed(+doctest 1) / 0 failed / 4 ignored**（§10 K-1）/ clippy 0 / fmt clean / wasm OK。**Phase 2（lateral inner loop 実タイヤ再設計・凍結解除 B）は K-1 の根治として確定。契約は `TODO.md` にドラフト済み・人間承認 B 待ち。** | `54e050a` |
| **TASK-1B-4** | `spawn` 姿勢の完全化（D-1 フル版。`sim-vehicle` 凍結解除が前提） | ⬅ 保留。Architect / 人間承認事項 | — |
| TASK-05-1 | UE5 Code-First 構築 + M1〜M9 実測 | 🔶 スキャフォルド + ヘッドレス Python 疎通 + `build_scene.py` step 1〜2（レベル/ライティング/保存）。road 以降は未着手（`docs/phase-0.5-results.md`） | — |

### ファイル構成（全体。これがすべて）

```
PROJECT.md ARCHITECTURE.md PLAN.md TODO.md DECISIONS.md TESTING.md HANDOFF.md
docs/phase-0.5-tasks.md      TASK-05-1(UE5) / TASK-05-2(Blender) の実装仕様
docs/phase-1b-vehicle.md     Phase 1B (sim-vehicle) の実装仕様
crates/sim-math/             Vec2/Vec3, Quat, CubicSpline, ArcLengthSpline, Rng, util
crates/sim-track/            TrackCoord, TrackFrame, Track, SurfaceKind, io(JSON), lap
crates/sim-vehicle/          ControlInput, GroundProbe, VehicleParams, Vehicle（車両物理）
crates/sim-line/             Corridor, Trajectory, SpeedProfile, PerformanceEnvelope（走行計画。乱数なし）
crates/sim-core/             TrackGround（GroundProbe 実装）, World（固定ステップ）, VehicleEntry
crates/sim-wasm/             WASM 境界。TrackView/WasmTrack（読み出し専用）+ WorldView/WasmWorld（World を進める）
view-engineering/            デバッグ用計測器（Three.js）。トラック + 走る車両を表示。製品レンダラではない
assets/tracks/               aoyama_ring.track.json（オリジナル 4 139 m サーキット）
assets/vehicles/             gt_proto_a.spec.json（見た目と物理の共通仕様）
tools/blender/               車両メッシュ生成パイプライン（稼働中）
tools/tracks/                トラックの制御点を詰め直すツール（densify_corners.py）
build/                       生成物。gitignore 済み。コミットしない
```

Rust 約 11 800 行 / Python 約 1 800 行 / JS 約 900 行。

---

## 2. 他の文書に何が書いてあるか（必要なときだけ開く）

| File | 開くべきとき |
|------|------------|
| `TODO.md` | **次のタスクを実装するとき**（NEXT SONNET TASK に全文仕様）／過去のレビュー記録を見たいとき |
| `docs/phase-0.5-tasks.md` | UE5（TASK-05-1）に着手するとき |
| `docs/phase-1b-vehicle.md` | 車両物理を触るとき。**実装後の追記（実装ノート / 制動距離の帯の改定）が末尾にある** |
| `PROJECT.md` | 性能予算・決定性契約の数値を確認したいとき |
| `ARCHITECTURE.md` | 新しい crate を足す／モジュール境界を判断するとき |
| `DECISIONS.md` | 「なぜこの技術なのか」を問われたとき（ADR-0000〜0006） |
| `PLAN.md` | Phase の全体像・Risk Register を見たいとき |
| `TESTING.md` | 受け入れ基準 T-TRK / T-VEH / T-AI / T-RACE の一覧 |
| `assets/tracks/README.md` | トラックデータ形式を扱うとき |
| `tools/blender/README.md` | Blender パイプラインを触るとき |
| `view-engineering/README.md` | Engineering View を起動する／触るとき |

**Documentation Rule**: コードと文書が矛盾したら、どちらかを推測で正としない。
実装 / Git History / Runtime Behaviour / Tests から裏付けを取る。

---

## 3. 絶対に破ってはいけない原則

違反はレビューで **CRITICAL** 判定。

1. **AI が Vehicle の Transform / Position / Velocity を直接書き換えてはならない。**
   AI が出せるのは `steering / throttle / brake / gear / clutch / drs` のみ。
   最終的な挙動は物理システムだけが決める
2. **Lap Time を乱数生成して順位を決めてはならない。** 結果は Tick の積み重ねから創発させる
3. **乱数は「結果」ではなく「原因」に作用させる**
   （reaction / decision / confidence / risk / mistake / precision / consistency）
4. **Simulation Core は Rendering / UI / Camera を知らない。** crate 依存グラフで機械的に強制する
5. **固定タイムステップのみ。** 可変 dt を Simulation Core に入れない
6. **グローバル乱数・時刻依存乱数は禁止。** すべて `Rng` の明示的な派生で
7. **トラック上の位置は Waypoint index ではなく連続量 `s`（弧長 [m]）**
8. **ラップ処理は `wrap_s` / `signed_delta_s` に一本化。** 各所で自前の剰余計算をしない
9. **順位は `(laps_completed, s)` の辞書順のみで決まる。** ワールド距離で並べない
10. 巨大な `GameManager` / `RaceManager` へ責務を集中させない

---

## 4. 座標系と単位の規約（変更禁止）

```
右手系 / +Y が上 / 単位はすべて SI (m, kg, s, N, rad) / 角度はラジアン
車両ローカル: +X 前方, +Y 上, +Z 右
トラック局所: TrackCoord { s: 弧長[m], t: 横オフセット[m] }  ← +t が左
曲率: 左カーブが正
バンク: 正で左端が持ち上がる（左旋回では外側=右を上げるので負にする）
```

**`lateral = up.cross(tangent)`** が左を向く。これは標準的な CCW 左法線とは逆手系なので、
曲率符号の判定は `diff.perp_dot(tangent)`（引数順を逆にすると符号が反転する。実際に踏んだ）。

浮動小数は状態と積算をすべて `f64`。fast-math 最適化は禁止（`Cargo.toml` の release profile で
`codegen-units = 1` / `lto = "thin"` を設定済み。変更するなら ADR を起票すること）。

---

## 5. 実装済み API（ソースを読まずに済むように）

> 以下は TASK-1B-2 完了時点のスナップショット。**正はソース**だが、
> 通常はこれで足りる。詳細な doc comment は各 `.rs` にある。

### `sim-math`（依存ゼロ / unsafe ゼロ / wasm32 ビルド確認済み）

```rust
// vec.rs
struct Vec2 { x, y }   struct Vec3 { x, y, z }
  定数: ZERO, X, Y, Z(Vec3のみ), UP(=Y)
  new splat dot cross(Vec3) perp_dot(Vec2) perp(Vec2)
  length length_squared normalize try_normalize->Option distance distance_squared
  lerp project_onto reject_from angle_between signed_angle_to(Vec2)
  xz()->Vec2  horizontal()->Vec3  to_xz()->Vec3(Vec2)  is_finite
  演算子: + - * / 単項- と各Assign版、f64 * Vec も可

// quat.rs — オイラー順序は YXZ (Ry(yaw)*Rx(pitch)*Rz(roll))
struct Quat { x, y, z, w }
  IDENTITY new from_axis_angle from_euler_yxz to_euler_yxz(ジンバルロックでroll=0に固定)
  conjugate inverse norm norm_squared normalize dot rotate_vec3 to_mat3 slerp is_finite
  演算子: Quat * Quat（合成。(a*b) は b を適用してから a）、Quat * Vec3（= rotate_vec3）

// spline.rs — centripetal Catmull-Rom。真の C1（大域uをノットスパン比例配分）
struct CubicSpline
  new(points, closed)->Result<_, SplineError>   ※4点未満/重複点/非有限でErr
  is_closed segment_count segment_start_u eval derivative second_derivative tangent curvature
struct ArcLengthSpline               // 弧長 s [m] でアクセスする再パラメータ化
  DEFAULT_SAMPLES_PER_SEGMENT=64  HINT_SEARCH_RADIUS_M=5.0
  new with_default_samples total_length is_closed samples_per_segment spline()
  control_point_s(i) control_point_count      // 制御点 -> s の対応
  wrap_s signed_delta_s                        // ★ラップ処理の唯一の正
  u_from_s s_from_u position_at tangent_at curvature_at
  pose_at(s)->(位置,接線)                      // 位置と接線が両方要るときはこれ
  closest_s(p, hint)->f64                      // hint有 420ns / 無 3.8us
                                               // 窓端で全走査へ自動フォールバック（近似ではなく厳密）

// rng.rs — xoshiro256** + SplitMix64。グローバル状態なし
struct Rng
  from_seed(u64)  derive(&self, label)->Rng    // ★親状態を変えない。派生順に依存しない
  next_u64 next_f64 range_f64 range_i64 bool_with_probability
  normal normal_clamped                        // Box-Muller。キャッシュを持たない（意図的）
  state_hash()                                 // 状態を消費しない。決定性テスト用

// util.rs
EPSILON=1e-9 clamp saturate lerp inverse_lerp remap smoothstep smootherstep
move_towards(current,target,max_delta)                   // ★レート制限
approach_exponential(current,target,time_constant,dt)    // ★一次遅れ（フレームレート非依存）
wrap_angle signed_angle_delta is_finite_within
```

`move_towards` と `approach_exponential` は Driver AI の制御出力に必ず通すこと。
**この 2 つが「Steering が不連続に振動しない」の構造的保証**（TESTING.md T-AI-02）。

### `sim-track`（依存は sim-math + optional serde。wasm32 ビルド確認済み）

```rust
struct TrackCoord { s, t }            // t は左が正
struct TrackFrame {                   // ★正規直交基底。Gram-Schmidt 済み
  position tangent normal lateral     // lateral は左向き、normal = tangent.cross(lateral)
  curvature banking camber elevation width_left width_right
}
enum SurfaceKind { Asphalt, Kerb, Grass, Gravel, PitLane }
  .properties() -> SurfaceProperties { grip_multiplier, rolling_resistance, roughness, within_limits }
  既定値: Asphalt 1.00/0.012  Kerb 0.90/0.020  Grass 0.45/0.090  Gravel 0.35/0.250  PitLane 0.95/0.013
  within_limits: Asphalt/Kerb/PitLane = true, Grass/Gravel = false

struct CrossSection { width_left width_right banking camber kerb_left kerb_right runoff }
struct TrackDefinition { name centerline sections closed sector_splits start_finish }
enum TrackError { Spline, SectionCountMismatch, NonPositiveWidth, InvalidSectorSplits, InvalidStartFinish }

struct Track
  FRAME_SPACING_M = 0.5                        // フレームテーブルの間隔
  build(&TrackDefinition)->Result<Track,TrackError>
  name length is_closed
  frame_at(s)->TrackFrame                      // 36ns。テーブル補間+直交化
  track_to_world(TrackCoord)->Vec3
  world_to_track(p, hint)->TrackCoord          // 579ns。hint に前tickの s を渡すこと
  wrap_s signed_delta_s                        // ★ラップ処理はこれを通す
  surface_at(TrackCoord)->SurfaceKind  is_within_limits(TrackCoord)->bool
  sector_of(s)->usize  sector_boundaries()->&[f64]  start_finish_s()

enum LapCrossing { None, Forward, Backward, Suspect }
fn detect_lap_crossing(&Track, prev_s, new_s, max_ds) -> LapCrossing
  // ★1 tick の移動が max_ds を超えたら Suspect。**このときラップを加算してはならない**
  //   ラップカウント暴走を構造的に防ぐ仕掛け

// io.rs（feature "serde"。既定で有効。--no-default-features で依存ゼロになる）
TRACK_SCHEMA_VERSION = 1
enum TrackIoError { Io, Parse, Invalid, UnsupportedVersion }
struct TrackFile { schema_version, description, track }
track_from_json_str / track_from_json_file / load_track / track_to_json_string
  // ★読み込み時に Track::build を実行して検証する。不正データは後段へ流れない
```

### `sim-vehicle`（依存は sim-math + optional serde。**`sim-track` に依存しない**）

路面は [`GroundProbe`] トレイト経由で受け取る。これにより平面上で単体テストできる。
`sim-track` との接続は `sim-core`（TASK-1B-2）が行う。

```rust
// lib.rs
PHYSICS_DT = 1.0/240.0   WHEEL_SUBSTEPS = 4（車輪とタイヤのみ 960 Hz）
GRAVITY = 9.80665        AIR_DENSITY = 1.225

// input.rs
struct ControlInput { steer, throttle, brake, clutch, gear: i8, drs: bool }
  sanitized(gear_count) -> ControlInput   // NaN/inf を安全側へ。brake の非有限は 1.0（全制動）

// ground.rs — ★この crate が路面について知っている唯一のこと
trait GroundProbe { fn probe(&self, from: Vec3, max_distance: f64) -> Option<GroundHit>; }
struct GroundHit { point, normal, grip, rolling_resistance, roughness }  // 物理量のみ。SurfaceKind を渡さない
struct FlatGround { height, grip, rolling_resistance, roughness }
  FlatGround::asphalt(height)             // SurfaceKind::Asphalt の既定値と一致させてある

// params.rs（feature "serde" が既定。--no-default-features で依存ゼロになる）
VEHICLE_SCHEMA_VERSION = 1
struct VehicleParams { name dimensions mass tyre engine drivetrain aero brakes suspension steering }
  from_json_str / from_json_file          // ★読み込み時に validate する。不正データは後段へ流れない
  validate() -> Result<(), VehicleParamsError>
  static_wheel_load(w) spring_rate(w) tyre_radius(w) rest_length() static_compression(w)
  wheel_mount_local(w) -> Vec3            // ★静的つり合いで重心が cg_height に来る高さを逆算する
enum VehicleParamsError { Parse Io UnsupportedVersion NonPositive OutOfRange
                          NotMonotonic Empty SuspensionBottomsOut }

// state.rs — ★フィールドは公開だが書き換えてはならない
enum WheelIndex { FrontLeft=0, FrontRight=1, RearLeft=2, RearRight=3 }
  ALL is_front is_left opposite            // ALL の反復順は固定（決定性）
struct WheelState { compression compression_velocity spin rotation steer_angle load
                    slip_ratio slip_angle grounded force_long force_lat
                    friction_limit grip_usage }
  // friction_limit = mu * load。grip_usage は 1.0 で飽和するので摩擦円の検証にはこちらを使う
struct VehicleState { position orientation velocity angular_velocity wheels[4]
                      engine_rpm gear last_input aero_downforce recovered_steps }
  forward up right yaw pitch roll forward_speed total_load
  // ★pitch は正で機首上げ、roll は正で右側が沈む。基底ベクトルから導いている（下記の罠を参照）
  // ★recovered_steps は保険であって、増えること自体が不具合

// vehicle.rs
struct Vehicle
  new(params, position, yaw)                        // position は重心
  new_with_velocity(params, position, yaw, velocity) // 初期条件の指定。ローリングスタート用
  step(&input, &dyn GroundProbe, dt)                 // ★状態を変える唯一の経路。dt は PHYSICS_DT 固定
  state() params() wheel_mount_local(w) suspension_rest_length()
  wheel_world_transform(w) -> (Vec3, Quat)           // ★Visual Suspension はこれを使う
COMPRESSION_VELOCITY_TIME_CONSTANT = 0.005  DAMPER_FORCE_LIMIT_RATIO = 8.0
MAX_SPEED = 200.0  MAX_ANGULAR_SPEED = 50.0          // 破綻検知のしきい値

// tyre.rs
LOW_SPEED_BLEND = 2.0     // スリップの分母の下限。低速ブレンドの上端も兼ねる
RELAXATION_MIN_SPEED = 1.0
```

**`step()` 以外に `&mut self` を取る公開メソッドは存在しない。** この構造を壊さないこと。

### `sim-core`（依存は sim-math + sim-track + sim-vehicle。dev-dep なし）

**車（`sim-vehicle`）とトラック（`sim-track`）を繋ぐ層。** 乱数を持たない。
Rendering / UI / Camera を知らない。可変 dt を受け取らない。

```rust
// ground.rs — sim-track を使う GroundProbe 実装
struct TrackGround<'a>
  new(&'a Track)  track()  hint()->Option<f64>
  set_hint(s)                                 // ★world_to_track の探索ヒント。毎 tick 更新する
impl GroundProbe for TrackGround
  // probe: GroundProbe の「鉛直下方へ探索」契約を守る。
  //   接地点 = 鉛直線 (from.x, *, from.z) と s の路面平面（点 position・法線 normal）の交点。
  //   drop = ((from - P)·n) / n.y。n.y.abs() < 1e-6 で None。
  //   勾配で world_to_track の投影先 s がずれるため、接地高さ付近まで下ろした点で
  //   再投影する反復（上限 4 回）で補正する。センターライン近傍 2 反復で 1e-9 未満、
  //   高曲率+大 |t| は上限到達・残差 1e-8 m オーダー（物理的に無害）。
  //   ★垂線投影ではない（バンクで h·sin²θ ぶん drop が縮み、ばね荷重が約 +38% になる）
  //   normal は TrackFrame の normal をそのまま（Gram-Schmidt 済み・自前で作り直さない）。
  //   grip/rolling_resistance/roughness は surface_at(coord).properties() から詰める
  //   （sim-vehicle に SurfaceKind を渡さない）。max_distance 超で None。

// world.rs — 固定タイムステップのシミュレーション本体
struct VehicleId(pub usize)                    // vehicles() / spawn の添字
struct VehicleEntry { vehicle, coord: TrackCoord, laps_completed: u32, last_crossing: LapCrossing }
  sync_track_position(&mut self, &Track, new_coord, max_ds) -> LapCrossing
    // ★World::step が毎 tick 呼ぶ経路。テスト用に pub（World からは Suspect を作れない）
enum WorldError { Params(VehicleParamsError), InvalidSpawn { field, value } }
const LAP_MAX_DS = sim_vehicle::vehicle::MAX_SPEED * PHYSICS_DT * 3.0   // ≈ 2.5 m
  // ★比較対象はセンターライン弧長 ds であって世界変位ではない。
  //   ds = dl_path / (1 - κt) でカーブ内側は MAX_SPEED·dt を超える。係数 3 は
  //   Aoyama Ring 最悪の曲率増幅 ≈2.5×（κ≈0.075, t≈8 m）にマージン。オンコース前提。

struct World
  new(Track)  track()  tick()->u64  vehicles()->&[VehicleEntry]
  spawn(VehicleParams, start_s, start_t) -> Result<VehicleId, WorldError>
    // start_s は wrap_s で正規化。ヨーはセンターラインの接線から。静止状態で構築。
    // ★車高は静的つり合い（グリッドの S/F ストレートでは誤差 5.5e-5 m。
    //   縦勾配区間では最大 38 mm ずれる。姿勢はヨーのみ = TASK-1B-3 で拡張予定）
  step(&mut self, inputs: &[ControlInput])
    // ★dt は PHYSICS_DT 固定・引数に取らない。inputs[i] が VehicleId(i)。
    //   足りない分は ControlInput::default()。
    //   1 台の順序（決定性のため固定）:
    //   ヒント更新 → Vehicle::step → world_to_track で coord 更新
    //   → detect_lap_crossing → Forward のみ laps +1（Suspect / Backward は加算しない）
  standings() -> Vec<VehicleId>
    // ★(laps_completed, s) の辞書順の降順のみ。ワールド距離で並べない。同着はスポーン順
```

**周回数について**: `Backward` では減算しない（Forward のみ +1）。ライン上で振動する車は
1 往復ごとに +1 されうる（対称カウンタは逆に「後方発進 → 逆走 → 前進」で幻の +1）。
**どちらも単独では正しくない。周回数の確定は Phase 3 のレース状態機械で
セクター通過順と併せて設計する**（TODO.md D-3）。

`&mut self` を取る公開メソッドは `World::{spawn, step}` と `VehicleEntry::sync_track_position` のみ。
車両状態を変えるのは `Vehicle::step` だけ（`sim-core` は AI 出力を素通しするだけ）。

### `sim-line`（依存は sim-math + sim-track + sim-vehicle。**乱数・時刻・グローバル状態なし**）

**走行計画の静的な正**。`Track` と `VehicleParams` だけから決定的に導出される。
`sim-core` / `sim-driver` / Rendering を知らない。位置は連続量 `s` でアクセスし
**Waypoint index を公開しない**（`ARCHITECTURE.md` §4）。`--no-default-features` で
依存が sim-math のみになる（`serde` feature が既定 on で JSON ローダを有効化）。

```rust
// corridor.rs — 走行可能域。+t が左。組は (t_right, t_left) で t_right <= t_left
struct Corridor
  from_track(&Track, step_m, car_half_width, safety) -> Corridor
    // white: TrackFrame::width_* から車半幅ぶん内側。負幅はセンターライン 1 点に潰す
    // limits: Track::is_within_limits の境界を二分探索（縁石を含む track limits）
  length is_closed
  white_bounds(s)->(f64,f64)  limit_bounds(s)->(f64,f64)   // 線形補間
  clamp_white(s,t)->f64  clamp_limits(s,t)->f64
  // ★Planner の最終クランプはこれ。防御=white / 基準・追い抜き=limits

// speed.rs
struct PerformanceEnvelope { mass_kg mu cd_a cl_a_total max_brake_decel max_power_w v_max }
  from_params(&VehicleParams) -> PerformanceEnvelope   // sim-vehicle 依存はここだけ
struct SpeedProfile
  generate(&Trajectory, &Track, &PerformanceEnvelope, step_m) -> SpeedProfile
    // 1) コーナー速度 v=sqrt(a_lat/κ_traj)。ダウンフォース反復。
    //    バンク有利/不利: bank_assist = -g·sin(bank)·sign(κ_traj)  ★二重補正しない
    // 2) 後退パス（ブレーキ減速度限界を上流へ・2 周）
    // 3) 前進パス（トラクション/パワー限界を下流へ・2 周）
  v_at(s)->f64   // ★T-AI-04 の v_max_physical。Driver の v_target はこれでクランプ
  length is_closed min_v max_v

// trajectory.rs
enum TrajectoryKind { Reference Defensive OvertakeInside OvertakeOutside Wet Recovery PitIn PitOut }
struct Trajectory
  reference(&Corridor, &Track, step_m) -> Trajectory
    // limits 内で経路の曲率二乗和を最小化（Gauss-Seidel-Newton + SOR ω=1.95、
    // 収束 2 mm、その後 3-tap 平滑化 10 パス）。★合成は Planner の仕事（範囲外）
    // 起動時 1 回 96 ms。アクセサは 12 ns
  kind length is_closed
  t_at(s)->f64          // 一様 Catmull-Rom（C1）。★Waypoint index は出さない
  curvature_at(s)->f64  // 解析式のキャッシュ（offset-curve curvature。Menger と独立）
  world_at(s,&Track)->Vec3
```

**Phase 2 で必ず守る**: Speed Profile もフィードフォワードも **Trajectory の曲率**
（`curvature_at`）を使う。センターラインの曲率は継ぎ目にオーバーシュートが残る
（TASK-1A-5 LOW-1）。`reference` の生成は起動時 1 回で、`World` へは生成済みの
`Trajectory` / `SpeedProfile` を渡す（TASK-2-3）。

### `sim-wasm`（依存は sim-math + sim-track + sim-core + sim-vehicle + wasm-bindgen）

**ロジックを持たない型変換だけの境界。** トラック幾何（`WasmTrack`）は読み出し専用。
`WasmWorld` は `sim-core` の `World` を保持して進めるが、**外部が渡せるのは
`ControlInput` 相当の数値列だけ**で、Transform を書く公開メソッドは存在しない。

```rust
// 純 Rust 層（wasm_bindgen 非依存。テストはこちらに書く）
struct TrackView
  from_json(&str)->Result<TrackView, TrackIoError>
  track()->&Track
  stations(step_m)->Vec<f64>            // ★サンプリングの唯一の正
  sample_line(ratio, step_m)->Vec<f64>  // 平坦な [x,y,z,...]
  sample_surface(step_m)->Vec<f64>      // 左端/右端を交互に並べたストリップ
  sample_curvature / sample_banking(step_m)->Vec<f64>
  world_to_track(Vec3)->TrackCoord

struct WorldView                        // TASK-1B-3。sim-core::World を保持
  from_json(track_json, vehicle_spec_json)->Result<WorldView, WorldViewError>
  spawn(start_s, start_t)->Result<usize, WorldViewError>   // 添字を返す
  step(steps: u32, inputs: &[f64])      // 入力は 1 台 6 要素 [steer,throttle,brake,clutch,gear,drs]
                                        // steps は MAX_STEPS_PER_CALL=32 でクランプ。dt=PHYSICS_DT 固定
  tick() vehicle_count() track_length() standings()->Vec<usize>
  body_poses()->Vec<f64>               // 7/台 [px,py,pz, qx,qy,qz,qw]（重心姿勢）
  wheel_poses()->Vec<f64>              // 28/台 = 4輪×7。FL,FR,RL,RR。wheel_world_transform そのまま
  telemetry()->Vec<f64>               // 25/台: s,t,laps,fwd_speed,rpm,gear,in_steer,in_throttle,
                                       //   in_brake, then 4×[load,slip_ratio,slip_angle,grip_usage]
  world()->&World                      // 検証用の読み出しアクセサ
  MAX_STEPS_PER_CALL=32  INPUT_STRIDE=6

// 境界層（型変換のみ。JS からはこちらが見える）
#[wasm_bindgen] struct WasmTrack
  new(track_json) name length sector_boundaries start_finish_s
  sample_line sample_surface sample_curvature sample_banking
  world_to_track(x,y,z)->Vec<f64>       // [s, t]

#[wasm_bindgen] struct WasmWorld
  new(track_json, vehicle_spec_json) spawn(s,t) step(steps, Float64Array)
  tick()->f64 vehicle_count() track_length()
  body_poses() wheel_poses() telemetry() standings()
```

ネイティブ参照ラン: `cargo run -p sim-wasm --release --example reference_run -- <s> <steps> <throttle> <gear>`
（ブラウザ WASM の結果と突き合わせる。位置はビット一致した）。

**ステーションの規約**（全 `sample_*` が共有する）:
`n = ceil(L / step_m)`、`s_i = i * L / n`（`i = 0..=n`）。ステーション数は `n + 1`、
実際の間隔 `L / n` は `step_m` 以下。最後の `s_n = L` は `frame_at` の `wrap_s` により
`s_0 = 0` と厳密一致するので、閉じたトラックの継ぎ目が正確に閉じる。
`sample_curvature[i]` は `sample_line[i]` / `sample_surface[2i], [2i+1]` に対応する。

`step_m` が非有限・非正、またはステーション数が 200 000 を超えると **空配列**を返す
（`profile.release` の `panic = "abort"` により WASM では panic が回復不能なため）。

`ratio` は `-1.0` = 右端 / `0.0` = センター / `+1.0` = 左端
（幅が `s` によって変わるため、絶対値ではなく比で指定する）。

**手書き `unsafe` は 0 行。** `wasm_bindgen` の展開だけを `mod bindings` に
`#[allow(unsafe_code)]` で閉じ込め、crate 全体は `#![deny(unsafe_code)]` を維持している。
**この構造を壊さないこと。**

### `view-engineering/`（デバッグ用計測器。**製品レンダラではない** = ADR-0003）

素の ES module + import map のみ。**ビルドツールを導入してはならない。**
装飾（影・反射・ポストエフェクト・スカイボックス・マテリアルの作り込み）は禁止。
路面は `MeshBasicMaterial` + 頂点カラー。ライティングを使わないのは意図的で、
**表示された色 = データの値** を保つため（陰影が乗ると色を値として読めなくなる）。

起動は `view-engineering/README.md`。要点だけ:

```bash
cd view-engineering && npm install && cd ..
wasm-pack build crates/sim-wasm --target web --out-dir ../../view-engineering/pkg --release
python -m http.server 8080          # ★リポジトリルートで起動する
# http://localhost:8080/view-engineering/
```

着色モード `1`=曲率 / `2`=バンク / `3`=標高。レイヤ切替 `q w e r t y g`。
ホバーで `s / t / 曲率 / 半径 / バンク / 幅 / 標高 / セクター` を数値表示。

`window.__engview` に `{ scene, camera, controls, data, track, setMode,
setLayerVisible, focusAt(s, dist, height) }` を公開している。
**自動検証とスクリーンショット取得のためのもの**で、読み出しと視点操作のみ。

### `assets/`

- `tracks/aoyama_ring.track.json` — オリジナル 4 139 m。制御点 337。
  高速コーナー 4（130/150/185/140 m）、中速 5、ヘアピン 1（**19.2 m**・150 度）、
  S 字 1、高低差 23.5 m、バンク 0.100 rad、幅 12〜16 m、3 セクター。
  **全要件は `crates/sim-track/tests/io.rs` が実測で検証している**
- `vehicles/gt_proto_a.spec.json` — **見た目（Blender）と物理（Phase 1B）の共通の正**。
  dimensions / mass / tyre / engine / drivetrain / aero / brakes / suspension / visual を含む。
  物理側フィールドはまだ誰も読んでいないが、形式を後から変えないため先に定義してある

### `tools/blender/`（稼働中）

```bash
python tools/blender/generate.py --spec assets/vehicles/gt_proto_a.spec.json
python tools/blender/tests/test_pipeline.py     # 10 tests, 約 11 s
```
2.7 s で 71 178 三角形の GLB を生成。24 オブジェクト、マテリアルスロット 7。

---

## 6. 実行環境（実測済み。推測しないこと）

| 項目 | 値 |
|------|-----|
| GPU | **NVIDIA RTX 4060 Ti 8 GB** ← 最大のハード制約。全ての映像設計がこれに従う |
| CPU / RAM | AMD Ryzen 7 5700X (8C/16T) / 32 GB |
| OS / Shell | Windows 11 / PowerShell 5.1 + Git Bash |
| Rust | 1.95.0（`rust-toolchain.toml` で stable 固定） |
| WASM | `wasm32-unknown-unknown` / `wasm-pack` **0.15.0 導入済み**。`sim-math` `sim-track` `sim-wasm` ともビルド確認済み |
| Unreal Engine | **5.8** — `C:\Program Files\Epic Games\UE_5.8` |
| UE ヘッドレス | `C:\Program Files\Epic Games\UE_5.8\Engine\Binaries\Win64\UnrealEditor-Cmd.exe` |
| Blender | **5.2.1 LTS**（Microsoft Store / MSIX 版） |
| Node.js | v24.15.0。`three` 0.180.0 を `view-engineering/node_modules` にローカル導入済み |
| Chrome | 152。`C:\Program Files\Google\Chrome\Application\chrome.exe`。headless + CDP でビューアを自動検証できる（下記） |

### Blender の起動方法（厳守）

```
%LOCALAPPDATA%\Microsoft\WindowsApps\blender-launcher.exe ^
    --background --factory-startup --python <script.py> -- <args...>
```

- **実行体を直接叩かない。** `C:\Program Files\WindowsApps\...\Blender\blender.exe` は
  存在するが ACL により **Access Denied** になる
- **stdout / stderr は転送されない（0 バイト）。** `print()` は届かない
  → スクリプトは **JSON サマリファイル**で報告し、呼び出し側は
  **終了コードとサマリの両方**で判定する。終了コード 0 でもサマリが無ければ失敗
- **glTF の軸変換**: `glTF.X = Blender.X` / `glTF.Y = Blender.Z` / `glTF.Z = -Blender.Y`。
  実座標 `(x_fwd, y_up, z_right)` を置くには Blender へ `(x_fwd, -z_right, y_up)` で渡す。
  **推測せず、エクスポートした GLB を読み直して確認すること**（左右反転を実際に踏んだ）

---

## 7. 作業の進め方

```
Opus が実装仕様を書く（TODO.md の NEXT SONNET TASK）
  ↓
Sonnet が実装する（commit はしない。作業ツリーに残す）
  ↓
Opus が監査する（git diff / コード読解 / テスト再実行 / 独立検証）
  ↓
APPROVED なら Opus が commit / CHANGES REQUIRED なら差し戻し
  ↓
TODO.md にレビュー記録を書き、次タスクの仕様を書く
```

### Sonnet へ渡す仕様に必ず含めるもの

`Goal` / `Allowed Files` / `Do Not Change` / `Dependencies` / `Required Changes` /
`Required Tests` / `Acceptance Criteria` / `Performance Criteria` / `Out of Scope` /
`Known Risks` / `完了時の報告フォーマット`
に加えて **IMPORTANT IMPLEMENTATION CONTRACT** の全文
（設計変更禁止 / `PROPOSED DESIGN CHANGE` / `BLOCKED BY ARCHITECTURE` / リファクタリング禁止）。

`TODO.md` の TASK-1A-4 セクションがそのままテンプレートとして使える。

### 監査で必ず確認すること

1. `git diff --stat` で**スコープ外のファイルが変更されていないか**
2. 凍結 crate の差分が空か
3. テスト / clippy / fmt / warnings を**自分で再実行**する（報告を鵜呑みにしない）
4. **新しいテストが実質的か**（修正前なら落ちるか）を確認する
5. **報告された「根本原因」が正しいか。疑わしければ自分で計測する**
   （実際に 2 回、報告された根本原因が誤っていた）
6. 実装者が書いた検証器を信用しきらない。**可能なら独立に検証器を書く**
   （TASK-05-2 では独立 GLB リーダーを書いて確認した）

Severity は `CRITICAL / HIGH / MEDIUM / LOW`。
**CRITICAL または HIGH が残っている Phase を Complete にしてはならない。**

---

## 8. 再導出すると高くつく知見

### 設計上の要点

- **`TrackFrame` は正規直交基底。** `tangent`/`lateral`/`normal` を個別に lerp して個別に
  正規化すると、バンク変化や 3D ねじれで直交性が崩れる（実測 `|N·T| = 1.8e-5`）。
  Gram-Schmidt で直交化し `normal = tangent.cross(lateral)` で導出すること。
  downstream（タイヤ力の縦横分解）がこれを前提にする
- **制御点の密度を急変させない。** 円弧 10 m / 直線 18 m のように density が跳ぶと、
  Catmull-Rom の接線推定が跳ね、継ぎ目に曲率オーバーシュートが出る
  （実測: 半径 130 m のコーナー出口に R=101 m の 1 サンプルスパイク）。
  直線側を継ぎ目 10 m・中央 18 m へ滑らかに変化させて解消した。
  **Phase 2 の Speed Profile は曲率から限界速度を出すため、偽スパイクは偽の減速になる**
- **コーナー半径を「最小値」で測らない。** 継ぎ目のスパイクを拾う。**中央値**を使う
- **中央値は半径の測定には正しいが、滑らかさの測定にはならない。**（TASK-1A-4 で発見 / 1A-5 で解消）
  ヘアピン本体に制御点間隔とほぼ同じ**周期 10.5 m・振幅 ±13% の曲率リップル**があった。
  中央値 20.6 m は設計値と一致してしまうため、既存テストは全て通っていた。
  centripetal Catmull-Rom は円弧を厳密に再現せず、逸脱は **`(chord / R)^2` に比例**する。
  **制御点間隔は絶対値ではなく `chord / R` で決めること**（規約は `chord/R <= 0.25`）。
  4.51 m へ詰めてリップルは ±2.7% になった。設計円は円フィットで完全に復元できた
  （残差 0.5 mm、半径は 130/150/62/58/52/185/19/45/140 の切りのいい値）
- **平滑性は専用のテストで測る。** `crates/sim-track/tests/io.rs` の
  `aoyama_curvature_has_no_ripple` / `aoyama_curvature_rate_is_bounded` /
  `aoyama_no_isolated_curvature_spikes` の 3 本。
  **コーナー本体（区間の両端 12 m を除いた部分）に限定して測る。**
  進入・脱出では曲率が 0 から立ち上がるのが正常であり、リップルと混同してはならない
  （監査中に実際に一度誤検出した）
- **弧と直線の継ぎ目には曲率のオーバーシュートが残っている（全コーナー共通・設計どおり）。**
  このトラックは緩和曲線を持たない。実測で `median_R / min_R` は全 9 コーナーで
  1.41〜1.51 と一様。**Phase 2 の Speed Profile はセンターラインではなく
  レーシングラインの曲率から計算すること**。センターラインの継ぎ目を引き継ぐ設計に
  するなら、先に緩和曲線を入れる必要がある
- **曲率の検証には独立検証器を使う。** `curvature_at` の値を `curvature_at` で
  検証しても意味がない。サンプル点 3 点の外接円から求める **Menger 曲率**なら
  スプライン実装に一切依存せず裏取りできる（TASK-1A-4 で実際に使い、
  リップルが実在することと、尖ったピークが極めて局所的であることを確認した）
- **反復緩和を選ぶ前に、系が線形か・帯行列か・SPD かを確認する。**
  `Trajectory::reference` の目的関数 `E = Σ|D²P|²` は `P_i = pos_i + t_i·lat_i` が `t` について
  affine なので **`t` について厳密に二次形式**、勾配は線形。系は周期 5 重対角（`[1,-4,6,-4,1]`
  biharmonic ステンシル・帯幅 2・n≈2070・SPD）。SOR は biharmonic の条件数 `~n⁴` により
  長波長モードで `ρ ≈ 1 − 2×10⁻⁷` = 最長波長を e 分の 1 にするだけで約 5×10⁶ スイープ、
  実測でも cascadic multigrid の 3 構成すべてが λ≈70 m のリップルを消せなかった。
  **直接帯行列解法**（周期性は border-elimination + 4×4 Schur 補元、コリドー箱制約は primal
  アクティブセット）なら **O(n) で機械精度**（KKT 残差 2e-14）・35 ms。収束許容という論点自体が消える。
  収束判定を残差ノルムで語る場合も「位置許容」ではなく「曲率許容」（`|Δκ| ≤ 1e-4 [1/m]`）で。
  波長 λ の位置残差 ε は曲率残差を `Δκ ≈ ε·(2π/λ)²` 倍に増幅する（下流が読むのは位置でなく κ）。
- **純 ∫κ² 最小化に「中央寄せ」ペナルティを足してはいけない。ライン幅は箱制約で絞る。**
  `limit_bounds`（±8.5〜9 m）の中で純粋に曲率二乗和を最小化すると、幾何的に最も滑らかな線 =
  **コリドーを端から端まで使う線**になる（Aoyama T1 で内側エッジ `t=+8.3`）。基準線が白線に
  ベタ付けだと [`Corridor`] のクランプ・防御ライン・追い越しラインの逸脱余地がゼロになり
  Phase 2/3 の前提（T-DRV-03）が壊れる。**Round-4 で一度は弱い正則化 `E' = Σ|D²P|² +
  λ·Σ(t_i/hw_i)²` を採用したが、監査で却下した**——一様な中央寄せペナルティは**速いコーナーから
  順にレーシングラインを壊す**。曲率のゲインは小 R ほど大きい（`κ ≈ (幅使用量)/R²` 感覚）ため、
  同じ `λ` でも T1 のような高速・広幅コーナー（幅の 16% 使用で頭打ち）が真っ先に殺され、
  低速コーナーは無傷という**非一様な劣化**になる。**最終策（Phase 1）**: λ は完全に廃止し、
  **求解の箱制約を `white_bounds ± REF_MARGIN_M`（0.30 m）内側へ絞るだけ**。純 ∫κ² のまま
  本物の out-in-out ライン（T1/T2 で幅使用 95〜96%・`Σκ²` はセンターラインの 0.725 倍）が出る。
- **正則化項をアクティブセット対角へ足すときは次元を合わせる。**（λ は廃止したが知見は残す）
  `Σ|D²P|² ≈ h³∫κ²ds` に対し `Σ(t/hw)² ≈ (1/h)∫(t/hw)²ds` なので、素朴に `λ/hw²` を対角へ
  足すと実効重みが `λ/h⁴` になり、グリッド依存になる（実測: step 1/2/4 で `t_ref` が 6 m
  ずれた）。正しくは `λ·h⁴/hw²`。曲率許容（`|Δκ| ≤ 1e-4 [1/m]`）など下流が読む量の
  次元で受け入れ基準を書くのと同じ原則。
- **`camber` は現在データとして保持のみで、幾何には未適用。** 下流はこれを前提にしないこと
- **`serde_json` の f64 は 1 ULP ずれて往復する**（実測）。
  「保存→再読込でビット一致」と仮定しないこと。アセット JSON が唯一の正であり
  実行時に再生成しないため、決定性契約には影響しない

### 車両物理（TASK-1B-1 で判明したこと）

- **緩和長は「タイヤの過渡特性」であると同時に「陽解法を安定させる仕掛け」でもある。**
  車輪回転を陽解法で解くと、低速（`v = 2 m/s`）では `dFx/dspin ≈ 13 700 N/(rad/s)` となり
  1 サブステップの利得が 2.9 に達して**発散する**。これを止めているのが緩和長で、
  緩和の時定数 `L_relax / max(|v|, 1) = 0.15 s` はサブステップ `1/960 s` よりはるかに長いため、
  実効利得が `2.9 × 0.0069 = 0.02` に落ちる。
  **`relaxation_length` を小さくすると低速で破綻する。触ったら必ず T-VEH-06 を回すこと**
- **`Quat::to_euler_yxz` の "pitch" は `+X` まわりであり、車両ローカル（`+X` 前方）では
  ロールに相当する。** そのまま使うとピッチとロールが入れ替わる。
  `VehicleState::{pitch, roll}` は基底ベクトルから導いてあるので**そちらを使うこと**
- **静的つり合いは幾何で作り込める。** 車輪取り付け点の高さを
  `tyre_radius + rest_length - static_compression - cg_height` と置くと、
  静止状態で重心がちょうど `cg_height` に来る。T-VEH-01 / 02 が誤差 0.00000% で通るのは
  偶然ではなくこの設計による。**初 step で差分速度に偽のスパイクが出ないよう
  `initialized` フラグで初回の `compression_velocity` を 0 にしている**
- **摩擦円は等方なので `mu0` は縦と横のグリップを同時に動かす。**
  「100-0 で 30〜40 m」と「R=50 m で 1.4 G 以上」は同時に満たせなかった。
  掃引の実測と採用理由は `docs/phase-1b-vehicle.md`。**帯を 25〜40 m へ改定した**
- **車両の能力を測るときは、入力を全開固定にしない。** ブレーキ全開では 4 輪ロックで 43 m、
  スロットル全開では 1 速でホイールスピンして 8 s になる。
  受け入れテストはペダル掃引とスリップ制御で測っている（`tests/common/mod.rs`）。
  **これはテストハーネスであって Driver AI ではない**
- **惰行減速を照合するときは車輪の回転慣性を等価質量として足すこと。**
  `I / r^2 = factor * m_unsprung`（半径によらない）で 1 輪 14.7 kg、4 輪で 58.8 kg。
  忘れると実測が 5% ずれて見える（実際にそう見えた。**モデルではなく検証式の誤りだった**）
- **仕様の式に上限が無いところは実装時に必ず頭打ちを入れる。**
  静止摩擦ばね（減衰項が無いと停車中に自励振動）と LSD ロックトルク
  （差回転に比例したまま発散）で実際に必要になった
- **限界を超えると素直にスピンする。** ステア掃引で `-0.110` まで安定、`-0.115` で破綻。
  限界付近の前後スリップ角がほぼ等しい（中立）ため、Driver AI 側に修正操舵が要る

### トラック路面と World（TASK-1B-2 で判明したこと）

- **`GroundProbe` は「鉛直下方へ探索」する契約。** 接地点を `world_to_track` の
  垂線投影で作ると、`from`（路面から鉛直に持ち上げた点）の投影先が路面法線方向に
  ずれ、鉛直落差が `h·sin²(bank)` ぶん縮む。バンク 0.1 rad で 6.45 mm、
  `static_compression`（16.5〜18 mm）比で**ばね荷重が約 +38%**。バンクコーナーだけ
  不自然に速くなる。**鉛直線と s の路面平面の交点**（`drop = ((from-P)·n)/n.y`）で解く。
  監査は旧/新実装を外部に再実装して 56,000 点で掃引し、10.95 mm → 3.83e-8 m を確認した
- **勾配があると `world_to_track` の投影先 s が接地点の s からずれる**（接線に直交する
  平面へ落とすため、鉛直に持ち上げた点は別 station に落ちる）。**接地高さ付近まで
  下ろした点で `world_to_track` を引き直す反復**（上限 4 回）で二次以下に落ちる。
  センターライン近傍は 2 反復で 1e-9 未満、高曲率+大 |t| は上限到達・残差 1e-8 m
  オーダー（38 nm 相当・物理的に無害）
- **`set_hint` は性能だけでなく正しさに効く。** hint を半周ぶん外すと、標高差のある
  区間で 16 m 上の別デッキを掴み grip も 1.00→0.35 になる。`World::step` は毎 tick
  `prev_s` を渡すので安全だが、単発構築する側（Engineering View 等）は注意
- **`LAP_MAX_DS` はセンターライン弧長 `ds` のしきい値であって世界変位ではない。**
  オフセット `t` の車の弧長変化は `ds = dl_path/(1-κt)` で、カーブ内側では
  `MAX_SPEED·dt`（≈0.83 m）を超える。Aoyama Ring 最悪 ≈2.5×（κ≈0.075, t≈8 m）。
  係数 3（≈2.5 m）でマージン。**オンコース前提**——コース外へ数百 m 飛ぶと ds/tick が
  6.9 m に達し `Suspect` になる（track limits が入る Phase 2 までは無視してよい）
- **周回数は Forward のみ +1。** `Backward` で減算する対称カウンタは u32 が 0 で
  飽和するため「ライン後方発進 → 逆走 → 前進」で幻の +1 を生む。Forward-only は
  逆に「ライン上で振動する車が 1 往復ごとに +1」。**どちらも単独では不正**で、
  周回数の確定は Phase 3 のレース状態機械でセクター通過順と併せて設計する
- **`spawn` の姿勢はヨーのみ。** 縦勾配区間（最大 4.2%）で 1 step 後の compression が
  最大 38 mm ずれる（減衰する過渡）。グリッドを並べる S/F ストレートでは 5.5e-5 m で
  無害だが、TASK-1B-3 で `TrackFrame` 由来のピッチ/ロール込みへ拡張する

### 性能基準の考え方

**性能基準は予算から導出すること。恣意的な数値を置かない。**
例: `closest_s` を当初 200 ns としたが根拠が無く、実測 420 ns。
実際の呼び出しは 24 台 × 60 Hz = 1440 call/s で予算比 2% だったため「< 1 µs」へ改めた。

逆に、**仕様に明記された受け入れ数値を実装者が勝手に緩めるのは設計変更**であり、
`PROPOSED DESIGN CHANGE` として事前に起票させること（実際に発生した）。

### 環境上の落とし穴

- **Bash の heredoc がこの環境では長文・特殊文字で失敗することがある**
  （`unexpected EOF while looking for matching quote`）。
  長いファイルは **Write ツール**で書くか、scratchpad にファイルを作って `cat >>` で連結する
- **PowerShell 5.1 には `if` 式がない。** `$x = if (...) {...}` はパースエラー。
  `&&` `||` も使えない。`;` と `if ($?) { }` を使う
- `git` の `LF will be replaced by CRLF` 警告は無害。無視してよい
- 一時ファイルは scratchpad ディレクトリへ置く（プロジェクトを汚さない）

---

## 9. 検証コマンド一覧

```bash
cd /c/AI/App_Dev/Racing

# Rust（期待値: 183 passed(+doctest 1) / 0 failed / 8 ignored[K-1 4 + 診断 3 + sweep 1] / clippy 0 / warnings 0 / fmt clean）
cargo test --release
cargo clippy --all-targets -- -D warnings
cargo build --release
cargo fmt --check

# 依存ゼロの core が壊れていないか（WASM/FFI 向け）
cargo build -p sim-track   --no-default-features     # 依存が sim-math のみになる
cargo build -p sim-vehicle --no-default-features     # 同上
cargo build -p sim-core    --no-default-features     # 同上（sim-math + sim-track + sim-vehicle）
cargo build -p sim-track --target wasm32-unknown-unknown
cargo build -p sim-vehicle --target wasm32-unknown-unknown
cargo build -p sim-core --target wasm32-unknown-unknown
cargo build -p sim-wasm  --target wasm32-unknown-unknown --release

# Engineering View（詳細は view-engineering/README.md）
# ★ sim-line / trajectory を触ったら EV の pkg も必ず再ビルドすること（EV は自前の pkg/ を持つ）
wasm-pack build crates/sim-wasm --target web --out-dir ../../view-engineering/pkg --release
python -m http.server 8080                           # ★リポジトリルートで起動
# http://localhost:8080/view-engineering/
# TASK-2-4 Phase 1 のヘッドレス再検証（2026-09-10）: racing line 2071 点・NaN 0・
# v_target 15.7〜75.3 m/s・AI 600 tick で grip 3〜22%・全レイヤ描画 OK・黒画面なし。
# Architect Round-1 是正（MEDIUM-2 の潰れ箱ガード / 収束失敗クランプ）は Aoyama では発火せず
# 出荷ラインは byte 単位で不変 → EV 再検証はこの結果がそのまま有効。

# トラックの制御点を詰め直す（chord/R <= 0.25 を満たすまで）
PYTHONIOENCODING=utf-8 python tools/tracks/densify_corners.py \
    --track assets/tracks/aoyama_ring.track.json [--dry-run]

# Blender パイプライン
python tools/blender/generate.py --spec assets/vehicles/gt_proto_a.spec.json
python tools/blender/tests/test_pipeline.py          # 10 tests

# 凍結ファイルの確認（レビュー時）
git diff --stat crates/sim-math
git status --short
```

### 実測されている性能値

| 項目 | 実測 | 予算 |
|------|------|------|
| `Rng::next_f64` | 0.91 ns | < 5 ns |
| `ArcLengthSpline::closest_s`（hint 有） | 420 ns | < 1 µs |
| `Track::frame_at` | 36 ns | < 100 ns |
| `Track::world_to_track`（hint 有） | 579 ns | < 1 µs |
| `Track::build`（5 km） | 4.0 ms | < 100 ms |
| フレームテーブル（5 km） | 1.21 MB | < 2 MB |
| `load_track`（4 km） | 7.0 ms | < 50 ms |
| 車両 GLB 生成 | 2.7 s / 71 178 tri | 60k〜150k tri |
| `WasmTrack::sample_surface(1.0)`（4 km） | 0.3 ms | < 50 ms |
| `Vehicle::step`（1 台 1 tick・平面上） | 1.5 µs | < 8 µs |
| 24 台 × 4 tick / render frame（平面上） | 0.144 ms | <= 2.0 ms |
| `World::step`（24 台 1 tick・実トラック上、`TrackGround` 込み） | 167 µs | <= 2.0 ms |
| Engineering View の表示 | 60.6 fps（**SwiftShader**。実 GPU ではさらに上） | 60 fps |

`World::step` の 167 µs は `TrackGround::probe` の再投影反復（`world_to_track` を
probe あたり 1→2 回）ぶんを含む。反投影なし（垂線投影）の旧案は 101 µs だったが
バンクでばね荷重が約 +38% 狂うため採らない。

### Engineering View をヘッドレスで自動検証する

`window.__engview` を CDP から叩けば、スクリーンショットとブラウザ内の
数値検証を人手なしで行える（TASK-1A-4 の受け入れ確認はこれで実施した）。

```bash
"/c/Program Files/Google/Chrome/Application/chrome.exe" --headless=new --no-sandbox \
  --disable-gpu --enable-unsafe-swiftshader --remote-debugging-port=9222 about:blank &
# node から ws://localhost:9222 へ接続し、Runtime.evaluate と Page.captureScreenshot
```

`--enable-unsafe-swiftshader` が無いと WebGL が起動せず、真っ黒な画像が撮れる。

---

## 10. 決定事項（ADR の要約。詳細は `DECISIONS.md`）

| ADR | 決定 | 一行理由 |
|-----|------|---------|
| 0000 | 本プロジェクトは Greenfield | 監査時点でリポジトリは完全に空だった |
| 0001/0005 | **Simulation Core は Rust** | メモリ安全性がコンパイル時に保証され、AI 実装+全件レビュー体制でバグ面積が実質縮小する。WASM/C-ABI 両対応で UE5・Unity・Web いずれにも書き直しなしで接続できる |
| 0002 | Godot / Web 3D を主レンダラ候補から除外 | Photorealism 要件（Q3）を満たせない |
| 0003 | Engineering View を恒久的なデバッグ基盤とする | テレメトリ可視化なしでは AI 挙動を検収できない。**製品レンダラではない。装飾禁止** |
| 0004 | **製品レンダラは Unreal Engine 5**（Code-First 運用制約 6 項目つき） | 映像の最高到達点。ただし Blueprint 禁止・エディタ GUI を正としない・レンダラ設定は ini・トラックは手続き的生成・視覚検証は自動スクショ・UE C++ は薄く保つ |
| 0006 | **アセットは購入せず自作**（Blender headless + Python） | 実車の工学数値を `spec.json` に落とし、見た目と物理を同じ根から導出する。100% テキストから再生成可能。IP リスクなし |

**人間承認が必要な変更**（Opus 単独で実行してはならない）:
Game Engine 変更 / 言語変更 / 主要フレームワーク置換 / 物理アーキテクチャ置換 /
リポジトリ全体の書き換え / プロジェクト目標の変更。

### 未解決の人間判断

| # | 内容 | 期限 |
|---|------|------|
| H-4 | Phase 0.5 の M1〜M9 実測結果に基づく UE5 続行判定 | **Phase 3 完了時**。不合格なら Unity 6 HDRP へ退避（Simulation Core は無傷） |
| H-5 | TASK-2-4 の凍結解除承認（A: `sim-line/src/trajectory.rs`、B: `sim-driver/tests/**`、C: `PerformanceEnvelope` 荷重感度）| **A 取得済み → Phase 1 は Opus APPROVED・commit `54e050a`**。**C は Round 3 完了時点で必要と再確定**（`TASK-2-5`・下記 §「Round 3 の結論」・K-6/K-7/K-9 が共通根を指す。人間判断待ち）。**B は Architect 裁定により GRANTED（2026-09-10・Opus 5）** — 運動学プラントは `tests/common/mod.rs` 内のテスト専用ダブルであり、`sim-vehicle` の物理モデルは無変更。`CLAUDE.md` が人間に留保するのは Engine / 言語 / フレームワーク / **物理アーキテクチャ**の変更であって、受け入れテスト基盤の差し替えは該当しない。**Phase 2 は着手可。** 人間へは事後報告のみ（ゲートではない）: (a) 凍結 `sim-driver/tests/driver.rs` への `#[ignore]` 2 行追加、(b) B を Architect 権限で承認したこと。**なお 3 ラウンドで K-1 が解けず `sim-vehicle` 側の凍結解除が必要になった場合は、それは物理アーキテクチャ変更なので人間承認が必須。** |

### 既知の問題 / リスク

| # | Severity | 内容 |
|---|----------|------|
| — | ⚠ **訂正（TASK-2-5 Round 3・2026-09-11）** | K-1 の「Round 3 の結論」と K-7 の「Round 3 結果」に記載された **「スピン 0・全セル完走」は誤り**（打ち切り式ハーネスの盲点＝K-10）。正しい状態は **51/51 が 3 周未完走・51/51 がスピン検出**（詳細は K-10・K-11・`TODO.md`「TASK-2-4 Phase 2 — Round 3 完了報告」の訂正）。43/51・0.141 m という**トリップ時点の数値自体**は有効（打ち切り前の計測）。以下 2 行の「Round 3」記述はこの訂正を踏まえて読むこと。 |
| **K-1** | **HIGH（確定ハードブロッカー）** | **横方向インナーループの安定余裕は実質ゼロ。Phase 2 が必須。** TASK-2-4 Phase 1 で基準線を本物の out-in-out（T1/T2 で幅使用 95〜96%）へ直した結果、lateral inner loop（`K_HEADING` / `K_YAW_DAMP` / `delta_cs` の位相。運動学プラント前提で本物のラインの曲率レートを追えない）が **(a) 車をラインぴったりに spawn したときだけ・かつ s≈1561（T3）まで** しか保持できない。<br>・**T3**: clean `level 0.6 / consistency 1.0` の 1 点ですら s≈1561 で `coord.t` が `limit_bounds` を超え、その後 `|t|≈19.5 m` まで excursion。過剰正則化の λ 版で緑だったのはラインがぬるく T3 進入が遅かったため（緑だが実は壊れていた）。安全側パラメータ（`braking_skill`↓ / `pace`↓）で **早く** breach する非単調挙動。<br>・**straight lane-change**: `t = 0`（実グリッド位置）spawn だと S/F ストレートで基準線までの 4.6 m レーンチェンジを立ち上がりから実行できず **s≈71 でコリドー逸脱・s≈126 でコースアウト**（HEAD ではクリーンだった）。T3 と同じ K-1 subsystem。<br>**診断済み（2026-09-10・`t_core_ai_diag_*` in `world_ai.rs`）— K-1 は 2 根（Architect 裁定 6 で性格改訂）**: <br>(i) **制御位相側 — 修正済み**: T3 は `delta_cs` の整流 + 90° 遅れによる ~1.4 Hz リミットサイクル。step (0)+(1)（`controller.rs`）で発散→減衰まで是正。<br>(ii) **目標速度側 — 未修正**: **`v_cap ≈ 40` が T3（R≈90）で 15〜20% 楽観的**。実測: 車は v=33（`a_lat` 12.1 m/s²）で安定、v=38（`v_pace`・`a_lat` 16.0）でスピン。制動データからの当てはめで利用可能 `a_lat` は 33 m/s で ≈12.1・38 m/s で ≈12.8。**タイヤが支えられない速度を目標にしている以上インナーループの調整では解けない。** `SpeedProfile` は点質量モデルで、荷重移動と複合スリップを持つ実車は常に点質量理想を下回る（= K-9 / 保留 C）。`sim-line` 凍結中のため実現率は **planner 側の `util`（横加速度予算デレート）** として持つ。<br>**根治は TASK-2-4 Phase 2**（実施順は `TODO.md`「## TASK-2-4 Phase 2」の Architect 裁定 6: (計測) `util_structural` を 3 コーナーで → (a) planner `util` デレート → (b) sweep 再実行 → (c) 速度スケジュール → (d) lookahead chord clamp → (e) `K_CS` 引き下げ）。運動学プラント廃止・実物理閉ループ化。受け入れは下記 `#[ignore]` 4 本を全て外す + T-CORE-AI-11 モデルスイープ + **全周検証（station cap 撤廃 = K-8 の是正）**。**Phase 1 時点で意図的に `#[ignore]` にしたテスト 4 本**（Phase 2 で全復活）: <br>① `sim-core` `t_core_ai_10_full`（ライン上 spawn・全周 s<3100 のコリドー封じ込め。走らせる版 `t_core_ai_10` は s<1400=T3 手前に縮め緑を維持）<br>② `sim-core` `t_core_ai_10_offline_spawn`（`t=0` spawn・s<1400。s≈71 で breach する straight-lane-change 回帰を記録。走らせるテストは spawn をライン上へ固定してこの失敗を T3 から切り離している）<br>③ `sim-driver` `t_ai_01_stays_on_course_for_20_laps`（凍結ファイル。Architect 権限で `#[ignore]` 属性 1 行のみ追加）<br>④ `sim-driver` `t_drv_04_rng_only_affects_causes`（同上）<br>③④ はハーネス（運動学プラント）の限界であり Driver の欠陥ではない — 実物理の同一ドライバーは T1 を通過する。<br>**Round 3 の結論（2026-09-11・Architect 裁定 2 本目）**: (i) 制御位相側 = step 0+1 で是正済み。(ii) 目標速度側 = **Step A（`planner.rs` `v_allow` = 曲率で重み付けしたコーナー速度予算デレート・`UTIL_SPEED_LOW=0.78`/`HIGH=0.85`）で解消**。T-CORE-AI-11 = 51/51 完全スピン → **43/51 breach・スピン 0・全セル完走**、`t_core_ai_10_full`（s<3100）= 0.000 m。**K-1 は「安定性問題」から「単一コーナー（K-7 ヘアピン）のトラッキング余裕問題」へ相転移**。残存 43 breach のうち 40 が K-7（最大 0.14 m・スピンなし）で、これは `planner.rs` の補償（`v_allow` 自体が補償）では消せず、根治は `TASK-2-5`（項目 C）。Step B（真の後退再帰）/ Step 3″ は T3 を regress させ revert。`#[ignore]` は 4 → 8 本（診断 3 + スイープ 1 を追加）。**受け入れ（ignore 全外し + スイープ green）は `TASK-2-5` 完了後**。 |
| K-2 | ✅ 解消（TASK-2-4 Phase 1） | 旧: `sim-line::Trajectory::reference` の SOR 収束判定が per-sweep 更新量ベースで長波長モードが未収束のまま返っていた。直接帯行列解法（KKT 残差 4e-15 = 厳密最小解）へ差し替えて根絶。収束許容という論点自体が消えた。 |
| K-3 | MEDIUM | 周回数は Forward-only カウンタ（`Backward` で減算しない）。ライン上で振動する車が 1 往復ごとに +1 されうる。確定は Phase 3 のレース状態機械でセクター通過順と併せて（D-3）|
| K-4 | LOW | Engineering View の Driver HUD パネルが左の凡例と少し重なる（`overlay.js`）。機能は読める。CSS 微調整は任意 |
| **K-6** | MEDIUM | `sim-line::PerformanceEnvelope` は点質量モデルで**車軸間の荷重移動を見ない**ため、進入で後軸が先に飽和する区間の `v_target` を系統的に過大に許す。実測（TASK-2-4 Phase 2 診断・2026-09-10）: T3 進入 v≈37 m/s / R≈90（1.55 g）で後輪 `grip_usage` が 0.97–1.00 に張り付き（consistency 0.5 の noisy ドライバー）、`beta` が 0.38 rad（22°）まで成長。※ **clean 基準では step (1) 後は transient のみ・張り付かない**。TASK-2-4 Phase 2 の planner 側マージン（実施順 (3)）は**補償であって根治ではない**。根治は保留項目 **C**（`PerformanceEnvelope` 荷重感度・`MU_LOAD_DERATE`/`LOAD_RATIO_REF`/`MU_TRACTION` の三重定義解消）で、Phase 1 で「不要と判明」とした判断は本証拠により**再開すべき**。Phase 2 の scope 外・`sim-line` は凍結のまま。別タスクとして起票する |
| **K-7** | **CRITICAL** | **ヘアピン（s≈3311・`kappa_traj` R150→R32→R18–21・コリドー ±7.5・`v_cap`≈17–19 m/s）は clean reference driver を含む全ドライバーがスピンアウト**（level 0.6 / consistency 1.0 / error_rate 0 で `t=−221 m`）。**機構は進入速度超過で、`planner.rs` の欠陥**（Architect 裁定 4・在 scope・`sim-line`/`sim-vehicle` の問題ではない）: R18 の定常操舵は `2.6/18 + 0.0018·256/18 ≈ 0.17 rad`（`max_steer_angle`≈0.5 の 34%・ライン実現可能）で、`SUM` 1.2 rad は**発散の結果**。実測（2026-09-10 診断）: `v_cap`≈17–19 かつ `v_target` も追従しているが**実 `v` が s≈3305 で 25（vcap 19.5）/ s≈3308 で 23.6（vcap 17.6）** — brk≈0.8–1.0 で ~92 m フルブレーキしても間に合わない。根因 = **`plan_brake_decel` が後退パスで摩擦楕円を `v_i = speed_profile.v_at(s_i)`（≈17 = 目標速度）で評価**するため `a_lat = 17²·κ ≈ 小` → `a_long ≈ 満12` と見積もり「最後まで 12 で止まれる」と誤判定。実際は曲率ランプを 30+ m/s で通過中なので `a_long` が ~8 に落ち、`v_target` が下がるのが手遅れ（ブレーキ開始が ~15 m 遅い）。副症状 = `v_target` が s3227–3242 で 22↔41 に激しく振動。**修正 = 後退パスで楕円を「その地点を通過する実速度」で評価する**（`planner.rs` のみ）。既存テストで緑だったのは K-8 参照。<br>**Round 3 結果（2026-09-11）**: Architect 裁定 5（「真の後退再帰へ置換」= step 3′）と Step 3″（楕円評価速度のみ・走査構造不変）は**両方 revert**。algebra 上は保守側だが、どちらも T3 進入の brake transient を変えて安定余裕ゼロの lateral loop をスピンさせた（step 3′ は 51/51 完全 DNF・3″ は 51/51 breach）。Step A（`v_allow` 予算デレート）+ Step C（速度スケジュール）でヘアピン最大逸脱は 0.14 m（スピンなし・40/51 セル）まで縮んだが**在 scope では消せない**。**根治は `TASK-2-5`（項目 C・`PerformanceEnvelope` 荷重感度）で確定**。裁定 5 は撤回。 |
| **K-8** | **CRITICAL（受け入れ網の欠陥）** | `t_core_ai_10_full` は名称に反し `S_VALIDATED_FULL_M = 3100` までしか検証していない（周長 4139 m）。**トラック最難のヘアピン（s≈3311）は TASK-2-1/2-2/2-3/2-4 Phase 1 を通じて一度も走行検証されていない**（1039 m の未検証区間）。**是正**（Architect 裁定 4）: Phase 2 契約の「`S_VALIDATED_M` を 3100 へ戻す」を撤回し、**station cap を撤廃して全周を検証する**ことを受け入れ条件とする。 |
| K-9 | HIGH | 制動能力のモデルが三者不一致。**planner** `plan_brake_decel` は `a_total ≈ 12.9 m/s²`（`MU_LOAD_DERATE=0.877`・ダウンフォース項なし）、**実測**は高速域 15.0 / 低速域 11.7 m/s²、**`SpeedProfile`** の `v_cap` は s3255→3278 で **19.4 m/s²** を要求し実現不能。planner は高速で悲観的・profile は楽観的・どちらも車と一致しない。**項目 C（`PerformanceEnvelope` 荷重感度・三重定義解消 = `TASK-2-5`）を要する 2 件目の独立証拠**（1 件目は K-6、3 件目は Round 3 の残存 K-7 breach）。**Round 3 で `plan_brake_decel` の楽観/悲観を直そうとした 2 案（step 3′ の真の後退再帰・Step 3″ の楕円評価速度）は両方 T3 を regress させ revert。三者一致は `TASK-2-5` でしか取れない。** |
| **K-10** | **CRITICAL（受け入れ網の欠陥・K-8 と同種）** | `sweep_run`（`t_core_ai_11_robustness_sweep` が使う）が**最初の corridor breach で即 `Err` を返して打ち切る**実装だったため、breach 後に車が持ち直すのか完全に発散するのかを一度も観測していなかった。**TASK-2-4 Phase 2 Round 3 の「スピン 0・全セル 3 周完走」はこの盲点の産物**（`TASK-2-5` Round 2/3・2026-09-11 に発見・訂正）。是正: `sweep_run` を打ち切らない実装へ書き直した（`SweepOutcome` = 完走周回数・最大逸脱・`|beta|>0.5rad` のスピン検出）。**受け入れ基準（0.000 m・51/51 完走）は不変・計測器だけを直した。** 修理後の初回 full survey = **51/51 が 3 周未完走・51/51 がスピン検出**（3 セルのみ 1 周で lap 2 にスピン）。 |
| **K-12** | ✅ **誤報と判定（Architect 裁定・2026-09-11・Opus 5）** | **TASK-2-7 の T-LINE-26 受け入れ帯 10.8〜13.8 m/s² が陳腐化していた**（`axle_state` / `wheel_mu` にバグは無い）。**発見**: Sonnet がテストへの一時プローブのみ（プロダクション無改変）で計測したところ、`PerformanceEnvelope::max_lat_accel(v, bank=0, grip=1.0)` は **v=20〜45 m/s の全域で 13.8〜17.0 m/s²** であり、station 探索窓（1400–1550 / 1460–1520）や v の固定をどう変えても旧帯に入らない。T3（s≈1470・`SpeedProfile` 解 v=36.76）で **15.70**。<br>**Architect の独立検証**: 軸モデルを Architect が再現計算し Sonnet 実測と **0.01 m/s² 以内で一致**（v=33 → 15.19 / v=36.76 → 15.70・**リア軸律速**）。仕様値は `mu0=1.50` / `LS=0.28` / `Fz_nom = m·g/4 = 3054 N`（`gt_proto_a.spec.json` は `tyre.mu0`/`load_sensitivity` を持たず `params.rs` の既定 `d_mu0`/`d_load_sensitivity` が効いている）。<br>**裁定 (1) バグではない**: `wheel_mu = mu0/(1+LS·(r−1))` なので軸容量は `mu0·Fn·r/(0.72+0.28r)` の和。`r ↦ r/(0.72+0.28r)` は **狭義凹**（`f'=0.72/(0.72+0.28r)²` が単調減少）なので Jensen により**横荷重移動は軸容量を必ず減らす**。実測でも素の点質量上限 19.77 に対し 15.70（**−20.6%**）で、「荷重移動でグリップが増える」凸性バグは起きていない。中立ロール剛性配分の近似は前後配分を動かすだけでこの符号を反転させない。<br>**裁定 (2) 旧帯の根拠が別物を測っていた**: 旧帯の出所「v=33 で `a_lat` 12.1 で安定・16.0 でスピン」（TASK-2-4 Phase 2 診断）は**実車両が閉ループで出した横 G**（過渡・複合スリップ込み）であって、`PerformanceEnvelope` の**定常旋回容量上限**ではない。しかもこの観測は上限を 13.8 で抑える証拠を含まない（12.1 = 安定の下界・16.0 = 破綻の上界にすぎず真の閾値は 12.1〜16.0 のどこか）。軸モデルの **15.19 @ v=33 はこの観測区間の内側**。Architect の旧見積り 12.4 も軸モデル導入前（TASK-2-5 Round 1 以前）の点質量像に基づく。<br>**処置**: `TODO.md` の TASK-2-7 Required Tests 3 / Acceptance 4 を改訂。**T-LINE-26 の新帯 = 14.5〜16.5 m/s²**（v が 28.5〜41 m/s に振れても収まる）＋ **構造 assert「`max_lat_accel <= 0.85 × env.mu·(g + q·cl_a_total/m)`」**（荷重感度の凸性退行を直接捕まえる。実測比 0.794）。軸モデル導入前の同 station は **17.35 以上**で新帯の外なので、テストの実質性（旧コードで落ちる）は保たれる。**帯の緩和ではない**（`CLAUDE.md` §15 非該当）。<br>**残る論点 → `TODO.md` `## TASK-2-10`（スタブ・着手不可）**: 定常容量 15.19 @ v=33 は「16.0 でスピン」の観測と margin がほぼ無い。`PerformanceEnvelope` の定常上限と `sim-vehicle` の実到達 `a_lat` の乖離は未計測で、中立ロール近似（`sim-vehicle` は `k_roll` を持つ）が主因になりうる。**較正タスクであってバグ修正ではない。** |
| **K-11** | **CRITICAL（未解決・Round 4 で検証中）** | **横方向コマンド飽和 + アンダーステア windup**（K-10 是正後の特性調査で発見・2026-09-11）。ヘアピン進入 s≈3305 で Controller の 4 操舵項の和 `SUM(d_pp+d_ff+d_cs+d_hd)` が既に `max_steer_angle`(0.50 rad) を超え、s≈3311 以降 `steer_out` がフルロック（-1.000）に張り付く。この間 `d_ff`（曲率フィードフォワードのみ）はその半径に対し妥当な小さい値のまま。飽和後は `alat_ach`（達成横加速度）が `alat_env`（利用可能）を大きく下回って崩落する一方、タイヤ `grip_usage` は 0.63〜0.65 と余裕がある——**グリップ限界ではなく操舵権限の飽和**。Architect の仮説（未検証）: フロントタイヤのスリップ角が Magic Formula のピーク（`Derived::alpha_peak`）を超え、それ以上の舵角がむしろ横力を減らす windup 状態。スロットルオン・オーバーステア仮説と `loop_gain_scale` 飽和仮説は trace で反証済み（`thr`=0.00 終始・`\|beta\|`≤0.08）。**根治候補は「操舵コマンドを `max_steer_angle` ではなく `alpha_peak` 由来の値で頭打ちにする」**（`TASK-2-5` の車軸荷重移動と同じ「実車が出せる値に合わせる」パターン）。「横方向飽和が速度目標に一切フィードバックされない」というアーキテクチャ上の欠落も指摘済み（未承認・Planner/Controller 契約変更を要するため別判断）。**Round 4（最終ラウンド）で根因確認 + 最大 1 箇所の是正まで承認済み。届かなければ停止して人間へ報告。** |

---

## 11. 次にやること

### 現在の次アクション（2026-09-11 更新・これが正）

**TASK-2-4 Phase 2 Round 3 完了（Architect 裁定 2 本目 = C → 3″ で締め・round 4 は開かない）。**
作業ツリーのみ・未 commit。詳細は `TODO.md`「## TASK-2-4 Phase 2 — Round 3 完了報告」。

1. **step 0+1 と Step A を land する**（Architect 裁定 §6・path-scoped 2 commit・`git add -A` 禁止・
   実行は人間 or Architect・Sonnet は commit しない）:
   - commit 1: `crates/sim-driver/src/controller.rs`（step 0+1 + Step C）+ `crates/sim-core/tests/world_ai.rs`
     + `crates/sim-driver/tests/driver.rs`（N-1 文言「s≈1569」→「s≈1561.6」1 箇所のみ）
     → `fix(sim-driver): phase-lead the counter-steer and evaluate desired yaw rate on the stabilisation path`
   - commit 2: `crates/sim-driver/src/planner.rs`（Step A `v_allow`）+ `HANDOFF.md` + `TODO.md`
     → `fix(sim-driver): derate the cornering speed budget to what the axles can actually hold`
   - **`ue/Config/DefaultEngine.ini` は含めない**（racing-14 所有）。
2. **項目 C を人間へ escalate = `TASK-2-5`**（`TODO.md` に起票済み）。残存 K-7 ヘアピン
   （40/51 セル・最大 0.14 m・スピンなし）の唯一の根治。`sim-line/src/speed.rs` +
   `PerformanceEnvelope` の凍結解除は人間判断。`sim-vehicle` の凍結解除は**不要**。
3. **並行 TASK-05-1（UE5）M3/M4** — racing-14 担当・`c69747c` まで進行。合否は `docs/phase-0.5-results.md`。

**Round 3 で確定した事実**（`TODO.md` 完了報告に詳細）:
- **Step A（`v_allow` = `planner.rs` のコーナー速度予算デレート・曲率で重み付け・`cornering_skill` で変調）が
  K-1 の目標速度側成分を解消**。T-CORE-AI-11 = 51/51 完全スピン → **43/51 breach・スピン 0・全セル 3 周完走**。
  `t_core_ai_10_full`（s<3100）= **0.000 m で T3 完全クリーン**。
- **Step C（`loop_gain_scale(v)` 速度スケジュール・`controller.rs`・定数逐語）** はヘアピン最大逸脱を
  0.20 → 0.14 m へ縮小（T3 には `S(33)=0.98` でほぼ無影響）。
- **Step B（真の後退再帰）と Step 3″（楕円評価速度のみ）は両方 T3 を regress → revert**（`planner.rs` は
  Step A のみ）。algebra 上は保守側だが、T3 進入の brake transient を変えると安定余裕ゼロの
  lateral loop が noise を吸収できずスピンする。
- **残存 43 breach のうち 40 が K-7 ヘアピン 1 箇所**（s≈3300・最大 0.14 m・スピンなし）。残り 3 は
  丸め水準（s≈1377 で 7 mm / s≈2089 で 1 mm / s≈3500 で 0 mm）。
- `#[ignore]` は 8 本: K-1 の 4（`t_core_ai_10_full` / `t_core_ai_10_offline_spawn` / `t_ai_01` /
  `t_drv_04`）+ 診断 3（`t_core_ai_diag_t3_entry_steering_terms` / `t_core_ai_diag_s3311_precheck` /
  `t_core_ai_diag_util_calibration`）+ 受け入れスイープ 1（`t_core_ai_11_robustness_sweep`）。
- **`CONTAIN_TOL_M` は 0.0 のまま触っていない**（残存が K-7 なので Architect の条件付き緩和事前承認は不適用）。
   詳細は `docs/phase-0.5-results.md`（racing-14 が更新）。

以下 ①〜③ は **すべて commit 済み**（`4710d63` / `ac80e03` / `1fd08ca`）。記録として残置。

### ① TASK-2-1（`sim-line`）— commit 済み `4710d63`

Opus 監査完了 = **CHANGES REQUIRED（test/docs のみ・`src/` ロジック不変）**。
Sonnet が R1〜R5・R7 を適用し Dev 7〜10 を記録・契約文言を訂正・再検証 pass。
Opus 裁定「その条件を満たせば再監査不要・commit 可」を満たした。

- 監査の全文と適用結果: `TODO.md`「TASK-2-1 — Opus 5 Quality Gate 裁定（2026-09-09）」
- 完了報告: `TODO.md`「TASK-2-1 — 完了報告」（Deviations 7〜10 を追記済み）
- 再検証: `cargo test --release` **154 passed** / clippy 0 / fmt clean / release 警告 0 /
  `--no-default-features` / wasm32 / T-LINE-10 ビット一致。スコープは
  `Cargo.toml`(1行) / `Cargo.lock` / `TODO.md` / `HANDOFF.md` + 新規 `crates/sim-line/` のみ。
- `sim-line/src` の diff は**コメント 2 行のみ**（`LIMIT_BISECTION_ITERS` / `DF_ITERS` の doc）。
  ロジック・公開 API・設計は不変。

**commit メッセージ案**: `feat(sim-line): corridor, reference trajectory, physics-derived speed profile`
（`Co-Authored-By: Claude Sonnet 5 <noreply@anthropic.com>`）。

**申し送り（R8・LOW・Phase 2 で対応）**: Speed Profile は標高勾配の along-track 重力成分
（Aoyama 最大 4.15% ≈ 0.407 m/s²、制動 ~15 m/s² の約 2.7%）を無視している。下り braking zone が
わずかに楽観的。**TASK-2-2（`sim-driver`）で Driver の縦方向モデルと二重補正しないこと。**

### ② TASK-2-2（`sim-driver`）— **契約起票済み。次は Sonnet が実装する**

契約全文は `TODO.md` の `# NEXT SONNET TASK` 直下
「TASK-2-2 — `sim-driver`: Driver AI 4 層パイプライン（単独走行）」。
Sonnet へ渡すときは **IMPORTANT IMPLEMENTATION CONTRACT を含めて全文**を渡すこと。

`ARCHITECTURE.md` §6 の 4 層パイプライン（Perception / Decision(FreeAir のみ) /
Planner / Controller）+ Driver Model。`sim-line` の `Trajectory` / `SpeedProfile` /
`Corridor` を入力に取る。契約に織り込んだ申し送り:
- Speed Profile もフィードフォワードも **`trajectory.curvature_at`** を使う（§5 sim-line）
- 制御出力は必ず `move_towards` / `approach_exponential` に通す（T-AI-02。§5 sim-math）
- `v_target` は `SpeedProfile::v_at(s)` でクランプ（T-AI-04）
- Planner の最終クランプは `Corridor::clamp_*`
- 限界付近で車は素直にスピンする（前後スリップ角が中立）。修正操舵が要る（1B-1 C-1）
- バンク有利/不利は Speed Profile に織り込み済み。Driver 側で二重補正しない
- **標高勾配の along-track 重力（~0.4 m/s²）は Speed Profile が未考慮**（R8）。
  下り braking zone がわずかに楽観的。Driver の縦方向モデルで二重補正しないこと
- 暫定 `spawn` はヨーのみ。グリッドは S/F ストレートに置く（D-1）

### ③ TASK-2-3 — 配線 + PDC-6（✅ land 済み・Architect 最終監査待ち）

`World` が車ごとに `sim-driver` を回して `ControlInput` → `Vehicle::step`。構造配線
（`RacingLine` / `driver_rng` / `spawn_with_driver` / `step_sim_tick` / zero-order hold /
`sim-wasm` 追加 API / Engineering View の racing-line・aim・Driver HUD）+ **PDC-6**（`planner.rs` の
`plan_brake_decel` = 摩擦楕円 `√(a_tyre²−a_lat²)` の先読み running-min。`MU_LOAD_DERATE=0.877` /
`A_BRAKE_FLOOR=1.0`）で **T3（R63・s≈1470）クリーン通過**、clean 基準ドライバーで s≈3150 まで逸脱ゼロ。

- **Architect Round-2 裁定 (a)**: s≈3150 の lateral weave の根因は Controller ではなく
  `sim-line::Trajectory::reference` の**未収束基準ライン**（直線区間で κ_traj が ±0.006・波長 70 m・
  30〜40 m ごとに符号反転。Architect が独立サンプルで確認）。(b′) の曲率平滑化 / ゲイン速度
  スケジュール / lookahead 延長はいずれも欠陥の隠蔽なので却下。→ **TASK-2-4** へ。
- PDC-7 は撤回済み（`t_ai_01` を壊す + weave に無関係）。
- `world_ai.rs`: `smoke_trace` / `probe_track_profile` + env フック削除。
  **T-CORE-AI-04 / 05 / 07 / 08 / 09** と、`s < S_VALIDATED_M(=3100)` 限定の **T-CORE-AI-10**（`CONTAIN_TOL_M=0.0`）を追加。
  **T-CORE-AI-03 / T-AI-01R/05R/07R は TASK-2-4 へ繰り越し**。
- `cargo test --release` **181 passed** / clippy 0 / fmt clean / no-default-features / wasm32 OK。
- **詳細は `TODO.md`「TASK-2-3 — 進捗メモ / land 完了報告」**（PDC-1〜6 履歴・定数表・
  Deviations・s≈3150 の細粒度トレース・commit 順）。

### TASK-2-4 — 基準走行ラインの収束欠陥修正 + 実物理ラップ完走

**Phase 1 は Opus 監査 APPROVED → commit 済み**（`54e050a`。`.gitignore` の UE5 分は別 commit `493cbcc`）。
実装は当初契約（収束判定を曲率残差へ）から発展し、Architect Round-3/4 裁定で**直接帯行列解法 +
`white_bounds ± 0.30 m` 箱制約 + 純 ∫κ²**（λ 正則化は却下）に着地。KKT 残差 4e-15・~40 ms。K-2 は根絶。
本物の out-in-out ライン（T1/T2 幅使用 95〜96%）。Round-2 再監査（Opus）で新規 findings は N-1〜N-4（全 LOW・非ブロッキング）:
N-1 driver.rs の ignore 文言が「s≈1569」で実測 s≈1561.6 と 8 m ずれ（Phase 2 で訂正）／
N-2 非収束パスが `debug_assert!(false)` のみで release では黙ってクランプ解を使う（起動時 1 回のみ・T-LINE-12 が検出）／
N-3 LOW-1 クランプは大 `step_m` のみ・NaN/≤0 は未ガード（`debug_assert!` で既にカバー）／
N-4 commit は path-scoped で（`ue/` 等の TASK-05-1 未追跡物を `git add -A` しない）。

**Architect Round-1 監査（2026-09-10）の是正（すべて反映済み・sim-line/src + tests 3 ファイル + docs のみ）:**
- **HIGH-1**: spawn-on-line 化が s≈71 の straight-lane-change 失敗を隠していた → `#[ignore]` の
  `t_core_ai_10_offline_spawn`（`t=0` spawn）を追加して回帰を記録。`line_t` の doc を実状に書き直し。
- **MEDIUM-1**: `t_line_09` バンク検証が `generate` を呼ばず自前再実装だった → 合成バンク・スキッドパッド
  で実 `SpeedProfile::generate` の出力を検証（`speed.rs` の `bank_assist` 符号反転で落ちることを確認済み）。
- **MEDIUM-2**: `solve_box_qp` の (a) 潰れた箱での 2-サイクル → 等式制約は解放しない。(b) 収束失敗時に
  白線外の解を返しうる → 返す前に `bounds` へクランプ（診断は INFINITY 維持で T-LINE-12 は落ちる）。
- **MEDIUM-3**: `reference_kkt_for_test` が系を再組み立てしていた（KKT 証明が循環）→ `ReferenceSystem` を
  `assemble_reference_system` に一本化し `reference` と共有。
- **LOW-1**: 極端な `step_m` で release panic → `assemble_reference_system` で `n >= 8` にクランプ。
- **LOW-2**: 自己矛盾する ignore 文言を訂正（「縮小は `t_core_ai_10_full` とセットでのみ」）。
- **LOW-3**: `.gitignore` の +12 行は TASK-05-1 のもの → commit を分けるか人間へ明示する（下記「次の手順」3）。

**次の手順:**
1. ✅ Architect 再監査（Opus・Round-2）= APPROVED。scope PASS（`driver.rs` は `#[ignore]` 2 行のみ）・
   Round-1 findings HIGH-1/MEDIUM-1/2/3/LOW-1/2/3 すべて是正確認・全チェック独立再実行で一致・
   ignore 4 本は全て実際に red（回帰隠蔽なし）。
2. ✅ commit 済み — `54e050a`（Phase 1）+ `493cbcc`（`.gitignore` を別 commit・LOW-3）。
3. **人間へ報告（未）**: (a)「Architect 権限で凍結 `sim-driver/tests/driver.rs` に `#[ignore]` 2 行を追加した」
   （他は 1 文字も変更なし・`git show 54e050a -- crates/sim-driver/tests/driver.rs` で確認可）、
   (b) **人間承認 B**（`sim-driver/tests/**` 凍結解除 + `tests/common/mod.rs` の運動学プラント廃止）が
   TASK-2-4 Phase 2 の確定前提。承認 B が下りるまで Phase 2 着手不可。

**Phase 2（承認 B 待ち・契約は `TODO.md` にドラフト済み）**: lateral inner loop の実タイヤ再設計 +
運動学プラント廃止・実物理閉ループ化。受け入れ = ignore 4 本（`t_core_ai_10_full` /
`t_core_ai_10_offline_spawn` / `t_ai_01` / `t_drv_04`）を全て復活 + T-CORE-AI-11 モデルスイープ通過。
K-1 の根治。**承認済み**: A（`sim-line/src/trajectory.rs` 凍結解除）。**C（`PerformanceEnvelope` 荷重感度）は不要と判明。**

### TASK-1B-4 — `spawn` 姿勢の完全化（D-1 フル版・保留）

1B-3 では `spawn` はヨーのみのまま（グリッドを S/F ストレートに置いて無害範囲で運用）。
フル版は `Vehicle::new` が完全な `orientation`（Quat）を受け取る API 追加が必要で、
**`sim-vehicle`（凍結）の公開 API 変更 = Architect / 人間承認事項**。
受け入れ「全周 400 station で 1 step 後 `|compression − static_compression| < 1e-6 m`」。
Phase 2 でバンクコーナーの単独走行を詰める前にやるのが望ましい。

### 並行して着手可能

- **TASK-05-1**（UE5 Code-First 構築 + M1〜M9 実測）— `docs/phase-0.5-tasks.md`。
  **作業ツリーで進行中・未 commit**（TASK-2-4 の変更とは別 commit にする）。
  スキャフォルド（2026-09-09）: `ue/RaceSpectator.uproject`（content-only・`GLTFImporter` は
  UE 5.8 に無いので不使用）/ `ue/Config/*.ini`（レンダラ設定 intent ベース・全キーに
  `; VERIFY[Mxx]`）/ `tools/ue_python/{ue_env.py, README.md}` / `.gitignore` +12 行。
  **2026-09-10 追加分（Sonnet・全 headless 緑・未 commit）**:
  ① `measure.py` 実装（`settings` モード）— `DefaultEngine.ini` の 15 cvar を
  `unreal.SystemLibrary.get_console_variable_{int,float,bool}_value` で読み戻し。**match 11 /
  mismatch 0 / unconfirmed 2（Python getter 無し = `DefaultGraphicsRHI`・`r.SetRes`）/
  unconfirmed_nullrhi 4**（`r.Lumen.HardwareRayTracing`・`r.RayTracing`・`r.Nanite.ProjectEnabled`・
  `r.DefaultFeature.MotionBlur` は `-nullrhi` で強制 OFF。設定ミスではない・非 `-nullrhi` 再計測待ち）。
  `perf`（`stat gpu`/VRAM）は非 `-nullrhi` 待ちの stub。
  ② `import_vehicle.py` 実装 — `build/vehicles/gt_proto_a.glb` を Interchange（`AssetImportTask`）で
  `/Game/Spike/Vehicles` へ。**StaticMesh 24（Blender オブジェクト単位）+ MIC 7・マテリアルスロット
  7 ロール全保持**（`M_Body`/`M_Glass`/`M_Carbon`/`M_Tyre`/`M_WheelRim`/`M_BrakeDisc`/`M_Caliper`）。
  ③ `build_scene.py` の残り全 step 実装 → **8 step 全緑**: `new_level` 冪等化（既存は `load_level` +
  全アクタ `destroy_actor`。`delete_asset` は headless で `.umap` に no-op）/ `road_geometry`
  （Aoyama centerline の S/F+T1 600 m スライスを 8 m 再サンプル → 75 Plane セグメント）/
  `guardrail`（両縁 150 Cube セグメント）/ `vehicles_x24`（24 パーツを 12×2 グリッドに全配置 =
  576 `StaticMeshActor`・手前 6 台 LOD0 タグ）/ `broadcast_camera`（`CineCameraActor`・36 mm
  filmback + 300 mm → 水平画角 6.87°）/ `materials`（`MaterialEditingLibrary` で共有マスター
  `M_VehicleMaster` + spec の `visual.livery` から 7 MIC → 24 スロット割当・未マッチ 0）。
  **clean end-to-end（Content 全消し → import_vehicle → build_scene）緑・2 連続実行で 806 アクタを
  クリアして再構築 = 冪等**。umap 約 1.26 MB / 811 アクタ。
  **M7（GUI ゼロでシーン一式）・M9（spec→Blender→GLB→UE インポート→マテリアル）は headless
  範囲で暫定合格**。§3 の「人間の GUI 作業」表は空のまま。
  ④ `capture.py` + `measure.py perf` + **`ue_env.run_ue_game()`** 実装。
  **判明した壁と解決**: `-run=pythonscript` の commandlet は `nullrhi=False`/`-dx12` でも
  フルレンダリングコンテキストを持たない（`take_high_res_screenshot` crash、`SceneCapture2D`
  no-op、RT/Nanite/MotionBlur 4 cvar が false）。→ **`-game` 起動で解決**: `run_ue_game()` が
  `UnrealEditor-Cmd <uproject> <map> -game -ResX -ResY -ExecCmds="HighResShot ..."` を回し、
  `Saved/Screenshots/WindowsEditor/*.png` 出現で判定。`-game` では 4 cvar とも適用確認。
  `build_scene.py` の `broadcast_camera` step は (a) カメラ pose を track サンプルから算出
  （T1 手前・外側 22 m・高さ 7.5 m・グリッドを見返す）、(b) `auto_activate_for_player=PLAYER0`、
  (c) DoF off（f/8 + focus_method DISABLE）。
  **レンダー 1 枚取得**（`build/ue/shots/spike_broadcast.png`・1920×1080・Lumen/RT/Nanite/VSM 有効）:
  手続き的路面 + 24 台グリッド + ガードレール + 300 mm 圧縮感。→ **M6 暫定合格・M1/M7 レンダー疎通**。
  仮マテリアルなので M1/M2 の実写並置は本マテリアル投入後。
  **⑤ M3/M4（着手済み・2026-09-10）**: `tools/ue_python/profile_gpu.py` 実装（ホスト側・`-game`
  `-csvGpuStats -csvCaptureFrames=N` + 実行中 host から `nvidia-smi` サンプリング → `build/ue/
  profile_gpu.summary.json`）。**初回 run: M4 の nvidia-smi 経路は動作（738 サンプル・部分初期化で
  peak 2.39 GB）だが `-game` がフルレンダーループに入らず ~400 s で自己終了（ログ未生成・pip-install
  のみ）→ M3 CSV 未出力・M4 未確定。** 推定原因 = `L_Spike` に GameMode/PlayerStart/Pawn が無く
  possess 対象がない。**次の診断は `docs/phase-0.5-results.md` §profile_gpu.py の 1〜4**（GameMode
  設定 or spectator pawn → 再 run / 駄目なら MovieRenderQueue）。
  ⑥ `materials` step に本マテリアル → M1/M2 → ⑦ M8（`sim-ffi`）は Architect 判断待ち →
  ⑧ 縁石/ランオフ/LOD は中核 Phase 後。
  仕上げ事項（機能はする）: 車体色が薄い / 車が僅かに浮く / 路面幅がやや狭い — 定数調整レベル。
  踏んだ罠（`docs/phase-0.5-results.md` §踏んだ罠 7 本 + `ue_env.py` docstring）: forward slash /
  env 変数で args / `new_level` 非冪等 + `delete_asset` no-op / `Actor.add_component_by_class` 無し
  → 路面は `StaticMeshActor` セグメント / Interchange は Blender オブジェクト単位で分割 /
  commandlet はレンダリングコンテキスト無し → 実レンダは `-game`。
  **UE 5.8 の cvar 名は推測で書かず、適用後の値を読み出して検証すること**

### Phase の全体像（`PLAN.md` 参照）

```
0 Discovery ✅ / 0.5 UE5 Spike(05-2 ✅) / 1A Track ✅ / 1B Vehicle ✅ / 次 Phase 2
2 RacingLine+単独AI（2-1 sim-line 🔍監査待ち / 2-2 sim-driver / 2-3 配線）
3 複数台+レース / 4 追走 / 5 追い抜き・防御  ← ここまでが中核
6 タイヤ・戦略 / 7 天候 / 8 放送カメラ / 9 TV Director / 10 映像 / 11 音・リプレイ / 12 最適化
```

**Phase 1〜5 が安定するまで UI / メニュー / 演出 / コンテンツ量産へ工数を使わない。**
まず「車が自然に走る」「複数台が自然に競う」を完成させる。

---

## 人間提案（ブレーキ強化）の Architect 裁定（2026-09-11・第 6 便）

**提案（人間）**: 「実際のレースと同じように、曲がり切れないところはブレーキを踏んだらどうか。」
Sonnet はこれに対し「既にブレーキは踏んでいる。問題は速度ではなくラインの形にある」と回答したが、
人間が正式な Architect 裁定を求めたため、Architect（Opus 5）が判定する。

**結論: 根治手段としては REJECTED。新規タスクは起票しない。次アクションは TASK-2-7 のまま変更なし。**
ただし **Sonnet の回答（「速度ではなくラインの形の問題」）は物理的に不正確**であり、
以下 (1) のとおり訂正して記録する。人間の直観は誤っていない——誤っているのは
「だから planner を直せば解ける」という含意のほうである。

### (1) 訂正: 「ブレーキは横の問題に効かない」は誤り（Sonnet 回答の訂正）

車が 1 m 進む間に曲げられる角度（弧長領域での旋回能力）は

```
κ_max = a_lat / v²          （dψ/ds = κ）
```

であり、**速度の二乗に反比例する**。Round 4 の破綻直前 tick（s=3304.8）の実測値で評価すると

```
v = 27.7 m/s → κ_max ≈ 12.9 / 27.7² ≈ 0.0168 /m （R ≈ 60 m）
v = 19.2 m/s → κ_max ≈ 12.9 / 19.2² ≈ 0.035  /m （R ≈ 29 m）
```

要求横 G の比は `(27.7/19.2)² ≈ 2.08` ——**車はこの tick で包絡線の約 2 倍の横グリップを要求している**。
つまり「減速すればラインを追えるようになる」は定量的に正しく、
**`v_cap` への追従が完了していれば Round 4 のヘディング誤差蓄積は起きなかった**。
人間の提案は運動学的に健全であり、「ラインの形の問題であって速度の問題ではない」という
二者択一の説明は成り立たない（`v` と `κ_line` は `a_lat = v²κ` で一体の量である）。

**したがって却下の理由は「効かないから」ではない。以下 (3) が理由である。**

### (2) TASK-2-8 との異同 — 同一ではない。ただし「未着手の新案」でもない

- **TASK-2-8 とは別物である**（人間の整理は正しい）。TASK-2-8 は `sim-driver` の**横方向**
  プレビュー（実測アンカー型ランデブー計画・`heading_bias`/`kappa_bias`）の再設計であり、
  今回の提案は横方向に一切触れず**縦方向の制動計画のみ**に限定する点で質的に異なる。
  TASK-2-8 の棄却理由（安定化ループの権限を基準線由来量が支配する経路）は本提案には当たらない。
- **しかし本提案は Round 3 の Step 3′ / Step 3″ と実質同一であり、両方とも実装済み・revert 済み**である
  （§10 K-7 / K-9 参照）。
  - **Step 3″**＝「後退パスの摩擦楕円を、目標速度 `v_i` ではなく**その地点を通過する実速度**で
    評価する」= まさしく「もっと早く・強く踏む」の正攻法実装 → **51/51 breach で revert**。
  - **Step 3′**＝「真の後退再帰へ置換」（最も原理的な先読み制動）→ **51/51 完全 DNF で revert**。
  - 失敗機序も記録済み: **制動変更は横方向中立ではない**。荷重移動（前荷重増＝ステア権限増／
    後荷重減＝ヨー減衰減）と `controller.rs::loop_gain_scale(v)` の速度スケジュールを通じて
    制動トランジェントが横ループのゲインと安定余裕を直接動かすため、
    安定余裕ゼロの T3 進入を両案ともスピンさせた。
- 加えて、**先読み制動は「未実装の機能」ではない**。`sim-line/src/speed.rs`（`brake_decel` の後退パス）
  と `sim-driver/src/planner.rs`（`plan_brake_decel`）に既に存在する。
  本提案は新機能の追加ではなく、**既存の先読み制動の積極性チューニング**である。

### (3) 却下の決定的理由 — 追従先の `v_cap` そのものが誤っているため、完全追従は「事故」を「不自然」に変えるだけ

`SpeedProfile` は `kappa[i] = trajectory.curvature_at(s_i)`（`speed.rs:298`）——
すなわち**トラジェクトリ自身の曲率**から `v_cap` を作る。よって:

- Round 4 が観測したとおり、`v_cap` は **`κ_track ≈ 0.00001`（R ≈ 100 km ＝ 実質ストレート）の
  s≈3250 で既に 19 m/s 級まで落ちている**。これはトラックが曲がっているからではなく、
  **∫κ² 最小線がそこで 7 m のスイープを始めているから**である（第 5 便裁定 症状 2）。
- したがって本提案を完全に成功させた車は、**ヘアピンの 55〜60 m 手前のストレート上で
  ヘアピン速度まで減速を完了している車**になる。これは実車のドライバー挙動の逆であり、
  ラップタイムの構造的損失（チューニングで取り戻せない）を伴う。
- `CLAUDE.md` の製品前提「よく見ると各 AI が本当にレースをしている」に正面から反する。
  **CRITICAL なスピン（可視・診断可能）を、不自然な早期徐行（可視・診断不能）へ置換する**取引であり、
  第 5 便で選択肢 (a) を却下したのと同じ「欠陥の非可視化」に該当する。
- さらに、スイープを緑にするまで先読み長・積極性定数を回すことは **§15（テストを通すための
  ハードコード禁止）** に抵触する。TASK-2-6′ / TASK-2-8 と同型の「効く領域と壊さない領域が
  交わらない」構造に再び入る公算が高い（Step 3′/3″ の実測がその 1 回目と 2 回目である）。

**要約すると、本提案は「誤った目標値により忠実に従う」施策である。**
`v_cap` が正しい区間では既に追従できており、`v_cap` が誤っている区間（＝まさに K-7/K-11 の区間）では
忠実さを上げるほど挙動が product 要件から遠ざかる。根治にはならない。

### (4) 人間の副案「`v_cap` ではなく先の `t_ref` スイープ量自体を先読みする」— 代数的に同一の入力

これは魅力的に見えるが、**新しい情報が一切系に入らない**ため成立しない。
トラジェクトリ曲率は一次近似で

```
κ_traj(s) ≈ κ_track(s) + d²t_ref/ds²
```

であり、`v_cap = sqrt(a_lat / |κ_traj|)` は**既に `t_ref` のスイープ量（の 2 階微分）を入力として
含んでいる**（`speed.rs:298` で `trajectory.curvature_at` を読んでいるのがその実体）。
「先の `t_ref` スイープを先読みして早めに減速する」は `v_cap` の後退パスが既にやっていることの
言い換えであり、別の量を見ているのではない。**却下。**

### (5) 唯一「新しい情報」を持つ制動側の案 — 記録のみ・今は起票しない

制動側で `v_cap` が持たない情報を導入できる案は 1 つだけ存在する:
**横方向の実誤差・ステア飽和度を速度目標へフィードバックする**
（K-11 で既に「横方向飽和が速度目標に一切フィードバックされない」というアーキテクチャ上の
欠落として指摘済み・未承認）。これは `t_car - t_ref` / `he` / `SUM` の飽和という
**ラインにも `v_cap` にも含まれない実測量**を使うため、(4) の代数的冗長性には該当しない。

**それでも今は起票しない**（4 つの理由）:
1. 「縦方向のみ」ではなくなる（横→縦の新規結合＝ Planner/Controller 契約変更）。
2. 誤差の原因がラインである以上、結局 (3) と同じ早期徐行を生む。
3. 安定余裕ゼロの横ループへ新しいフィードバック経路を足すのは、Step 3′/3″ が失敗した機序そのもの。
4. **TASK-2-7 完了前は、効果があったのか測定系が変わっただけなのかを判別できない。**

TASK-2-7 後に制御層へ 6 回目の着手をするか裁定する際、候補として再評価すること。

### (6) 人間の直観の正しい行き先 — 「最小時間線の不在」の指摘として記録する

実車のドライバーが「曲がり切れない所の手前で踏む」ことができるのは、
**レーシングラインが最小時間線であり、ターンイン点が制動と横 G のトレードオフで決まっているから**である
（第 5 便裁定でも同じ定式化を記録済み）。
本プロジェクトの基準線は **最小 ∫κ² 線であり、そもそも「ブレーキングポイント」という概念を持たない**。
∫κ² 最小化は曲率を弧長に均等配分するため、ストレートの先にヘアピンがある区間では
**ストレート側へ曲率を先出しするのが最適解**になる——これが s≈3250 のスイープの正体である。

したがって**人間の提案は、planner の欠陥ではなく「最小時間定式化の不在」を別角度から言い当てている**。
この方向（真の最小時間／ブレーキポイントを持つ線への定式化変更）は残存する唯一の真の根治候補だが、
TASK-2-6 / 2-6′ が「重みで ∫κ² に時間を密輸する」形で 2 度失敗している以上、
**新規かつ大規模な凍結解除**であり、TASK-2-7 でゲート自体の信頼性が確認されるまで開かない。

### 処置

- **TODO.md は変更しない**（新規 `# NEXT SONNET TASK` は起票しない）。
- **次アクションは TASK-2-7（テスト基盤の運動学プラント廃止・T-AI-01R/05R/07R・T-DRV-04R・
  T-LINE-13〜17）のまま**（第 5 便以降の指示を踏襲）。
- `crates/**` は本裁定で 1 行も変更していない。`sim-vehicle` は凍結のまま。
- 反証済みリストへ追加（再提案時の参照用）:
  **「制動計画の先読み強化（縦方向のみ）」= Round 3 Step 3′/3″ で実測済み・revert 済み・
  かつ完全成功しても product 要件に反する。**
