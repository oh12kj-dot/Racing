## 準備（本体のフォルダは何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel`、`git remote -v` に github.com/oh12kj-dot/Racing）。CLAUDE.md の冒頭どおり `py -I tools/clean_workspaces.py check` を実行する。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧とブランチ名を報告する。
3. 次を記録する（最後に変わっていないことを確かめる）: 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`、`git fetch origin` のあとの `git rev-list --left-right --count master...origin/master`（差があれば一覧にする。直さない）、`dist\RaceSpectator\SOURCE_COMMIT.txt`、デスクトップのショートカットの TargetPath と Arguments（読むだけ。Save しない）、`py -I tools/worktree/content_lock.py status`。
4. 走っているほかの作業を調べる。`git branch -a --no-merged origin/master` と `git worktree list` で、まだ master に入っていないブランチと作業ツリーを並べ、それぞれが origin/master から変えているファイルのうち、このプロンプトが変えるファイル（下の「触るファイル」）に入るものを一覧にする（`git diff --name-only origin/master...<ブランチ>`）。作業ツリーのコミットしていない変更も `git -C <作業ツリー> status --porcelain` で見る（読むだけ）。特に、コースの地面（course-ground-*、PR #102）、ドライバー（driver-*、PR #99）、予選（qualifying-*、PR #103）、セーフティーカー（safety-car-*、PR #95）、時刻と天気（weather-time-*、PR #97）、ピットの作業員（pitcrew-* / pit-crew-*、PR #104）、ドライバーの能力（abilities-*、PR #105）。いま UE のビルドやゲームやレースの計算が動いているかも見る（読むだけ。止めない）。結果は docs/mech-trouble/YYYY-MM-DD/00-inventory.md の最初の節に書く。
5. 作業フォルダとブランチを作る。本体のフォルダのブランチは切り替えない。
   - `powershell -ExecutionPolicy Bypass -File tools\worktree\new_worktree.ps1 -Name mechtrouble -Branch mech-trouble-YYYYMMDD`（YYYYMMDD は今日。同じ名前があれば -2 などを付ける）。docs/worktrees.md の手順どおり、作業フォルダに移って `.session-env.ps1` を読み込む。
   - 続けて `git fetch origin mech-trouble-prompt-2026-12-29` と `git checkout origin/mech-trouble-prompt-2026-12-29 -- docs/mech-trouble/` で、このプロンプトを作業ブランチに取り込み、最初のコミットにする。
   - 以後の作業はこの作業フォルダで行う。`git rev-parse HEAD` を「基準のコミット」として記録する。
   - tools/clean_workspaces.py が消す対象にならないよう、build\.keep-workspaces.json の書き方（docs/retention.md）に合わせて印を付ける（既存の印は消さない）。
6. 結果の置き場所: target\mechtrouble-YYYYMMDD\（git の外。ログ、CSV、画像）。文書と、KJ に見せる画像の縮小版（1 枚 300 KB 以下）だけを docs\mech-trouble\YYYY-MM-DD\ に置き、作業ブランチにコミットする。

## 最初に読むもの
1. CLAUDE.md（2 節の設計の権限、5 節の不変条件、9 節の検証の進め方、10 節の観戦アプリの作り方）、AGENTS.md、HANDOFF.md、ARCHITECTURE.md、DECISIONS.md、docs/worktrees.md、docs/snapshot/README.md、docs/simapp-options.md。
2. 今の損傷と消耗: docs/contact-consequence.md、crates/sim-core/src/contact.rs、world.rs の set_contact_consequence と step の接触の所、crates/sim-core/tests/contact_consequence.rs、crates/sim-vehicle/src/vehicle.rs（record_contact_power_loss、drive_scale）、powertrain.rs（gear、shift_timer、リミッター、drive_scale）、consumable.rs、docs/phase-6-tyres-fuel.md、docs/strategy/。
3. 受け皿: crates/sim-session/src/lib.rs（update_track_hazards、schedule_retire、configure_contact_consequence、Pb2Config）、incidents.rs、stewards.rs、team_pit.rs、team_strategy_v2.rs、crates/sim-race/src/state.rs（retire）と pit.rs と strategy.rs、docs/stopped-car-on-track.md、docs/penalty/、docs/race-setup/、docs/qualifying/。
4. 路面: crates/sim-core/src/ground.rs（GroundProbe の実装、表面の種類）、crates/sim-vehicle/src/ground.rs（GroundHit の grip、rolling_resistance）。
5. 画面と音: ue/Source/RaceSpectator/ の SimWorker.*、SimRecording.h（FSimFrame）、RaceHud.*、RaceHudCarPanel.*、RaceIncidentLog.*、RaceAudioSpeechEvents.cpp（CastRetired、CastSlowCar）、BrakeLockSmoke.*、CourseSmoke.*、GT3Effects.*、RaceSetup.*、RaceSetupDesk.*、docs/commentary/、docs/sound/。

