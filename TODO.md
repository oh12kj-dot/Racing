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
- [x] scalar enclosure実装＋合成検証（cfg(test, observation): crates/sim-driver/src/blue_flag_scalar/、32 PASS・asset run用#[ignore]ハーネス1）。TB1参照格子・production点評価整合・PROVEN_FAIL/予算UNCERTIFIED構成例。asset run未実行。
- [ ] Opus D1健全性監査（TB1 4ulp解釈・exact無拡幅・tan追加・予算計数・分岐和集合/分割）→ R5B_PASS 1,042,920候補のscalar観測（NEXT SONNET TASK）。
- [ ] footprint包含（frame-map tube bound）と投影整合性の契約・観測。
- [ ] 幾何/完全遅延traffic/到達可能不確実性/有限hold/authority数値を含むB2閉ループ契約固定。
- [ ] B2 production退避・旗生成配線実装と検証。
- [ ] Stage C事前登録・長時間受け入れ。その後TASK-4-9統合受け入れ。

契約: [Blue Flag](docs/phase-4-blue-flag.md)、[保持する事前登録](docs/phase-4-blue-flag-forward-settling.md)。
uniform評価誤差boundで端点接触を証明できない問題と、実際の丸めterminal逆転を混同しない。
scalar/world-body証明不足をサンプルPASSで埋めず、過去の範囲/閾値/asset/seed/数値予算を結果に合わせて変更しない。
全幾何証明・B2凍結・TASK-4-8完了は未達。

# NEXT SONNET TASK

Opus D1監査 2026-10-24: APPROVED WITH NOTES。是正済み: TB1はlibm端点値の周りに2×4ulp（内部点のlibm結果を包含するため）、FMA残差の正確性判定は|x|<1e-280で不信任（0は正確）。tan TB1扱い・exact結果非拡幅・sampled乖離をflag出力（非abort、結果文書で全件説明）は承認。

Opus D1健全性監査が通過した後に限り、[scalar enclosure契約](docs/phase-4-blue-flag-scalar-enclosure.md)のasset observationを実行する（Sonnet medium。実装は変更しない）。

IMPORTANT IMPLEMENTATION CONTRACT:
- 監査前に実行しない。監査指摘は修正→合成検証再実行。契約文書(SHA256 fcf94bb7…)・母集団・予算(12段/4096)・閾値は不変。
- `cargo test --release -p sim-driver --features observation blue_flag_scalar_observation -- --ignored --nocapture`（出力target/blue-flag-scalar、SCALAR_OUT/SCALAR_THREADS）。入力identity: candidates-r5b.csv 2dafe002…、raw.csv 7e574394…。不一致・欠落は中止。
- 未改変再実行1回でoutput-hashes.jsonのSHA256一致を確認。6時間超過は停止して報告（母集団・予算を縮めない）。
- 結果文書＋compact evidenceをdocsへ。BODY_UNCERTIFIED/full_certificate=false維持。サンプル失敗が証明済みgate内にある場合は実装誤りとして報告。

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
