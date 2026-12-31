# 第1段 独立点検（2026-12-29）

- 対象: `10-design-contract.md`、`00-inventory.md`、`01-measure-plan.md`、`02-findings.md`（既存第0段の6走行・旧archive）。基準e1916219、最新master/origin/remote 87b72403、crates/assets差分無し。
- 点検者: 実装担当から独立したCodexによるレビュー（Opusは使用していない）。初回 **REJECTED**、下の必須5指摘に対応、その修正版の最終判定 **APPROVED WITH NOTES**。実装の承認・数値の実証とは別で、設計の点検のみ。

| 初回必須指摘 | 修正と再点検結果 |
|---|---|
| 最新4b訂正と燃料計算の齟齬 | class N_cの窓/摩耗と車別最大 `StrategyWear::fuel_laps[i]` の燃料距離を分離。開始Tは+2周×1.05、既存refuel時は+1周×1.05、TANK_KG/23.5kg/比例service/実投入kg、区間到達/遅延/累積量/終端予備を守る。既存1-stop経路は変更しない。解消。 |
| ABI9既存機能・ABI10との組合せ | ABI7/8/9/10のOFF/ONと既存persona/incident各group、完全exports、partial/unknown/明示ON fail-closed、旧9loaderは新10拒否・新UE/DLLの整合配布をfixture化。旧既存関数/structサイズ変更なし。解消。 |
| チームの公開情報境界 | 既存worldからの他車厳密s/t/速度は新作戦の公開契約として不使用。公開crossing/sector/タイムgap/可視laneの時刻付sample、粗い観測/範囲推定。不明/古い値と未来情報を区別し、隠れ状態を変えても同公開sampleなら同一判断という対照を追加。解消。 |
| 温存条件の曖昧さ | Save=(前後gap両方≥3s) AND (高温 OR 高摩耗)。片側不足/不明はSave無し、熱・摩耗おのおのの正負、実PaceMode/ペダル/安全優先の対照を明記。解消。 |
| 同一seedの安全基準の定義不足 | 既存4substep→pair episode peak_force和、30kN又は3m/sの強件、60/61tick分離、spin abs heading≥π/2、DNF checker無し/全start分母、UnsafeRelease既存1release1件を同一条件で比較。増加許容0、既存安全/裁定基準を緩めない。未知0扱い無し。解消。 |

## 最終承認の留意事項
- 初期コンパウンド数値、冷間差、交差周、15周合計差、2stopの採算境界は設計仮説/旧ログからの推定。新compoundの実測0、全合格未判定。15周softのcliff/driver perception上限、30周追加stopの費用超過を隠さず、KJ指定の修正上限で届かなければ止まる。
- 8周代表1seedのRoadのみ2倍指標を満たしたがGT3/F1は未達、固定予定の旧fallback例外あり。厳密な固定対照・全クラス一般化は未実証。測定基準/不変条件の緩和を承認したものではない。
- 現在SCはenumのみ。F1別作業 `f1-rebuild-20261228` は未統合、formula_xのcollision.height追記、UE/音声/ビルド重複あり。各実装段の前に最新master・同時作業の重複を再確認し、必要に応じて停止する。独立監査時の基準と最新計算差分を混同しない。
- 凍結 `sim-vehicle` の ServiceRequest にOption1公開項目を追加する直前は別承認。実装には同時に内部ServiceProgressの保持、既存タイヤ交換完了分岐の最小変更、checkpoint/owner schema更新などが必要であり、これらを含めNoneの旧bit同値の証明方法と独立監査結果をKJへ示し、「はい」が出るまで手を付けない。拒否時はstart選択だけ、異種交換義務を外す（元指定）。
- 第1段は設計・独立点検だけ。走行0、build0、コード/asset変更0。旧第0段の6本/旧証拠を再利用、未変更の全7digest、UE、cargo等を走らせない。自己一時生成物なし。専用枝の文書2本のみlocal commit、master/remote/dist/shortcut変更無し。第2段を開始せず、KJの指示待ち。
