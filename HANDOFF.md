# HANDOFF.md — 現在状態

更新: 2026-11-25。作業場所: C:\AI\App_Dev\Racing。過去の全文は Git（`git show 7d679ff:HANDOFF.md`）。
整理前の状態はタグ `pre-cleanup-2026-11-25`。

## 再開点

**コード全体のレビューと追い抜きの新しい案は [docs/overtaking-v3-step8.md](docs/overtaking-v3-step8.md)。** 要点:
- **D1（最重要、凍結 `sim-vehicle`）**: タイヤの複合スリップの式が、駆動中の小さなスリップ角で横力をほぼ失う。全車が直線で常に蛇行し（±0.2 m、横 0.5 G、1.3 s 周期）、横に出るとトラクション上限でアクセルが切れて 2〜4 m 失う。正しい形（similarity）に替える実験で蛇行は消えた。実験は戻してある（[差分](docs/evidence/overtaking-v3/tyre-combined-slip-experiment.diff)）。直すだけでは抜きは増えない（26 分 4 レースで 1 対 5）。コースアウトは増える（A2 のミスの大きさの再調整が必要とみている。未調査）。
- **D2**: 攻撃の判断が「直線での接近速度」「引き返せる保証」「ターンインでミラー」を求める。限界ブレーキで内側に入ると頂点までにヘアピンで +7 m、T2 で +4 m（新しいタイヤ、単独走行の測定）。
- 次の順番: **T1 タイヤ → F1 と F1b → 内側の得（D4）の確認 → B4 ブレーキでの飛び込み（頂点での位置の予測で決める）→ B5 譲る・守る → 予選順のグリッド**。契約を書いてから実装する。
- 以前の「物理的に届かない」系の結論（v2 F2、v3 段階 2・7）は欠陥のあるタイヤでの測定。やり直す。

状態:
- F1（直線全開、`set_flat_out_straights_enabled`、既定オフ）の受け入れは不合格（step7 §13）。F1b が先。
- F-U はミスなしで測る（ユーザー判断 2026-11-25）。4.20 s で合格。
- 攻撃は既定オフ（ユーザーが決める）。コーナーのミスは既定オン。
- A3（スタート）の未完は `wip/a3-starts`。
- ユーザーの判断待ち: 接触の行に横の接触と押し出しを数えるか（推奨: はい）、基準 12 で落とした確認を戻すか、demo の 60 s の停止判定、削除の確認（下）。

## コードの整理（2026-11-25、ac1aa7b）

- 約 17,900 行を削除: 使わない診断テスト、置き換え済みの harness（TASK-4-9、Stage C、stage 0、skill probe）、死んだコード（圧力ミスの旧スイッチ、決定に使われない V 予測とブレーキ観測、棄却済みの速度重み付きラインとそのテスト、使われない列挙子）。レースはビット一致（3 本）、test-fast 888 合格。
- **未実施（権限の確認で止まった。ユーザーの確認待ち）**: `docs/evidence/` の過去の生ログ、終わった結果文書、一回きりのツール、`target/` の古い走行記録、`equiv_fix4.txt`（空）、`.claude/worktrees` の 3 つ。

## 手順と道具

- テスト: `python -I tools/test-fast.py`（約 3 分）。受け入れ: `WORKSPACE=1 PERF=none FAILFAST=0 sh tools/accept-run.sh target/<dir> 16`（約 45 分、F1 は `PB2_FLATOUT=1`）。形は [acceptance-option-2](docs/acceptance-option-2.md)（26 本）。
- 探索: ビルド済み `pb2_acceptance` の exe をコピーして `PB2_6C_OUT=<dir> PB2_FLATOUT=1 PB2_ATTACK=0/1 PB2_TICKS=93600 SIM_THREADS=2 PB2_6C_RUN=n,all <exe> pb2_6c_run --ignored --exact --nocapture`（4〜8 本並列で 4〜7 分）。計測は `PB2_FIELD_TRACE`、`PB2_BIND_TRACE`、`PB2_LEDGER`、`PB2_REFUSE_MAP`。
- 測定テスト: `crates/sim-core/tests/overtaking_placed.rs`（`ceiling_on_the_straight`、`braking_use`、`dive_gain`、`weave`）。
- 集計: `tools/overtaking_{linepasses,encounters,consistency,opportunity,strategy}.py`。実データは IMSA のタイムカードをブラウザ内で読むだけ（保存しない）。
- 画面: `.claude/launch.json` の `engineering-view`（<http://localhost:8080/view-engineering/>、`tools/serve_view.py`）。

## 受け入れ済みの範囲（契約）

- Phase 4: [青旗](docs/phase-4-blue-flag.md)、[B2](docs/phase-4-blue-flag-b2-hybrid.md)、[回避](docs/phase-4-traffic-avoidance.md)、[後流](docs/phase-4-aero-wake.md)。S-02 は円形条件だけの PASS。
- 6A タイヤ・燃料: [契約](docs/phase-6-tyres-fuel.md)。6B ピット: [手順](docs/phase-6b-pit-procedure.md)。6C 戦略: [契約](docs/phase-6c-strategy.md)。6D 表示: [契約](docs/phase-6d-viewer-wiring.md)。止まった車: [契約](docs/stopped-car-on-track.md)。REJOIN: [契約](docs/rejoin-fix.md)。予測による安全: [契約](docs/predictive-safety.md)。横の制御: [再設計](docs/lateral-controller-redesign.md)。
- 追い抜き v3: [計画](docs/overtaking-v3-plan.md)、A1 [step4](docs/overtaking-v3-step4.md)、A2 と事故の基準 [step5](docs/overtaking-v3-step5.md)、B1 [step7](docs/overtaking-v3-step7.md)。
- 各受け入れの不合格行・緩めた基準は契約と Git の HANDOFF に記録済み（合格に書き換えない）。

## 保持する境界

- `sim-vehicle` と `sim-driver` は凍結。変更は Opus の契約と監査 1 回。
- sim-race は sim-math / sim-track だけに依存。旗の翻訳は配線層。写しの配線（sim-session と tests/phase6b、blue_flag_stage_c、runner）は二重なので、変えたら `pb2_session_equivalence` を通す。
- 数学関数は `sim_math::DetMath`（ネイティブと WASM が同じビット。clippy が監視）。
- `DriverMode` の番号は画面の表示名と対応するので変えない。
- M-B/F-4-7-15 は回避無効限定の既知制約（再オープン条件は Git の TODO）。グリップ低下を伴わない剛性低下（天候）は Phase 7。
- TASK-05-1（UE）は暫定受け入れ、M2/M5 は Phase 8。

## Git

master。push しない。reset/rebase しない。
