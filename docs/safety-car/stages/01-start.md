## 準備（本体のフォルダは何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel`、`git remote -v` に github.com/oh12kj-dot/Racing）。CLAUDE.md の冒頭どおり `py -I tools/clean_workspaces.py check` を実行する。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧とブランチ名を報告する。
3. 次を記録する（最後に変わっていないことを確かめる）: 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`、`git fetch origin` のあとの `git rev-list --left-right --count master...origin/master`（差があれば一覧にする。直さない）、`dist\RaceSpectator\SOURCE_COMMIT.txt`、デスクトップのショートカットの TargetPath と Arguments（読むだけ）。
4. 走っているほかの作業を調べる。`git branch -a --no-merged origin/master` と `git worktree list` で、まだ master に入っていないブランチと作業ツリーを並べ、それぞれが origin/master から変えているファイルのうち、crates/sim-race/、crates/sim-session/、crates/sim-core/src/world.rs、crates/sim-driver/、crates/sim-ffi/、ue/Source/RaceSpectator/ の SimWorker.*・SimRecording.*・RaceYellowFlags.*・RaceHud.*・RaceSpectatorGameMode*・RaceDirector*・RaceAudio.*・RaceVenuePA.*、tools/ue_build/ に入るものを一覧にする（`git diff --name-only origin/master...<ブランチ>`）。作業ツリーのコミットしていない変更も `git -C <作業ツリー> status --porcelain` で見る（読むだけ）。特に走行ロジック（driving-v2-*）、車の音（sound-*）、最適化（optimize-*）、途中から再開（snapshot-*）、順位表の下のパネル（hud-*、panel-*）、ドライバーの個性（personality-*）、接触とペナルティ（penalt*、contact*）、タイヤと燃料の作戦（strategy*、tyre*、fuel*）。どれが master に入っているかを `git log origin/master --oneline` と HANDOFF.md で確かめて記録する。crates/sim-session/src/incidents.rs がどこかにあるかも調べる。結果は docs/safety-car/YYYY-MM-DD/00-inventory.md の最初の節に書く。ここで止まる条件に当たったら、決められた所まで進めて止まる。
5. 作業フォルダとブランチを作る。本体のフォルダのブランチは切り替えない（ほかのセッションが同じフォルダを使っていることがある）。
   - tools/worktree/ に作業フォルダを作るスクリプト（最適化の作業 PR #88 が作る予定のもの）が origin/master にあれば、それで作る。無ければ `git worktree add build\wt-safety-car-YYYYMMDD -b safety-car-YYYYMMDD origin/master`（YYYYMMDD は今日。同じ名前があれば -2 などを付ける）。
   - 第4段からは UE を使うので、ue\Content は複製せず、`New-Item -ItemType Junction -Path build\wt-safety-car-YYYYMMDD\ue\Content -Target <本体の ue\Content>` でつなぐ。どちらの ue\Content をつなぐか（本体か build\release-trunk か）は HANDOFF.md の記述で決め、理由を書く。build\distribution と build\race-speech-generated も、要るならジャンクションでつなぐ。素材（ue\Content、音声バンク）を書き換えるのは第4段の SC の車の素材と第5段の音声の生成だけで、そのときは最適化の作業が決めた素材の印（build\locks\ など。あれば）に従う。
   - 続けて `git fetch origin safety-car-prompt-2026-12-26` と `git checkout origin/safety-car-prompt-2026-12-26 -- docs/safety-car/` で、このプロンプトを作業ブランチに取り込み、最初のコミットにする。
   - 以後の作業はこの作業フォルダで行う。`git rev-parse HEAD` を「基準のコミット」として記録する。
   - tools/clean_workspaces.py が消す対象にならないよう、build\.keep-workspaces.json の書き方（docs/retention.md）に合わせて印を付ける（既存の印は消さない）。
   - cargo の target は作業フォルダの中にする（ほかのセッションのビルドとロックを取り合わないため）。
6. ほかのセッションとの重なり: KJPC で最適化の作業が速さを測っている間に cargo や UE を回すと、その測定が汚れる。長く回す前に `Get-Process` で UnrealEditor・RaceSpectator・UnrealBuildTool・ShaderCompileWorker を見て、測定中らしければ 5 分待つか、短い作業を先に進める。ほかのセッションのプロセスは止めない。
7. 結果の置き場所: target\safety-car-YYYYMMDD\（git の外。ログ、CSV、画像、音声の確認用の束）。文書は docs\safety-car\YYYY-MM-DD\ に置き、作業ブランチにコミットする。

## 最初に読むもの
1. CLAUDE.md（2 節の Opus の判断が要るもの、5 節の不変条件、9 節の検証の進め方）、AGENTS.md、HANDOFF.md、ARCHITECTURE.md、DECISIONS.md の ADR の書き方、TESTING.md、docs/product-preset.md、docs/simapp-options.md。
2. レースの状態: crates/sim-race/src/state.rs（RaceState、allowed、is_held、race_runs、RaceControl）、crates/sim-race/tests/state.rs、pit.rs（update_running、race_running）、blue_flag.rs、strategy.rs（PublicCar、OwnReading）、lib.rs。
3. 局所の黄旗: docs/stopped-car-on-track.md（全部。4 節と修正 1〜4 の、黄旗の区間の速さ、区間の中で抜かない決まり、隊列の速さ、ペダルでの上限の守り方）と docs/stopped-car-on-track-results.md、crates/sim-session/src/lib.rs の step_one・update_track_hazards・track_incidents・needs_track_recovery・on_track・recovery_due・schedule_retire、crates/sim-core/src/world.rs の set_track_hazards・set_track_incidents・DriverObservation、crates/sim-driver/src/ の hazard と yellow の所（decision/hazard.rs、eye.rs、driver.rs の near_hazard・queue_cap・速度の上限を組む所）。読むだけ。
4. ピット: crates/sim-track/src/pit.rs（PitLaneDef）、docs/phase-6b-pit-procedure.md、sim-session の pit の配線（team_pit.rs も）。
5. FFI と UE の受け取り: crates/sim-ffi/src/lib.rs（SIM_FFI_ABI_VERSION、SimCarStatus、sim_race_passes の形）、crates/sim-ffi/include/sim_ffi.h、UE の SimWorker.*、SimRecording.*（FSimFrame）、RaceYellowFlags.*、RaceHud.*、RaceSpectatorGameMode*（YellowFlags を呼ぶ所、順位表）、RaceDirector*、VenueRoadDetail.cpp（マーシャルと旗の柱）、VenueFlagCloth.h、BroadcastReplay.*（巻き戻し）。
6. 実況と場内放送: RaceAudio.cpp・RaceAudio.h（CastYellow、FRaceIncidentNote、DispatchScored）、RaceVenuePA.*、docs/commentary/design-contract.md と design-contract-2.md、docs/commentary-common-gaps.md、docs/broadcast-liveliness.md、docs/screen-match.md、tools/ue_build/README-speech.md、render_race_speech.py（BANNED、BANNED_ALLOWED）、render_venue_pa.py、check_voice_semantics.py、distribution.py の SPEECH_BANK_SIZES。
7. 実際の基準: crates/sim-core/tests/pb2_acceptance.rs の 820〜880 行目、docs/overtaking-v3-step5.md の表。
8. 走行の作業と途中から再開の仕組みが master に入っていれば: docs/driving/ の Design Contract と結果、そのスイッチと指標の道具。docs/snapshot/ の Contract、保存の形式と CLI。

