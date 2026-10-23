# TODO.md — 現在実行するタスク

更新: 2026-10-23。まず[HANDOFF](HANDOFF.md)を読む。
現在: Phase4 / TASK-4-8 B2。A/B1実装済み。
[有限観測](docs/phase-4-blue-flag-forward-settling-results.md)は2,503,008候補の全件照合と全6出力の未改変SHA256再現まで完了。
B2未凍結/未実装、reserved-C2-ownershipは未証明。[限定判断](docs/phase-4-blue-flag-forward-settling-judgment.md)を次の設計入口とする。
過去の全文・裁定はGit ced4d8e:TODO.mdに保存。

## TASK-4-8 — 次の作業

- [x] 端点・非逆転・範囲を境界接触まで証明できるoffset表現と実評価器の契約を設計 → [R5B契約](docs/phase-4-blue-flag-offset-representation.md)。
- [x] R5B test-only実装と合成検証（crates/sim-driver/src/blue_flag_r5b.rs、cfg(test, observation)）。
- [x] R5B algebra観測の事前登録 → [登録](docs/phase-4-blue-flag-r5b-observation.md)。
- [ ] R5B algebra観測の実装・実行・結果文書（NEXT SONNET TASK）。
- [ ] 合成scalar/envelopeとproduction whole-footprint投影のinterval enclosureを成立させる。
- [ ] 幾何/完全遅延traffic/到達可能不確実性/有限hold/authority数値を含むB2閉ループ契約固定。
- [ ] B2 production退避・旗生成配線実装と検証。
- [ ] Stage C事前登録・長時間受け入れ。その後TASK-4-9統合受け入れ。

契約: [Blue Flag](docs/phase-4-blue-flag.md)、[保持する事前登録](docs/phase-4-blue-flag-forward-settling.md)。
uniform評価誤差boundで端点接触を証明できない問題と、実際の丸めterminal逆転を混同しない。
scalar/world-body証明不足をサンプルPASSで埋めず、過去の範囲/閾値/asset/seed/数値予算を結果に合わせて変更しない。
全幾何証明・B2凍結・TASK-4-8完了は未達。

# NEXT SONNET TASK

[R5B algebra観測の事前登録](docs/phase-4-blue-flag-r5b-observation.md)を全文どおり実装・実行する（test-only、`#[ignore]`、feature=observation）。

IMPORTANT IMPLEMENTATION CONTRACT:
- 入力は閉じた観測のprofiles.csv/raw.csvのみ。manifestのSHA256・件数・17桁round-tripを先に検証し、失敗は全体abort。
- span妥当性は旧行のproof_failureから継承。R5b::buildはmax_span=+∞。
- Python Fraction独立照合を全7,392 profileで一致させる。評価器整合性違反は実装エラー。
- 全候補SCALAR_UNCERTIFIED/BODY_UNCERTIFIED/full_certificate=false。sampled screen名を流用しない。
- 定数・閾値・格子を結果に合わせて変更しない。1回の無変更再生成でSHA256一致を確認。
- 結果文書docs/phase-4-blue-flag-r5b-results.mdとdocs/evidence/blue-flag-r5b/を作成。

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
