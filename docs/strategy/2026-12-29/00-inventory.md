# 第0段 00 — 準備・棚卸し（2026-12-29）

状態: 準備・既存記録の再利用まで。製品コード、assets、UE、他 worktree は未変更。厳密な新旧順位対照は未測定（01・02参照）。

## 1. 作業境界と依存

- KJPC repo: `C:\AI\App_Dev\Racing`, origin `https://github.com/oh12kj-dot/Racing.git`。開始時 canonical branch master、HEAD/master/origin/master = `e1916219f731a96c5ac191945eb82d7949e0750b`、porcelain 空。`git fetch origin` 成功、差 0/0、prompt branch fetch 成功 (93f65e2b)。作業中に別のメニュー作業が master/origin/master を `87b724036f29590bc0b2338d987fb02ac18dce58` へ更新。`e1916219..87b72403` は UE ソース/option文書/penalty結果文書のみで計算/assets差 0。本作業は基準を動かさない。最新masterへの取り込みは次段の判断。
- 起動時 `py -I tools/clean_workspaces.py check`: 1 FAIL/1 WARN、旧配布担当の 1.11 GB rollback未pin。別担当が既存旧版保全のためpinを追加（削除なし）、再check 0 FAIL/1 WARN、dist 3/3 kept、build31.80 GB/40GB、clean候補10（処置なし）。その後のみ準備を実施。
- 開始時 desktop SOURCE_COMMIT は `9c5119f0be6ad2fe7d6867fea885e840aeb58e40-dirty`、shortcut target `C:\AI\App_Dev\Racing\dist\RaceSpectator\RaceSpectator.exe`、args `-SimAppVenueWalls -SimAppPersona -SimAppPenalties`。別担当更新はこの作業と無関係。調査時は読取のみ。別担当UE build中で実走・cargo・UE起動なし。
- `tools/worktree/new_worktree.ps1 -Name strategy-20261229 -Branch strategy-20261229 -Base origin/master -NoFetch` で専用 `build/wt-strategy-20261229`（ASCII）作成。共有 `ue/Content` は `build/shared/ue-Content` へのjunction（1234 files/0 missing/extra/changed、正本 `docs/worktrees.md` と HANDOFF に従う）。distribution、venue-pa、race-speech-generated もスクリプトの読み取り専用再利用運用。専用target使用予定、UE環境は未ロード、共有素材未変更。keep登録済み。space 203.9GB free。promptだけ取り込みcommit `43184c1e03db108a91de1523f7d5676400044cba`、これを第0段基準とする。
- 正本 race-setup-20261227 `f3a92896`、driving-v2 `89225d28`、snapshot `e0330c43`、incident-snapshot `d9ef273c`、personality `cfa4851c`、sound-real `4469c7ec` は全て開始masterの祖先。レース構成第2段以上は既に統合済（HANDOFF、docs/race-setup/REPORT.md）。旧repoの未統合と思われる文言は現時点に適用しない。SCは `RaceState::SafetyCar` 定義のみ（state.rs）。
- 未統合参照調査（`git for-each-ref --no-merged`、base固定比較、同一SHA統合、対象パス限定）：968 refs、564 SHA、339 SHAに該当ファイル。無関係 `origin/gh-pages` は孤立履歴（no merge base）で除外。完全一覧、各diffパス、他のworktree statusは `target/strategy-20261229/branch-overlap.json` に保存（18.93秒、全体走行なし）。歴史branchを活動中とみなさない。現worktreeは本体/新作業を含め16。
- 活動中のメニュー/個性/ペナルティ修正は当初 base 比13対象UEファイル（途中で `87b72403` masterへ統合）。F1 `f1-rebuild-20261228` (5cd26421) は未統合、`ue/Config/DefaultEngine.ini` dirty。対象重複13ファイル: RaceAudio.h/RaceAudioSpeechBank.cpp/RaceHudDesk.cpp/RaceMenuFlow.cpp/RaceSetup.cpp/RaceSetupTable.inl/RaceStartMenu.cpp/RaceStartup.cpp、tools/ue_build/README-speech.md/check_voice_semantics.py/distribution.py/package_app.ps1/render_race_speech.py。第3/4段の直前に再確認・必要な停止判断。F1 branch全体にはさらに車体等があるが対象外、変更禁止。本体とrelease-trunk（DefaultEngine.ini dirty）その他に触れていない。Stage1以前は文書限定、次段開始前に最新依存を照合。

## 2. 今の計算・既存機能

