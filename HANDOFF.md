# HANDOFF.md — 再開用の現在状態

更新: 2026-10-01。作業場所: C:\AI\App_Dev\Racing。
更新前HEAD: `7a57e10`。文書自身のcommitは `git log -1` で確認する。

## 再開点

Phase 4 進行中。TASK-4-8 の **A（旗判定）は設計固定・実装済み**。
**B1（旗信号伝達）は設計固定・実装済み**。B2の初回観測は完了し、**DESIGN CHANGE REQUIRED / NOT FROZEN**。
次は **前向きに収束するC2引継ぎ候補の限定観測**。
[観測と証拠](docs/phase-4-blue-flag-feasibility.md)・[判断](docs/phase-4-blue-flag-feasibility-judgment.md)を参照。
Driver退避・production旗生成配線とCの長時間受け入れは未実装/未実行。TASK-4-8全体は未完了。

1. 即時Avoidance ownership移譲と瞬時横移動停止を区別する候補設計を作る。非ゼロ勾配でC1/C2を維持した瞬時停止は不可能。同一offset着地のHermiteは追加移動/逆向き勾配を生む。
2. 現在の移動方向側にterminal refugeを置く、有限endpoint/span探索を実行前に登録する。元の18構成・phase .25/.5/.75を保持。解なしを保持し、範囲/seed/余裕を結果で調整しない。
3. 非逆転・C2端点・多項式極値・車体/道路内・unfloored denominator・heading/全経路曲率を評価。actual bankとPlanner bank0/sign1の両envelopeを別々に記録。合成幾何区間は保守的にboundするか棄却する。
4. その後に完全遅延交通/coverage、到達可能不確実性、有限hold、authority数値、B2閉ループ契約を固定。production退避を先に実装しない。Cはさらに後の事前登録/長時間受け入れ。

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

## 保持する境界と持ち越し

- sim-raceの依存はsim-math/sim-trackのみ。sim-raceとsim-coreの相互依存を追加しない。旗信号の翻訳は配線層。
- 順位・確定周回・物理更新順序・wake物理・B2合否条件を保持。Blue Flagで危険回避を弱めない。
- 既存のBlueFlag予約コメントを実装済みと扱わない。設計/モデル運用はユーザーのGLOBAL AGENT OPERATING RULESに従う。過去のOpus/Sonnet表記を現在のモデルの証拠にしない。
- M-C/M-Dは再検証で非再現・除外。M-B/F-4-7-15はREJECTED、回避無効限定の既知制約。再オープン条件はTODOの該当裁定。
- TASK-05-1は2026-09-24の後続判定で暫定受け入れ済み。M2/M5の描画判定はPhase8持ち越し。旧スパイクを次作業にしない。証拠: docs/phase-0.5-results.md。
- F1/F2/F4/バリア等はPhase4R。Blue Flagへ混入させない。

## Gitと再開時の確認

更新開始時: master、worktree clean、origin/masterに対しahead117/behind698。fetchしていないためremoteの最新状態は未確認。push/merge未実施。
既存の分岐を勝手にreset/rebaseしない。再開時は `git status --short --branch` と `git log -3 --oneline` を確認。

対象release testsから始め、統合境界でworkspace release suite、clippy、fmtを実行。ignoreされた旧診断を通常suiteのPASSだけで受け入れ済みにしない。

過去のHANDOFF全文はGit履歴（例: `git show 894add3:HANDOFF.md`）に保存済み。詳細な裁定はTODO/設計文書を参照。現在状態へ過去の文章を再追記しない。
