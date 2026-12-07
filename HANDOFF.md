# HANDOFF.md — 現在状態

更新: 2026-12-07。作業場所: C:\AI\App_Dev\Racing。過去の全文は Git（`git show 7d679ff:HANDOFF.md`）。
整理前の状態はタグ `pre-cleanup-2026-11-25`。

## 再開点

**現在の実行・診断は [追い抜き診断](docs/overtaking-v3-diagnostics.md) と [TODO](TODO.md)。**
現行攻防の復帰・ラップ境界・譲り・セットアップの修正、および S1〜S4 を選択できる診断配線を実装。
S5 の調整値、S6、G1〜G3 は未完。短縮レースの結果は診断用。
**抜けない原因（2026-12-04、[診断](docs/overtaking-v3-diagnostics.md#抜けない原因の切り分け2026-12-04)）**: 1) 後車の通常の安全制御（車間維持・予測安全）が内側 3 m でもブレーキ区間の大半で効き、頂点までに 10〜15 m 失う（ヘアピンは安全制御なしなら全件で前を取れる）。2) T2・T3 は前車の制動の余り（P4）が小さい。3) 前車が譲らない（G1）。S5 の P4 は G2 なしでは抜く割合で合わせられない。**順番は P 行 → G2 → G1 → S5 → S6 → G3（ユーザー判断 2026-12-04）**。F1〜F7 は Opus 監査済み（APPROVED WITH NOTES、指摘は修正・記録済み）。
**G2/G1 の現状（2026-12-05）**: 改訂1〜4c と G1 を実装（ownership スイッチ、既定 off、off のダイジェスト不変）。改訂4（[契約](docs/overtaking-v3-g2.md)、[結果](docs/overtaking-v3-g2-result.md#amendment-4-4b-4c-2026-12-05-hairpin-first-failures-attributable)）: A 頂点で内側の境界に沿う区間は Gate G の向きの判定を外す、B 前車の制動が測れてから（18 tick）Go、C 中止後は戻るまで前車より遅く（不感帯をなくす）、4b 補正は残りの低速区間の割合だけ（観測済みの M には足さない）、4c 戻り待ちの譲りの速度上限が自車速度で下がり続ける不具合（レース12で全車停止）を修正。ヘアピンの接触 22→1、諦め 6→0。予測が正しくなると、2台の試験ではどのコーナーも取れない（前車の制動の余り P4 がないため。S5 で合わせる）。G2-1・G2-2・G2-4 不合格（レースで対の接触 33 対 10、コース外 33 対 15、うちレース12が 18・19）。診断: `OWN_DIAG=1`（2台の試験の1走ごとの記録）。次は TODO。
**現実的な2台試験（2026-12-05、ユーザー指示: 2台試験を続け、前車のロスと腕の差を入れる。実際より抜けてよい）**: [文書](docs/overtaking-v3-realistic.md)、`two_car_realistic`（ignored）。R1（速度ループを安定化経路の速度で）、R2（加速中の遅い車は異常扱いしない）、R3（車間則だけでは制動せず惰行）を ownership スイッチの裏で実装（off のダイジェスト不変、`Plan` の Debug は off で旧テキスト）。試験の土台の修正: スポーンをラインの向きに、ローリングスポーンはギア0で約0.6秒駆動なし→1.5秒手前から出し最初の90 tick は異常検知を止める（T3 は除く）。結果: ブレーキ開始時の差 0.2 秒未満が 30→202 走、抜き 1→17（全部ヘアピン）。T2・T3 は 0.1 秒未満でも抜けず、G2 の判定（no_go / give-up）が止めている。次: T2 の no_go と give-up を追う。90 tick 後に急制動の異常が残る走（約2.5秒）も直す。

**仕掛けが途中で止まる件（2026-12-07、[棚卸し Y・Z・Z2 節](docs/overtaking-inventory.md)）**: 最大の原因（ダイブの窓の通常の仕掛けに見込みの確認がない、216 回）は AO1 で 0。半分重なった全車停止は AA2 で解消。残る途中止まりは Go の後の諦め。その半分（42 回）は、交わりの判定が reach をかすめて交わる step が前に跳ぶ予測の欠陥で、MM1（交わりに余裕 0.4 m）+ MJ1（跳んだ交わりでは諦めない）で 2 回に減った。残りの多くは前車が予測より遅く止まった本当の負けで、諦めは正しい。自分の計画に偏りはない（−0.3 m に見えたのは認知の遅れ 0.2 s による見かけ）。全部オン（AO1 + AA2 + MM1 + MJ1、スイッチは既定オフ）: 抜き 52（元 42）、並ぶ前に終わる 64 %（元 81 %）、重い接触 / 抜き 0.29。不合格の行は 2 つ（五分五分の諦め 10 回を欠陥と数える定義 (b)、重い接触 0.29 > 0.25。増えた重い接触に Go の関与なし）で、**ユーザー決定（2026-12-07）: 推奨どおり**: (1) 五分五分の諦めは欠陥と数えない（欠陥は跳んだ交わりだけ。MJ1 は 2 回で合格）。(2) 重い接触はもう 4 本（計 8 本）回して判定し、8 本でも 0.25 を超えれば本当の問題として扱う。**8 本で合格**（追加 r2・r4・r5・r6 は 5 / 53、合計 20 / 105 = 0.190476）。MM1・MJ1 の独立レビューと修正差分の再レビューは合格。相手が後ろにいる tick を誤って数えていた MJ1 の計測カウンタを修正し、`sim-driver` のリリーステストは 429 合格、2 ignored。criterion 2 の接触は 3 本で 8 件、全部軽い。約 1,900 m の 5 件中、Abort 車が前は 3 件。r1 の速度制限解除と r3 の制限相手切替を再現。r1 は MM1・MJ1 オンでも同じ。r12 は接触相手への安全上限が早期から有効。r1・r3 の制限対象の離脱と復帰は予測横距離の閾値通過と確認。対象を限定した0.50秒保持で両接触は消えたが、r1 全車の重い接触は 1→3 件。汎用保持の短縮試験では r1・r3 の対象接触が消え、重い接触は各1→1件、抜きは4→5・4→4回。MM1・MJ1オンの8レースでは重い接触30→31、総抜き126→118。r2の1回の保持だけで重い接触0→3、r10も最初の保持だけで8→11。境界試験・独立レビュー合格。現条件は採用しない。r2は保持直前に後続車が接近、r10は同一ペアの接触終了48 tick後に保持。r1・r2の認知値を比較し、後方TTC 1秒以内かつ横重なりでは両者を区別できなかった。r2には約6.8 m後方の車が存在。近接距離を条件とする案は他走行への影響を含め未検証。詳細は棚卸し末尾。

**追い抜きの設計は [docs/overtaking-v3-design.md](docs/overtaking-v3-design.md)**（レビューの元は [step8](docs/overtaking-v3-step8.md)）。要点:
- **P1 タイヤ**（凍結）: 複合スリップの式が駆動中の横力を失う。全車が直線で蛇行、横に出ると 2〜4 m 失う（[差分](docs/evidence/overtaking-v3/tyre-combined-slip-experiment.diff)）。
- **P2 ラインの追従**（S0 で原因を特定）: 1 台だけでも計画ラインの外を最大 6.4 m 走る（正しいタイヤで 3.5 m）。S0 で原因を切り分ける。
- **P3 基準ライン**: 曲率最小のラインは遅い。時間で最適化した線で 1 周 2.3 秒速い（[実験の差分](docs/evidence/overtaking-v3/line-time-experiment.diff)、プロファイル計算 2.5 秒）。「内側が速い」のはこれと P2 の可能性。
- 正しいタイヤ＋速いラインの 2 台の実測（無視させた車、脚本の動き）: ヘアピンで譲った側の損 0.67〜0.90 秒（実際 0.78 秒）。土台だけでは抜きは増えない（26 分 4 レースで、攻撃なし 0、今の攻撃ありでは 25 で全部が相手の大きな遅れ）。
- 規則の原文（FIA 等）: 内側の車は「頂点の手前から頂点まで、前輪軸が相手のミラー以上」。今のコードはターンインでミラーを求める。
- 順番: **S1〜S4（済）→ P 行（予測の誤差）→ G2 飛び込む → G1 譲る → S5 → S6（26 レース）→ G3 守る → 26 レース**（2026-12-04 に変更）。スタート順はランダム（ユーザー判断 2026-11-25、予選なし）。今は 24 台の能力と枠が固定の種で、全レース同じ並び。レースの種で並べ替える小変更を S6 で入れる。
- **2 台の試作（終了、[結果](docs/overtaking-v3-prototype.md)）: 登録した行では不合格**（抜く割合が実際の約 1/3、ヘアピンのみ）。予測（ばらつき 0.67 m）と接触（10 回の抜きで 0 件）は合格。設計の変更点は結果文書。**車間 0.3 秒の調査は終了（[結果](docs/overtaking-v3-gap.md)）**: レースの車間分布は実データに近い（0.5 秒未満 14.7 % 対 16.9 %）。抜く割合を決めるのは「前の車の普段のブレーキと、抜く側の限界との差」（全員が限界まで飛び込むと 9.5 %、実際 8.4 %。前の車も限界の 97 % なら 0）。実レースの余りの大きさは未知で、S5 で実データに合わせて決める。**抜きの起き方（[結果](docs/overtaking-v3-mechanism.md)、2026-11-26）**: 実レースの抜きは「前の車が前の区間で遅れ、0.2 秒未満に詰めてから」起きる。スリップストリームは主役でない。シミュレーターは詰め方は実際と同じで、抜く動作と 0.2 秒未満の近さが足りない。抜き方 A（直線で並ぶ）は不採用。ブレーキの余りは車間別の抜ける割合（45/26/5.6/2.6/0.8 %）に合わせる。**土台に着手（ユーザー OK 2026-11-26）**: S1 タイヤ（`set_similarity_tyre_enabled`、既定オフ、[結果](docs/overtaking-v3-s1.md)、行 3 の 0.0101 の 1 点はユーザーが受け入れ 2026-11-26）、S0 原因特定（[結果](docs/overtaking-v3-s0.md)、操舵則が車体の向きを経路に合わせ、定常の横すべりを無視）、S2 追従（`set_line_tracking_enabled`、既定オフ、[結果](docs/overtaking-v3-s2.md)、外れ 4.8 → 1.2 m、全行合格）。S3 速いライン（`set_optimal_lines_enabled`、既定オフ、`baked_lines.rs`、[結果](docs/overtaking-v3-s3.md)）: 4 車種とも実走 2.4 秒速い。仕上げ 1 で実走 3.0-3.5 秒速い（確定）。仕上げ 2・3 は悪化して戻した。**行 4（ヘアピン内側 2 m が 0.067 秒速い）と行 5（外れ 1.25-1.68 m > 1.3）が 4 回とも不合格。ユーザーが不合格のまま受け入れ（2026-11-26）**。**S4（[結果](docs/overtaking-v3-s4.md)）**: F1 直線全開は既存。F1b ピット出口（`set_pit_return_check_enabled`、既定オフ）: 並ぶ・迫る車がいる間は横並びの間隔を保って減速。最初の案（譲りが外れる前提）は証拠で否定され修正 2 で合格。レース 10・12 は全項目合格、11 はレース終盤の別の接触で基準 4 不合格（S6 で確認）。次は S5 再調整。原因はライン探索でなく S2 操舵則（ヘアピン進入の切り遅れ +1.5 m）。S5 で全ライン焼き直し。
- 「物理的に届かない」系の過去の結論（v2 F2、v3 段階 2・7）は欠陥のある土台での測定。やり直す。

状態:
- F1（直線全開、`set_flat_out_straights_enabled`、既定オフ）の受け入れは不合格（step7 §13）。F1b が先。
- F-U はミスなしで測る（ユーザー判断 2026-11-25）。4.20 s で合格。
- 攻撃は既定オフ（ユーザーが決める）。コーナーのミスは既定オン。
- A3（スタート）の未完は `wip/a3-starts`。
- ユーザーの判断待ち: 接触の行に横の接触と押し出しを数えるか（推奨: はい）、基準 12 で落とした確認を戻すか、demo の 60 s の停止判定。

## コードの整理（2026-11-25、ac1aa7b）

- 約 17,900 行を削除: 使わない診断テスト、置き換え済みの harness（TASK-4-9、Stage C、stage 0、skill probe）、死んだコード（圧力ミスの旧スイッチ、決定に使われない V 予測とブレーキ観測、棄却済みの速度重み付きラインとそのテスト、使われない列挙子）。レースはビット一致（3 本）、test-fast 888 合格。
- 削除済み（ユーザー承認 2026-11-25）: 終わった結果文書、生ログ、一回きりのツール、`target/` の古い記録（19 → 6 GB）、作業コピー 3 つ。文書とツールはタグ `pre-cleanup-2026-11-25` から戻せる。`target/` の記録は戻せない。比較用に `pb2-accept-a2d`、`pb2-accept-f1`、`cleanup-ref` は残した。

## 手順と道具

- テスト: `python -I tools/test-fast.py`（約 3 分）。受け入れ: `WORKSPACE=1 PERF=none FAILFAST=0 sh tools/accept-run.sh target/<dir> 16`（約 45 分、F1 は `PB2_FLATOUT=1`）。形は [acceptance-option-2](docs/acceptance-option-2.md)（26 本）。
- 探索: ビルド済み `pb2_acceptance` の exe をコピーして `PB2_6C_OUT=<dir> PB2_FLATOUT=1 PB2_ATTACK=0/1 PB2_TICKS=93600 SIM_THREADS=2 PB2_6C_RUN=n,all <exe> pb2_6c_run --ignored --exact --nocapture`（4〜8 本並列で 4〜7 分）。計測は `PB2_FIELD_TRACE`、`PB2_BIND_TRACE`、`PB2_LEDGER`、`PB2_REFUSE_MAP`。
- 測定テスト: `crates/sim-core/tests/overtaking_placed.rs`（`ceiling_on_the_straight`、`braking_use`、`dive_gain`、`weave`、`two_car_dive`、`line_deviation`）。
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
