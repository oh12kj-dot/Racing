# HANDOFF.md — 再開用の現在状態

更新: 2026-10-01。作業場所: C:\AI\App_Dev\Racing。
更新前HEAD: `b2a0508`。文書自身のcommitは `git log -1` で確認する。

## 再開点

Phase 4 進行中。TASK-4-8 の **A（旗判定）は設計固定・実装済み**。
**B1（旗信号伝達）は設計固定・実装済み**。B2の初回観測は完了し、**DESIGN CHANGE REQUIRED / NOT FROZEN**。
前向きC2収束候補の事前登録文書を作成済み。次は **固定した有限探索のtest-only実装・観測**。
[観測と証拠](docs/phase-4-blue-flag-feasibility.md)・[判断](docs/phase-4-blue-flag-feasibility-judgment.md)を参照。
Driver退避・production旗生成配線とCの長時間受け入れは未実装/未実行。TASK-4-8全体は未完了。

1. [前向き収束の事前登録](docs/phase-4-blue-flag-forward-settling.md)に従ってtest-only診断を実装。2,897開始点×18構成×3位相×16候補 = 2,503,008候補を全件記録。H/L={.25,.5,1,2}、D/(width+1)={.125,.25,.5,1}。範囲・閾値・算術予算は実行後に調整しない。
2. offset C2と基準/world経路C2を区別する。基準はC1、production合成曲率は微分幾何曲率そのものではない。非逆転・厳密多項式極値・unfloored denominator・両envelope・区間評価・終端5mプローブを別々に記録。
3. ALGEBRA_PASS / SAMPLED_SCREEN_PASS / CERTIFIED_GEOMETRY_CANDIDATEを分離。production whole-footprint world_to_trackの保守的enclosureがない場合はBODY_UNCERTIFIED。全候補失敗と証明不足を区別する。新規観測は未実行。
4. その後に完全遅延交通/coverage、到達可能不確実性、有限hold、authority数値、B2閉ループ契約を固定。production退避を先に実装しない。Cはさらに後。

## 直近の実装と証拠

- TASK-4-7b/c: 回避とCβ/F-1が着地済み。traffic avoidanceは既定有効。
- TASK-4-6b: `0bcadb4`。自車の実測AeroWakeを縦制動へ反映。wake-on B2 seed7/8/9 × 回避on/offの6構成で既存ゲートPASS。wakeは既定有効。
- S-02円形: `85be1b4`、`2b376f5`、`57e7480`、`68a0325`。半径60m・固定seed/modelの静的成立性、wake-off baseline、wake-on安全/被覆、記録値のビット再現性はPASS。
- step_sim_tick_observedは物理tick開始geometryと適用wakeを同時観測。通常AI経路との状態/座標/周回/カウンタ比較、wake再計算と適用バッファ比較はPASS。
- Blue Flag A: sim-race内のBlueFlagAuthority、exports、LapTimerのread-only has_startedを追加。保持・完了ペア抑止・逆走highwater・不正batch取消・reanchorを実装。
- sim-race release tests: 56 passed（既存42 + 新規14）。実RaceTimingの初期outlap/SF誤発行は修正前FAIL→修正後PASS。両車timing_startedまで発行保留。初期outlap車との周回遅れ処理はAの保証範囲外。
- B1: BlueFlagSignal/Status、独立遅延buffer、World全batch検証/取消を追加。外観遅延ceil(reaction/SIM_DT)、失効/取消は即時。Driver操作override後も絶対sim_tickで失効。運転出力/RNGは変更しない。
- B1 pre-edit frozen trace（HEAD8d49779、600tick、ノイズあり）: 9ac0a1b58ed05100。最終の旗なし/旗あり双方で一致。実RaceTiming→authority→World→Driver試験で12tick遅延を確認。
- workspace release: 312 passed / 0 failed / 94 ignored（target/blue-flag-b1-workspace-tests.log）。その後のtest-only lint/境界検証修正はDriver unit12/transport integration4 PASS。対象release clippy（warnings denied）・fmt・diff check PASS。ignored長時間ゲートは未実行。
- held fixtureの初回投影で約9e-11m後退したためtick1で明示reanchor。Aの厳密highwaterは変更していない。微小後退のproduction運用はこのfixtureでは未証明。
- B2初回test-only観測: 2,897開始点 x18構成。片道69.397–154.317m、hold0往復138.794–308.633m。sampled survivor407–1,972/構成、最悪headroom約-2.602m。全地点rawはtarget、summary/handover/manifestはdocs/evidenceに保存。3出力SHA256再現一致。
- 同一offset C2着地候補は追加横移動.368–1.130m/勾配逆転。sampled windows・between-sample安全・traffic・有限holdは未証明。productionコード変更なし、cfg(test,serde)診断のみ追加。
- 対象release tests21 PASS + 明示実行diagnostic1 PASS。対象clippy（warnings denied）/fmt/diff check PASS。今回workspace/長時間ゲートは未実行（前回結果を更新扱いしない）。
- 設計委任はgpt-6.1-sol / mediumを明示指定。runtimeは実モデル/effort metadataを公開しなかったため、実モデル確認済み独立レビューとは記録しない。B2/Cは未凍結。

[S-02証拠と限定範囲](docs/phase-4-aero-wake-s02.md): 円形条件での受け入れ。旧Aoyama診断は近接帯1.3%で未成立のまま保持。
道路内判定は60Hz・車体中心。全車体/連続時間/実コース一般安全性・dirty-air単独の効果は証明していない。

- 今回の再開: 旧manifestの全記録hashが一致、sim-driver release21 PASS/診断1 ignored。新規変更は事前登録と引継ぎ文書のみ。Sol Mediumを明示要求したがruntime実モデル/effort情報は非公開。新しい探索の実装・実行・独立受け入れは未完了。

## 保持する境界と持ち越し

- sim-raceの依存はsim-math/sim-trackのみ。sim-raceとsim-coreの相互依存を追加しない。旗信号の翻訳は配線層。
- 順位・確定周回・物理更新順序・wake物理・B2合否条件を保持。Blue Flagで危険回避を弱めない。
- 既存のBlueFlag予約コメントを実装済みと扱わない。設計/モデル運用はユーザーのGLOBAL AGENT OPERATING RULESに従う。過去のOpus/Sonnet表記を現在のモデルの証拠にしない。
- M-C/M-Dは再検証で非再現・除外。M-B/F-4-7-15はREJECTED、回避無効限定の既知制約。再オープン条件はTODOの該当裁定。
- TASK-05-1は2026-09-24の後続判定で暫定受け入れ済み。M2/M5の描画判定はPhase8持ち越し。旧スパイクを次作業にしない。証拠: docs/phase-0.5-results.md。
- F1/F2/F4/バリア等はPhase4R。Blue Flagへ混入させない。

## Gitと再開時の確認

更新開始時: master、worktree clean、origin/masterに対しahead118/behind698。fetchしていないためremoteの最新状態は未確認。push/merge未実施。
既存の分岐を勝手にreset/rebaseしない。再開時は `git status --short --branch` と `git log -3 --oneline` を確認。

対象release testsから始め、統合境界でworkspace release suite、clippy、fmtを実行。ignoreされた旧診断を通常suiteのPASSだけで受け入れ済みにしない。

過去のHANDOFF全文はGit履歴（例: `git show 894add3:HANDOFF.md`）に保存済み。詳細な裁定はTODO/設計文書を参照。現在状態へ過去の文章を再追記しない。
