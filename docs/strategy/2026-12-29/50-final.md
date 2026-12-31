# タイヤ・燃料作戦 最終検証・配布候補（2026-12-29）

KJ承認の既定OFFで戦略を任意選択できる。凍結した既存走行・旧タイヤの物理式・車諸元はこの作業で変更しない。新しいコンパウンド、公開情報でのチーム作戦、実際の交換・燃料分割・攻め／温存・任意の追加ピット、タイヤ/ピット順位表・事実に基づく実況を追加。既存の集約済Race SetupのRules内にStrategyを1行追加。Road/雨は固有タイヤのまま。配布候補のコンパイル正本 `f4f4322cad48585e974ec7665ae16179ed2f94b5`、source-key `353ecb35496d6fc16a52f6f17121546d1b77d16e87e8ac34df7c02e46889e8b1`。他セッションのcanonical `d76b638a` はF1 HANDOFFだけ、保全して統合。後続文書コミットはsource-key不変を確認する。

## ゲート結果（確認したものだけ）
| 確認 | 結果 |
|--|--|
| OFF製品ダイジェスト | 最新7/7完全一致、383.21秒（再build18.38秒） |
| GT3/F1専用タイヤ | 15周の設定目標はGT3 v3/F1 v4で実測、8周も性質維持、30周は同じ目標維持せず（記録済） |
| 8/15周の作戦効果 | 元のraw比較保持、同周固定ピット渋滞と異周作戦の順位変動を分離（KJ承認）。15GT3 raw43/24、F1 29/36、異周候補GT3 34/F1 15。固定対照の集団ピット渋滞を真の駆け引きと称さない |
| 追加ストップ | GT3/F1 30周単独比較は追加損+23.1/+14.78秒。KJの利益があるときのみの規則、2回を強制せず。GT3分割給油実量・合法性 fixture実証、全レース切れなしの一般保証ではない |
| 最終代表ON | GT3 12、F1 15各24台全完走。全車1回、違反/義務未達/燃料切れ/スピン/DNF0、F1 24/24 2種使用。330.72秒。勝率70%の複数seed分布未証明 |
| 既存走行との安全 | KJ09:57承認済みの残留課題。hazard Push継続438→0、該当チェーン3→1スピン、最終2ケース0スピン、ただし接触あり。全レース安全改善の宣言不可 |
| Snapshot | real fit前後各600 ticks完全一致、OFF/別recipe/未使用catalog改変拒否（55.93秒） |
| Rust性能 | 最小等価処理削減後+2.779%（KJ11:59承認ON+3%内）、メモリprivate +0.574%、working +0.698%、旧新混走30秒11/11出力bit一致。OFF 7件変更なし |
| UE native | 既存最新Shipping UBT response/PCH/cooked媒体を再利用、実linkに必要な68 affected TU、111.85s（link9.97s）、ABI10 DLL実物。旧素材3813/overlay40のbefore/after SHA不変。不要な再cookなし |
| 実機UI 5/5 | Setup1080 37.70s、OFF1080 23.30s、ON1080 23.23s（PC接続中断後の完了した1本）、ON4K25.32s、Garage64.27s 全3class 24/24/17・試乗・戻る。独立1080目視と4K実PNG OCR/geometryで列/文字/間隔確認、4K目視美観とは称さない |
| HUD性能 | OFF p95=.1154ms/675、ON .1247ms/677、差+.0093ms（+.1ms内）、4K .1201ms/419 |
| 実況 | 新8本 mono48k16bit、既存3522＋旧Steward30＋新8=実3560、実ON1080/4K cue207 tick661 samples192122 rms=.215038、OFF0。短い実voice traceの作戦/比較invariantsとself-test PASS。未検証のアンダーカット/相手情報を実況しない。日本語英語字幕manifest維持 |

## 未確認・限定
- 15周6seed・12周70%勝率・30周任意ピットの複数seed分布、混走雨を含む全ケース一括は未実施。代表例と旧ログを再利用し、不要な全レース再測定をしない。12周の自然なS/S勝者1例で閾値を勝手に変更しない。2/3回目は利益/燃料安全で判断。既存安全課題の分離に承認があり、ONは既定OFFで提供。
- 15周最終PAおよび全レースの実際の「最後の周」実況、実際のアンダーカット成功/失敗、古いタイヤ保持・交換実況の全種類、seek後の全音声の実地再生、耳での全レース聴取は未確認。ソース/fixtureの検証と短い実cue207は区別する。録音・確認用音声の束はproject内のQA audio.wav及びstrategy-speech。Garage ONからの遷移を実機で個別再証明していない（設定8 fixtureとsource ON→OFF境界、実Garage OFFは確認）。
- SCが未導入なら低コストpitの入り口のみ。旧クラッシュ/走行症状をこの作業で直したとは称さない。
- KJPCで全cargo test/fmt/clippy、全UI/cook/全音声再生成は実行しない。CIに委ねる。10分を超える追加試験は不要。

## 実行物
候補 `target/app1/package_Shipping_strategy_f4f4322c/Windows`。Shipping inner EXE SHA d68656d67b7cc94ad3150a37e40232298b0107bfa49cc1a95ae5f62f21003214、sim_ffi DLL 7c0c451771491fdceecf18dcc93b9e3420c87f63c49ce7f98248c99f1e3f454e、PDB9f90511c6e904f4f6c747199c49deb5b27ec3cd1c2850378d0d50108439cca16保持。package provenanceの8 critical SHAと全ファイルの同一性検証に従う。`target/strategy-20261229/native-stage5/{provenance.json,qa/results.json,qa/summary.json,qa/strategy_semantic_check.json}`。Stage0～4の測定・ソース監査は同ディレクトリのdocsとtargetログを参照。配布時は旧distのexact rollbackを保持し、既存ショートカットの引数 `-SimAppVenueWalls -SimAppPersona -SimAppPenalties` は変えず、候補ファイルのみ変更・追加して実起動を確認する。

### CI follow-up after initial reflection
Initial master 7ca4a809 pushed and exact candidate f4f4322c reflected: 3809 existing unchanged, 4 replaced, 46 new, no missing, old 382387fc complete hardlink rollback. Shortcut unchanged, NullRHI isolated smoke exit0 2.02s. GitHub CI found only first-stage format gate (11 Rust files) and UE structure MakeTower212 vs recorded197; no semantic runtime failure shown by those checks. Fix only the 11 named files using Rustfmt1.95 edition2021 skip_children, verified 11/11 exact formatting of original master source (not full cargo fmt), and extract existing identical strategy-column subtree into one helper, no attribute/geometry/content change. Structure now291 files,0 errors,0 warnings; MakeTower196 below existing197 (no waiver or budget change). `ci-format-equivalence.json` in local evidence. Full local tests remain prohibited; CI runs after corrected push. Already completed OFF7/ON races/voice/GUI proof remains tied to compiled original; correction rebuilds only needed runtime artifacts and rechecks affected visible path.

Corrected 8dea12dd UE structure CI SUCCESS; Rust format, both Clippy, existing driver call budget and prior CI steps SUCCESS. FFI header test then found checked header was not exact cbindgen generation (CI run52441009623). Applied exact Linux CI generated UTF-8 header; validated checked-in right side exactly matches predecessor and generated/old complete declaration sets85/85, member order/type and preprocessor lines identical, comments and declaration order only. No ABI or physical code change, no unnecessary runtime rebuild; exact corrected 8dea compiled DLL .text/.data/.pdata/.reloc section equality to original, import library exact, rdata metadata differs. Evidence ci-header-equivalence.json and ci-dll-sections.json. Final CI continues after generated-header sync.
