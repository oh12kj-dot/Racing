## 準備（本体のフォルダは何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel`、`git remote -v` に github.com/oh12kj-dot/Racing）。CLAUDE.md の冒頭どおり `py -I tools/clean_workspaces.py check` を実行する。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧とブランチ名を報告する。
3. 次を記録する（最後に変わっていないことを確かめる）: 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`、`git fetch origin` のあとの `git rev-list --left-right --count master...origin/master`（差があれば一覧にする。直さない）、`dist\RaceSpectator\SOURCE_COMMIT.txt`、デスクトップのショートカットの TargetPath と Arguments（読むだけ。Save しない）、`py -I tools/worktree/content_lock.py status`。
4. 走っているほかの作業を調べる。`git branch -a --no-merged origin/master` と `git worktree list` で、まだ master に入っていないブランチと作業ツリーを並べ、それぞれが origin/master から変えているファイルのうち、止まる条件に挙げたファイルに入るものを一覧にする（`git diff --name-only origin/master...<ブランチ>`）。作業ツリーのコミットしていない変更も `git -C <作業ツリー> status --porcelain` で見る（読むだけ）。特に、ドライバー（driver-*、PR #99）、F1（f1-*、PR #71）、作戦（strategy-*、PR #94）、セーフティーカー（safety-car-*、PR #95）、ペナルティ（penalty-*、PR #96）、時刻と天気（weather-time-*、PR #97）、コースの地面（course-ground-*、PR #102）、予選（qualifying-*、PR #103）。いま UE のビルドやゲームが動いているかも見る（読むだけ。止めない）。結果は docs/pit-crew/YYYY-MM-DD/00-inventory.md の最初の節に書く。止まる条件に当たったら、第0段まで進めて止まる。
5. 作業フォルダとブランチを作る。本体のフォルダのブランチは切り替えない。
   - `powershell -ExecutionPolicy Bypass -File tools\worktree\new_worktree.ps1 -Name pitcrew -Branch pitcrew-YYYYMMDD`（YYYYMMDD は今日。同じ名前があれば -2 などを付ける）。docs/worktrees.md の手順どおり、作業フォルダに移って `.session-env.ps1` を読み込む。`ue\Content` などはスクリプトがジャンクションでつなぐ（実物は 1 つなので、素材を変える前に印を取る）。
   - 続けて `git fetch origin pit-crew-prompt-2026-12-28` と `git checkout origin/pit-crew-prompt-2026-12-28 -- docs/pit-crew/` で、このプロンプトを作業ブランチに取り込み、最初のコミットにする。
   - 以後の作業はこの作業フォルダで行う。`git rev-parse HEAD` を「基準のコミット」として記録する。
   - tools/clean_workspaces.py が消す対象にならないよう、build\.keep-workspaces.json の書き方（docs/retention.md）に合わせて印を付ける（既存の印は消さない）。
6. 結果の置き場所: target\pitcrew-YYYYMMDD\（git の外。ログ、CSV、画像、連番）。文書と、KJ に見せる画像の縮小版（1 枚 300 KB 以下。連番は並べた 1 枚にして）だけを docs\pit-crew\YYYY-MM-DD\ に置き、作業ブランチにコミットする。

## 最初に読むもの
1. CLAUDE.md（5 節の不変条件、7 節、9 節の検証の進め方、10 節の観戦アプリの作り方）、AGENTS.md、HANDOFF.md、docs/ue-architecture.md、docs/worktrees.md、docs/simapp-options.md と起動オプションの登録表 ue/Source/RaceSpectator/SimAppOptionTable.inl。
2. 今の作業員: ue/Source/RaceSpectator/ の PitCrewMesh.h・PitCrewMesh.cpp（FRig の Build と Pose）、PitCrewStage.h（Walk、ApronStance、Service、Blend、Bend、GuardCrew、時刻の定数）、PitCrewPlayback.h・PitCrewPlayback.cpp（Apply の中の GT3 と Road の作業、膝と足の押し出し、SetVisible(false) の所）、PitCrewFormula.cpp、PitCrewSetup.cpp（Scan、FindService、レポート）、PitCrewHull.h、RoadPitTimeline.h、RoadPitDimensions.h、RaceCrewMotion.h、AthleteKinematics.h。
3. 経緯: docs/pit-crew-playback.md、docs/spectator-pit-crew-animation.md、docs/spectator-athlete-motion.md、docs/spectator-pit-air-jack.md、docs/formula-pit-stance.md、docs/formula-pit-fixtures.md、docs/phase-6b-pit-procedure.md、docs/pit-team-strategy.md。tools/diagnostics/crew_motion_test.cpp、tools/ue_build/probe_pit_release_crew.ps1、check_pit_release_crew.py、check_gt3_four_wheel_pit.py。
4. 停止の長さ（読むだけ）: crates/sim-session/src/lib.rs の GT3_TYRE_SERVICE_MIN_S と tyre_time_s と refuel_s_per_kg の所、mixed.rs の min_stop、race_setup.rs の refuel_kg と REFUEL_MAX_KG、crates/sim-race/src/pit.rs（止まってからリリースまでの決まり）、crates/sim-vehicle/src/consumable.rs の ServiceRequest。
5. 記録: SimRecording.h（FSimFrame）、crates/sim-ffi/include/sim_ffi.h の SimCarStatus（pit_phase、stops、compound_id、stint_laps、fuel_kg）と SimTyreState。
6. 体: ドライバーの作り直し（PR #99）の docs/driver/ の設計と、master に入っている共通の体の部品、tools/blender/ と tools/ue_python/ のスクリプト、docs/driver/ASSETS.md。
7. 撮る・測る: RaceSpectatorQa.cpp（pitseek、pitcrewstate、shot など）、RaceQaViews.*、docs/race-spectator-frame-pacing.md、docs/perf/budget.json と tools/perf/check_budget.py、tools/check/run_checks.py、docs/snapshot/README.md。