| 対象 | 現在の実装/境界 |
|---|---|
| タイヤ | assetsの3ファイルのみ。`ConsumablesConfig` の共通 compound/ID と `VehicleInit`。GT3・Formula dry共通 medium (`mu_scale=1`, `k_wear_per_j=.905e-8`, `t_opt_c=90`, 幅40/25、`w_cliff=.8`)、雨 gt_rain、Road summer（雨でもRoadの路面モデル）。Formula専用品なし。構成では車ごとのfuel、wear scale/複数クラス用消耗品は既に受け口がある。Worldのcompound_id/stintの報告もある。現在のsim-vehicle/driver/既存タイヤ数値は凍結。 |
| レース構成 | `race_setup.rs` 3..30周、1..24、auto/none/mandatory/optional、同クラス/混走、`resolve`/`new_from_resolved`/`SimRaceSetupV2` 済。現在の製品5/8固定プリセットは別経路でそのまま。8周以上は構成経由の摩耗倍率、10周以上GT3/Road義務ピットの燃料計画。Formula refuelなし、その他は必要燃料を最初から搭載。旧値70kg(GT3/Formula)・20kg(Road)、全車70ではない。 |
| 摩耗・燃料 | 正本4b・14・15・17章。`WEAR_WITH_STOP=[0.85,0.70]`, `WEAR_WITHOUT_STOP=.70`, 上限16、減りが速い車種は基準中央値の減りまで補正、`K_WEAR_S_PER_LAP=5.0`。給油上限23.5kg、割合 `1.1*x*(first+last)/2` 秒/kg 同クラス同レース共通、給油量/必要周回の車別・混走対応済。任意/なし・8/9周・Formulaは給油なし。作戦スイッチに結び付けない。 |
| ピット | 義務窓35–65%、8周3–5、15周5–10。`team_pit.rs` の `TeamPit` は public timingと自車状態で now/wait、`TyreBenefit`、`CleanRejoin`、`EscapeTraffic`、`Wait`、`Deadline`。`services_done == 0`。任意 `worth_a_stop` の比較あり。`Resolved.stop_lap=Some` はteam policyを外し全車固定周（既存試験口）。`PitState::Done` は再入庫しない、`stops != 1` が義務判定。今のServiceRequestは tyre_time_s/refuel_kg/fit_temp_c だけ、同compoundの新品。第2段変更前にKJ承認必須。 |
| 攻め・温存 | `RaceSession` が `arm != None && window.is_none()` の時のみ既存 `StrategyAi` を作成。mandatory/optional窓では動かない。既存 PaceMode と ±.10 を使う余地、`tyre_management` は driverで既に使う。新係には重複させない。 |
| 観測・公式順位 | ABI9、SimCarStatus compound_id/stint、`sim_race_passes`、`RaceSession::passes()` (=tick/car/opponent)・`car_status()`・`pit_entry_laps()`・`team_pit_decisions()`、ペナルティ公式順位別機能が存在。現 `team_pit_decisions()` は最後のlap/reasonのみ、now/waitは privateな `TEAMDECISION` テストログ。新規FFI additiveのみ（既存構造体形不変）。厳密snapshotの実装済み; ON/OFF state identity/codecを次設計で考慮。 |
| UI/音 | RaceSetup/RaceSetupTable、タイヤ印/車パネル既存経路、FPitComparison・RaceDirector、現RaceAudio/PA/CommentaryMemory・check_voice_semantics を利用予定。個性・裁定・最新メニューは別担当。作戦の事実は既存記録からのみ、SC/penalty規則新設禁止。 |

## 3. 5/8周前提の残る場所

`git grep`で抽出。製品旧経路の意図的固定：`Lib::app_road_laps` (`if laps==8 {8}else{5}`)、`race_setup.rs::short_race_rules` Product58（AnyLengthで全長対応）、`sim-ffi/src/lib.rs:921` 旧SimRaceSetupのみ（V2使用）、`RaceMenuFlow.cpp` の旧direct summary/`RaceStartup.cpp` Plan.Laps==8 の旧経路。テスト/例/ツールの旧条件（`wet_field.rs`、`pit_timing_tests.rs`、app_race_check等）は製品presetの回帰用。長さは本作業で拡張しない。新設定/混走は既存のrace_setup V2へ。grepの一般数値一致（5/8のテストやUI色等）は戦略長条件と区別。

参照: CLAUDE/AGENTSの凍結・検証9、HANDOFF、ARCHITECTURE、DECISIONS、TESTING、product-preset、environment-switches、phase-6/6a/6b/6c、pit-team-strategy、desktop-pit-formats、gt3-pit-timing、race-setup正本、commentary設計、snapshot/personality/penaltyの各既存契約とコードの対応点。Stage0でこれらを変更しない。
