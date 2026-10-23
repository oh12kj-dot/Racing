# TODO.md — 現在実行するタスク

更新: 2026-10-23。まず[HANDOFF](HANDOFF.md)を読む。
現在: Phase4 / TASK-4-8 B2。A/B1実装済み。
[有限観測](docs/phase-4-blue-flag-forward-settling-results.md)は2,503,008候補の全件照合と全6出力の未改変SHA256再現まで完了。
B2未凍結/未実装、reserved-C2-ownershipは未証明。[限定判断](docs/phase-4-blue-flag-forward-settling-judgment.md)を次の設計入口とする。
過去の全文・裁定はGit ced4d8e:TODO.mdに保存。

## TASK-4-8 — 次の作業

- [x] 端点・非逆転・範囲を境界接触まで証明できるoffset表現と実評価器の契約を設計 → [R5B契約](docs/phase-4-blue-flag-offset-representation.md)。
- [ ] R5B test-only実装と合成検証（下記 NEXT SONNET TASK）。
- [ ] R5Bで同一母集団・16対の新規日付付き事前登録 → 有限観測。
- [ ] 合成scalar/envelopeとproduction whole-footprint投影のinterval enclosureを成立させる。
- [ ] 幾何/完全遅延traffic/到達可能不確実性/有限hold/authority数値を含むB2閉ループ契約固定。
- [ ] B2 production退避・旗生成配線実装と検証。
- [ ] Stage C事前登録・長時間受け入れ。その後TASK-4-9統合受け入れ。

契約: [Blue Flag](docs/phase-4-blue-flag.md)、[保持する事前登録](docs/phase-4-blue-flag-forward-settling.md)。
uniform評価誤差boundで端点接触を証明できない問題と、実際の丸めterminal逆転を混同しない。
scalar/world-body証明不足をサンプルPASSで埋めず、過去の範囲/閾値/asset/seed/数値予算を結果に合わせて変更しない。
全幾何証明・B2凍結・TASK-4-8完了は未達。

# NEXT SONNET TASK

[R5B契約](docs/phase-4-blue-flag-offset-representation.md)をcfg(test, observation)限定で実装する（sim-driver内、blue_flag_settling.rsの隣に新module）。

IMPORTANT IMPLEMENTATION CONTRACT:
- 制御点はP0=y、P3=P4=P5=Yをbitwise copy。P1/P2のみ契約の固定演算順で計算。
- 証明は二進64比較のみ（σ(P1−P0)>0, σ(P2−P1)≥0, σ(P3−P2)≥0）。負勾配epsilon禁止。
- 評価器はclamp付きlerpのde Casteljau、s≥S+Hで(Y,0,0)を厳密返却、FMA不使用。
- J1/J2は厳密計算（error-free transformまたはPython Fraction照合）、閾値1e−10は導関数連続性のみ。
- interval enclose(u0,u1)はnext_down/next_upで外向き丸め、確定事実との交差のみ許可。
- production Driver/Planner/OffsetPath/RNG/物理/順位/各gateは変更しない。既存観測の定数・結果を変更しない。asset runはしない。
- 検証: 契約のVerification plan全項目、release sim-driver targeted tests、fmt、clippy -D warnings、git diff --check。

## M-B / F-4-7-15 再評価

REJECTED。回避無効の回帰/比較構成限定の既知制約。製品既定の回避有効では是正根拠なし。
再オープンは、回避有効でcontactが発生し、以下3条件すべてを満たす場合のみ:

1. egoのmodeがFollowingでない、またはF-1 gapがNone。
2. 前走車がtrajectory座標系で同一レーン内。
3. いずれの4-x hazardも立っていない。

H′とS-08の回避有効行列が監視役。perception再設計や回避無効側hash再基準化をBlue Flagへ混入させない。
詳細・却下案・48エピソード証拠はGit履歴の2026-09-29再評価記録を参照。

## 持ち越し

- S-02は[円形条件限定PASS](docs/phase-4-aero-wake-s02.md)。旧Aoyama診断は保持。
- TASK-05-1暫定受け入れ。[証拠](docs/phase-0.5-results.md)。M2/M5描画判定はPhase8。
- F1/F2/F4/バリア等はPhase4R。M-C/M-Dは非再現・除外。
- Phase5以降は[PLAN](PLAN.md)。未凍結Blue Flagを飛ばしてphase完了としない。
