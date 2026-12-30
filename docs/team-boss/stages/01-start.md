## 準備（本体のフォルダは何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel`、`git remote -v` に github.com/oh12kj-dot/Racing）。CLAUDE.md の冒頭どおり `py -I tools/clean_workspaces.py check` を実行する。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧とブランチ名を報告する。
3. 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`、`git fetch origin` のあとの `git rev-list --left-right --count master...origin/master`、dist\RaceSpectator\SOURCE_COMMIT.txt を記録する（最後に変わっていないことを確かめる）。
4. 走っているほかの作業を調べる。`git branch -a --no-merged origin/master` と `git worktree list` で、まだ master に入っていないブランチと作業ツリーを並べ、それぞれが変えているファイル（`git diff --name-only origin/master...<ブランチ>`）のうち、止まる条件に挙げたものを一覧にする。作業ツリーのコミットしていない変更も `git -C <作業ツリー> status --porcelain` で見る（読むだけ）。セーフティカー #95、天気と時刻 #97、ドライバーの姿 #99、コースの地面 #102、ピットの人 #104 が master に入っているか、走っているかを `git log origin/master --oneline` と HANDOFF.md で確かめて書く。KJPC で UE を動かしているほかのセッションがあるかも書く（速さを測る時期を決めるため）。
5. 作業フォルダとブランチを作る: `powershell -ExecutionPolicy Bypass -File tools\worktree\new_worktree.ps1 -Name team-boss -Branch team-boss-YYYYMMDD`（YYYYMMDD は今日。同じ名前があれば -2 などを付ける）。docs/worktrees.md の手順どおり作業フォルダに移り、`.session-env.ps1` を読み込む。続けて `git fetch origin team-boss-prompt-2026-12-29` と `git checkout origin/team-boss-prompt-2026-12-29 -- docs/team-boss/` でこのプロンプトを取り込み、最初のコミットにする。`git rev-parse HEAD` を基準のコミットとして記録する。build\.keep-workspaces.json に印を付ける（docs/retention.md の手順）。
6. 結果の置き場所: target\team-boss-YYYYMMDD\（git の外）。文書と、KJ に見せる画像の縮小版（1 枚 300 KB 以下）だけを docs\team-boss\YYYY-MM-DD\ に置いてコミットする。

## 最初に読むもの
1. CLAUDE.md（5 節、7 節、9 節、10 節）、AGENTS.md、HANDOFF.md、ARCHITECTURE.md の 1 章と 10 章、docs/ue-architecture.md、docs/worktrees.md、docs/simapp-options.md と ue/Source/RaceSpectator/SimAppOptionTable.inl。
2. 作戦: docs/phase-6c-strategy.md、docs/strategy/（STRATEGY-PROMPT.md と 2026-12-29 の契約と報告）。コードは crates/sim-race/src/strategy.rs（PaceMode、PublicCar、OwnReading、「ピットの壁から見えるもの」の決まり）、crates/sim-session/src/team_strategy_v2.rs（new、update の速さの段とピットの呼び出し、request、called_compound、StrategyCarStatus、StrategyEvent）、strategy_planner.rs（pace_mode_with_preference、Decision、Rules）、strategy_tyres.rs（allowed、rain）、team_pit.rs（TeamPit、decide、Stint）、lib.rs の PACE_BIAS_PUSH / PACE_BIAS_SAVE と PitWiring（2126 行と 2144 行あたり）と step。
3. ピット: crates/sim-race/src/pit.rs（PitControl、at_call_gate、call_for_team_strategy、begin_extra_cycle、advance_for_strategy、is_called、called_tick、PitCallPolicy の窓）、docs/gt3-pit-timing.md、docs/desktop-pit-formats.md。
4. 途中から再開: docs/snapshot/README.md、docs/snapshot/2026-12-28/DESIGN-CONTRACT.md、crates/sim-session/src/checkpoint_schema.rs と ResumeInputs、crates/sim-session/examples/snapshot.rs と drive_review.rs。
5. 構成と予選: docs/race-setup/2026-12-27/DESIGN-CONTRACT.md（1 章の表と「将来の項目は 1 行足す」、6 章の保存、7 章の起動の区分、8 章の FFI）、docs/qualifying/2026-12-29/（契約 第2版: 番号はドライバーに固定）、race_setup.rs（RaceSetup の末尾、Resolved）、ue/Source/RaceSpectator/RaceSetup.*、RaceSetupDesk.*、RaceSetupScreen.*、RaceSetupTable.inl、RaceSetupSelfTest.*。
6. FFI と UE の流れ: crates/sim-ffi/src/lib.rs（SIM_FFI_ABI_VERSION は 11、sim_race_create_from_setup_with_strategy、sim_race_strategy_status、sim_race_strategy_events、sim_race_set_player_input の先例）、include/sim_ffi.h。UE の SimWorker.*（FSimRaceInputs、Run、試乗の bPlayerDrive の実時間の進め方、SetPlayerInput の受け渡し）、SimRecording.h、RacePlayback.*（LiveEdgeSeconds、待ち、試乗の表示）、RaceControls.*（今のキーの割り当て、GoLive、SkipSeconds）、RaceStrategyAbi.h。
7. 画面: RaceHud.*、RaceHudDesk.*（順位表と作戦の列）、docs/hud/、車の板（#92、docs/hud/ の 2026-12-26 以降）、RaceRoster.h、FormulaRoster.h、カメラのディレクター（docs/director-v1.md、どこで「追う車」を決めているか）。
8. 無線と実況: RaceAudio.h（無線の行の一覧、RadioPush、RadioSave、CastRadioBox、どの車の無線を流すか）、RaceAudioSpeech*.cpp、docs/commentary/design-contract.md、design-contract-2.md、notes.md（声の作り方）。
9. シリーズ: RaceSeriesDesk.*、SeriesStore.h、構成の「Race mode」と「Series results」の行。

