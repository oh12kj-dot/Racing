# TODO.md — 現在実行するタスク

更新: 2026-10-24。まず[HANDOFF](HANDOFF.md)を読む。
現在: Phase4 / TASK-4-8 B2。A/B1実装済み。
[有限観測](docs/phase-4-blue-flag-forward-settling-results.md)は2,503,008候補の全件照合と全6出力の未改変SHA256再現まで完了。
B2未凍結/未実装、reserved-C2-ownershipは未証明。[限定判断](docs/phase-4-blue-flag-forward-settling-judgment.md)を次の設計入口とする。
過去の全文・裁定はGit ced4d8e:TODO.mdに保存。

## TASK-4-8 — 次の作業

- [x] 端点・非逆転・範囲を境界接触まで証明できるoffset表現と実評価器の契約を設計 → [R5B契約](docs/phase-4-blue-flag-offset-representation.md)。
- [x] R5B test-only実装と合成検証（crates/sim-driver/src/blue_flag_r5b.rs、cfg(test, observation)）。
- [x] R5B algebra観測の事前登録 → [登録](docs/phase-4-blue-flag-r5b-observation.md)。
- [x] R5B algebra観測の実装・実行・結果文書 → [結果](docs/phase-4-blue-flag-r5b-results.md)。profile 3,084/7,392・候補1,042,920/2,503,008がR5B_PASS、全156,438探索に通過あり、乖離0。幾何証明ではない。
- [x] 合成scalar enclosure契約＋事前登録 → [契約](docs/phase-4-blue-flag-scalar-enclosure.md)。D3でbody gateを「footprint包含（tube bound）」と「production投影はreference/車輪接地点のみ」に再定義。
- [x] scalar enclosure実装・Opus D1監査（APPROVED WITH NOTES、是正53ac54a）・観測 → [結果](docs/phase-4-blue-flag-scalar-results.md)。R5B_PASS 1,042,920中SCALAR_CERTIFIED 403,023 / PROVEN_FAIL 639,875 / UNCERTIFIED 22、86,638探索に証明あり、未改変replay一致。
- [x] footprint包含契約＋事前登録 → [契約](docs/phase-4-blue-flag-footprint-containment.md)。F3: production投影整合性はB2閉ループのper-tick runtime monitorへ割当。
- [ ] footprint包含実装・合成検証 → Opus F2監査 → 403,023候補観測（NEXT SONNET TASK）。
- [ ] 幾何/完全遅延traffic/到達可能不確実性/有限hold/authority数値を含むB2閉ループ契約固定。
- [ ] B2 production退避・旗生成配線実装と検証。
- [ ] Stage C事前登録・長時間受け入れ。その後TASK-4-9統合受け入れ。

契約: [Blue Flag](docs/phase-4-blue-flag.md)、[保持する事前登録](docs/phase-4-blue-flag-forward-settling.md)。
uniform評価誤差boundで端点接触を証明できない問題と、実際の丸めterminal逆転を混同しない。
scalar/world-body証明不足をサンプルPASSで埋めず、過去の範囲/閾値/asset/seed/数値予算を結果に合わせて変更しない。
全幾何証明・B2凍結・TASK-4-8完了は未達。

# NEXT SONNET TASK

[footprint包含契約](docs/phase-4-blue-flag-footprint-containment.md)を全文どおり実装する（cfg(test, observation)、sim-driver、blue_flag_scalarのinterval/D1基盤を再利用）。Sonnet high。

IMPORTANT IMPLEMENTATION CONTRACT:
- 証明対象はframe-table frame map Φ(σ,τ)上の理想preimage（g(σ;P)=(Pf−P)·Tf=0）。production world_to_trackのsolverを包含しようとしない。
- F2の手順1（∂g/∂σ>0）・2（窓端符号）・3（slice、E·Tf∌0、η全域の超集合）・4（inclusive、epsilon禁止）を全て満たした場合のみBODY_CERTIFIED。
- frame_at（position lerp、tangent normalize、Gram–Schmidt lateral）とTf'はD1規則でinterval拡張。必要なframe tableはcfg(feature="observation")のread-only accessorのみ。
- 窓±8m、station leaf 4096/候補、σ 12段は固定。BODY_FAIL_INDICATEDは診断名のみ。
- 合成検証まで実装してcommitし停止（asset runはOpus F2監査後）。productionと既存観測は不変。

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
