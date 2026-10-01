# HANDOFF.md — 再開用の現在状態

更新: 2026-10-01。作業場所: C:\AI\App_Dev\Racing。
更新前HEAD: `e919945`。文書自身のcommitは `git log -1` で確認する。

## 再開点

Phase 4 進行中。TASK-4-8 の **A（旗判定）は設計固定・実装済み**。
次は **B（Driver退避）の動作契約を固定**。[契約と証拠](docs/phase-4-blue-flag.md)を参照。
Driver配線・退避とCの長時間受け入れは未実装/未実行。TASK-4-8全体は未完了。

1. BのDriver退避の速度・安全区間・クリアランス・遅延/期限・回避優先条件をコード/幾何根拠から固定する。
2. 配線層でRaceTiming更新後のlaps_completed/has_startedとeligibilityをauthorityへ渡し、race型をcoreへ持ち込まず信号を翻訳する。
3. 閉ループ境界試験と旗なしbitwise回帰を検証する。
4. Cの露出・episode・接触帰属・合否を事前登録し、24台60分の受け入れへ進む。

## 直近の実装と証拠

- TASK-4-7b/c: 回避とCβ/F-1が着地済み。traffic avoidanceは既定有効。
- TASK-4-6b: `0bcadb4`。自車の実測AeroWakeを縦制動へ反映。wake-on B2 seed7/8/9 × 回避on/offの6構成で既存ゲートPASS。wakeは既定有効。
- S-02円形: `85be1b4`、`2b376f5`、`57e7480`、`68a0325`。半径60m・固定seed/modelの静的成立性、wake-off baseline、wake-on安全/被覆、記録値のビット再現性はPASS。
- step_sim_tick_observedは物理tick開始geometryと適用wakeを同時観測。通常AI経路との状態/座標/周回/カウンタ比較、wake再計算と適用バッファ比較はPASS。
- Blue Flag A: sim-race内のBlueFlagAuthority、exports、LapTimerのread-only has_startedを追加。保持・完了ペア抑止・逆走highwater・不正batch取消・reanchorを実装。
- sim-race release tests: 56 passed（既存42 + 新規14）。実RaceTimingの初期outlap/SF誤発行は修正前FAIL→修正後PASS。両車timing_startedまで発行保留。初期outlap車との周回遅れ処理はAの保証範囲外。
- 最終workspace release tests: 304 passed / 0 failed / 94 ignored。対象release clippy（warnings denied）・workspace fmt・diff check PASS。ログ: target/blue-flag-workspace-tests.log。ignored診断/長時間ゲートは未実行。
- 設計委任はgpt-6.1-sol / mediumを明示指定。runtimeは実モデル/effort metadataを公開しなかったため、実モデル確認済み独立レビューとは記録しない。B/Cは未凍結。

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

更新開始時: master、worktree clean、origin/masterに対しahead115/behind698。fetchしていないためremoteの最新状態は未確認。push/merge未実施。
既存の分岐を勝手にreset/rebaseしない。再開時は `git status --short --branch` と `git log -3 --oneline` を確認。

対象release testsから始め、統合境界でworkspace release suite、clippy、fmtを実行。ignoreされた旧診断を通常suiteのPASSだけで受け入れ済みにしない。

過去のHANDOFF全文はGit履歴（例: `git show 894add3:HANDOFF.md`）に保存済み。詳細な裁定はTODO/設計文書を参照。現在状態へ過去の文章を再追記しない。
