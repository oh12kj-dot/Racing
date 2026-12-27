# 第1段: 設計と独立点検

基準 `89225d28`、着手時 `30256ffc`。物理・レース・UI・実況のコードは変更していない。[Design Contract](DESIGN-CONTRACT.md) と `DECISIONS.md` の ADR-0018 を作成した。

ユーザー決定: 1周目でも復帰ルールを被害条件より優先。接触が10秒を超えて続く場合は、終了後に最大値を確定してから判定。審議表示は力30 kN以上または接近速度3 m/s以上に初めて達したtickから、弱いままの接触は表示しない。

独立点検の初稿と再点検では必須指摘があり、修正した。録画容量の問題に対する最後の限定再点検は **APPROVED WITH NOTES**。次tickの全ビュー更新を格納できる領域を事前確保することを試験条件にした。指摘の採用・未検証部分は [独立点検記録](01-review.md)。Claude Opus は使用しておらず、継承された実行モデルの正確な名称は取得できていない。

## 段階末の検証

- `cargo test --release --no-fail-fast`: **1,246 合格、0 失敗、156 ignored**。ログ `target/penalty-20261228/stage1/cargo-test-release.log`。第0段で失敗した `t_drv_05_performance` は今回合格。第0段の失敗記録は変更しない。
- 製品7 digest: 照合中。`target/penalty-20261228/stage1/digest.txt`。基準 `target/penalty-20261228/digest.txt` と各値を比較し、不一致で停止する。
- 接触判定のfixture、FFI、seek、容量拡張、実機の画面・実況はまだ実装も実行もしていない。契約に書いた例は試験の予定であり、合格結果ではない。

第1段の作業を止め、次段はユーザーの継続指示後に開始する。第2段着手前には `origin/master` と並行作業の `incidents.rs` を再確認し、停止条件を再評価する。
