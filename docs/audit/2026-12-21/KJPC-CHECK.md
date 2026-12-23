# KJPC 確認記録（監査修正 PR #78、2026-12-22〜23）

対象: 下書き PR #78（ブランチ `audit-fixes-2026-12-21`、先頭 `4dff2005`）。修正はクラウド（Linux）で作られ、KJPC（Windows）では未確認だった。本書は KJPC で「確かめて記録した」結果であり、新しい修正はしていない（ビルドを通すための修正も不要だった）。
作業ブランチ: `kjpc-check-audit-20261222`（ローカルのみ、push していない）。生ログ・画像は `target/kjpc-check-audit-20261222/`（git の外）。

## 準備（何も変えていない段階の記録）

- 作業ツリー: `C:\AI\App_Dev\Racing`（`ue/Content` がある通常ツリー。開始時クリーン、ブランチ `art/road-supra-reference-rebuild`、HEAD `dbe966ca`）。
- `master` (`2df8791a`) = `origin/master` (`2df8791a`)、差 0 件。
- 配布版 `dist\RaceSpectator\SOURCE_COMMIT.txt` = `950e13a14132da06b1fbaadcabedadb578a70793`。
- デスクトップ `Race Spectator.lnk`: TargetPath `C:\AI\App_Dev\Racing\dist\RaceSpectator\RaceSpectator.exe`、Arguments `-SimAppVenueWalls`、作業フォルダ `C:\AI\App_Dev\Racing\dist\RaceSpectator`。
- `py -I tools/clean_workspaces.py check`: 0 FAIL, 0 WARN。
- `git worktree list`（開始時）: 本体 + `build/road-z-mustang-m2`、`build/supra-production-desktop`、`build/supra-production-surfaces`、Orca の `staghorn`/`tilapia` 等。
- merge-base `abd3c6a0c91c343195d06c247b591c8247c35e89`（指示どおり `abd3c6a0` 始まり）。

### 作業中の外部変更（記録しておく）

- 作業ブランチに私以外のコミットが2件入った（2026-12-22 22:41 `ba6eb26f`、22:56 `554d645e` Revert）。中身は `docs/car-references/measurements/{m2,mustang,z}/notes.md` 各7行の追加とその打ち消しで、`4dff2005` との正味差分はゼロ。
- 2026-12-23 00:27、別セッションがローカル `master` を `d55f487d`（`art/road-z-mustang-m2` の統合）へ進め（reflog `push`）、00:40 に配布版を `d55f487d` へ反映した。`origin/master` は `2df8791a` のまま（ローカル master は 12 コミット先行、未push）。第3段の前後比較はこの変更後の値（`master`=`dist`=`d55f487d`）で行い、第3段中は変わっていないことを確認した。

## 第1段: Rust（修正前 `abd3c6a0` と修正後）

| 検査 | 修正前 | 修正後 |
|---|---|---|
| `cargo build --release --workspace` | 成功 | 成功 |
| `py -I tools/test-fast.py` | 1167 合格 / 1 失敗 / 149 ignore | 1175 合格 / 1 失敗 / 156 ignore |
| 失敗テスト | `paired_handover_keeps_a_real_shoulder_open` のみ | 同じ1件のみ（修正後にだけ落ちるテストなし） |
| `cargo test --release -p sim-session --test launch_shoulder` | ― | 1 合格 / 1 失敗。文面は `hard contact while releasing car 6 at 1245`（TODO.md の次の手順用に記録。直していない） |

製品プリセットのダイジェスト（`audit_digest.rs.txt` を両ツリーの example に一時複写、終了後削除し `git status` クリーンを確認）:

| case | ticks | 修正前 (KJPC) | 修正後 (KJPC) | クラウド `digests-after.txt` |
|---|---|---|---|---|
| app5 | 30000 | 89e419731923fcdd | 同左 | 同左 |
| gt3_5 | 30000 | b53256d20202919d | 同左 | 同左 |
| gt3_5_rain | 30000 | 1d80a93e8b997c00 | 同左 | 同左 |
| gt3_8 | 48000 | f297119fbaec28a0 | 同左 | 同左 |
| legacy | 9000 | de2849f867ef4b10 | 同左 | 同左 |
| road | 30000 | b5692693ebe67989 | 同左 | 同左 |
| road_rain | 30000 | afda28e001c50922 | 同左 | 同左 |

→ 7種とも修正前＝修正後＝クラウド値で一致（Windows と Linux の数学関数差も出なかった）。

sim-ffi と実行時:
- `ref_digest.py --mode frames --setup app --preset 2 --mixed 2`: 修正前後とも `digest=0x0a38db406eb8b89e`、nan=0。
- `app_race_check.py --seed 1812594824`: 修正前後とも同一 JSON（`ok=true`, leader_finish_tick 20893, passes 9, nan 0）。
- `smoke_test.py`（修正後のみ）: `ok=true`、エラー・警告なし。

追加した CI 検査（修正後、KJPC）:
- clippy（sim-core/sim-session/sim-ffi/sim-wasm、lib）: 成功。
- sim-driver 超越関数: **18件**（budget のまま）。
- Python 単体: `tools` 37件 OK、`tools/ue_build` 5件 OK（`test_clean_workspaces.py` は一時リポジトリ方式で Windows でも通過。本物のショートカット/dist には触れていない）。
- Repo-only drift 6本: 全部 exit 0。
- C++ 単体2本（VS18 `cl /std:c++17 /EHsc /O2`、g++ なしのため）: 両方 PASS、exe は `target\kjpc-check-audit-20261222\cpp\`。
- `test-fast.py --check-timed`: `TIMED in sync: 11 targets`。`distribution.py preflight`: OK。

## 第2段: UE

- Editor ビルド（`build_app.ps1`、Development）: exit 0、C 系警告 0件。修正は不要だった。
- Shipping（`package_app.ps1 -Config Shipping -NoMirror`）: 1回目は別セッションの UBT 使用中（`ConflictingInstance`、exit 10）で失敗したが、相手の終了を待って再実行し exit 0。アーカイブ `target/app1/package_Shipping_7217d48b6975479eb0b05c586a2e462e/Windows`（警告0件、音声バンクは既定の `build/race-speech-generated` 3000本）。
- 自己テスト（Shipping exe、`-nullrhi`）: `-SimAppDirectorTest` / `-SimAppFacilityTest` / `-SimAppRoadDetailTest` / `-SimAppVenueSightTest` すべて終了コード 0（コード上 0=全件合格、4=失敗）。
- `run_m4.ps1 -Seed 1812594824`（Editor、5周、87カット）: A1 短カット0 合格、**A2 確定窓 7/8 で不合格（既知どおり）**、**A3 交代窓 7/8 = 87.5% で基準（≥83%）合格**（HANDOFF の既知記録は master で 7/8・6/8）、A4 最長12.00s 合格、A5 air_battle 0.741 合格、A6 air_leader 18.7% 合格、A7 distinct 22 合格、A8 pingpong 0 合格、A9 onboard 0% 合格、A10 平均4.85s 合格、A11 Wide 8本（早い1本あり）合格、A12 自己テスト合格、A13 ハッシュ一致（下記）・NaN 0。ただし frame p95 は録画中の 66.96 ms と異常値で、悪化判定はできなかった（starved 0、録画負荷要因）。
- UE ログの digest と `ref_digest.py` の関係: UE `digest=0x29b3dce8377214db`（preset=2, mixed=2, seed=1812594824, 61200 tick）= `ref_digest.py --setup app --mode frames --preset 2 --mixed 2 --ticks 61200 --seed 1812594824` の値と一致。
- Shipping 起動スモーク（`-RenderOffscreen -nosound -unattended -SimAppSeconds=8`）: 新規 UserDir 1回目は D3D12 residency（`No command list slot was available`）で exit 3、同一フォルダ再実行も exit 3、別の新規フォルダでは exit 0、既定 UserDir では exit 0。配布版の新規 UserDir は2回とも exit 0。冷たいキャッシュでの初回コンパイル集中による flaky と判断（#78 由来とみる根拠なし。再現しても別フォルダで通る）。
- 起動オプションのキャッシュ化（#78）:
  - `-SimAppGarageMenuTest`: ログに `SIMAPP garage begin class=gt3 entries=24`（メニューから V キー経由でガレージ入り）✓。なお条件は `-SimAppVenueWalls` かつ非 automation のときだけメニューが出る（`-unattended` やスクリプト付きではレースが直接始まる）。
  - `-SimAppDriveInput=1_0_-0.2` + `-SimAppDriveLog`: `SIMAPP drive ... in=1.00/0.00/-0.20` が毎回記録され車が動き、対照（DriveInput なし）は `in=0.00/0.00/0.00` ✓。
  - `-RenderOffscreen`: コックピットで capture フラグはウィンドウ実行時と同じ 1（従来どおり。オフスクリーンでは画面が無いため実マウスは捕捉されない）。キャッシュ化で条件の意味は変わっていない。
  - `-SimAppNoRearView`: コックピット状態レポート `rear_captures=42, rear_visible=1` → `rear_captures=0, rear_visible=0`、画像でも後方画面の有無を確認 ✓。`-nullrhi` では自己テスト4件が exit 0（後方画面の生成を試みずに終了）。
  - `-SimAppNoPip`: ImmersionReport `pip_disabled_cmdline=1`（なしでは `0`）✓。短い走行ではどちらも `pip_captures=0` のため画像での差はなし。
  - `-SimAppVoiceCastReport=<path>`: ファイルが書かれた（81,469 bytes、トレース含む）✓。
  - 画像は `target/kjpc-check-audit-20261222/` に保存（コックピット対照など）。
- 音声の新しい警告: Editor 5周ログに `LogRaceSpectator: Warning` は0件。同梱バンク3005 WAV 全件を LoadMono 基準（10秒超・48kHz 16bit モノラル以外）で検査しても拒否対象は0件だった。警告を出すコード自体はビルド確認済みだが、実ファイルで警告経路は通らなかった（全ファイル正常なため）。
- 範囲検査を足した所を含む3クラス走行（Editor、`-nullrhi`、8倍速、5周、seed 1812594824）: GT3（preset2/mixed2）・Formula（preset2/mixed0）・Road（preset2/mixed4）とも exit 0、NaN 0、`LogRaceSpectator` の Error/Warning 0件、ensure なし、完走（finish_frame あり）。

## 第3段: PowerShell

- 構文（PowerShell 5.1 `Parser::ParseFile`）: `reflect_to_desktop.ps1` / `package_app.ps1` ともエラー0件。
- robocopy `/R:2 /W:5`: コピー先ファイルを開いたまま（内容変更後）実行 → 約10秒で exit 8（エラー32共有違反、再試行2回）。無期限再試行しないことを確認。一時フォルダは削除済み。
- `reflect_to_desktop.ps1` は使い捨て複製（`%TEMP%\reflect-test-20261223`、`git clone --no-hardlinks`、remote 削除）でのみ `-NoBuild` を実行:
  - 通常: exit 0、複製の master に統合（`ff5c76c8`）、`build\tmp-reflect-merge` と lock が残らない。
  - a. `build\tmp-reflect-merge` に通常フォルダ+開いたファイル: exit 10、master 不変 ✓。
  - b. `.git\reflect.lock\pid` に生存中 PID、更新時刻4時間前: exit 2「another reflect is running」✓。
  - c. pid が存在しない番号+4時間前: 古い lock として消して続行、exit 0 ✓。
  - d. master と競合するブランチ: `CONFLICT (content)` の後 exit 3、`merge --abort` され複製 master 不変 ✓。
  - 複製の作り方の補足: clone 直後はローカル master が無いため `d55f487d` から作成し、監査版スクリプトを複製の `reflect-test` ブランチに取り込んでから実行した（master 由来のままだと旧版スクリプトになるため）。
  - 第3段の間、本物の `master` / 配布版 / ショートカットは不変（前後とも `master`=`dist`=`d55f487d`、ショートカット先・引数同じ）。複製と `%TEMP%\reflect-test-dist` は削除済み。本番手順2〜3は走らせていない。

## 第4段: KJ の目視・耳確認

未実施（KJ の返事待ち）。比較画像4組は `target/kjpc-check-audit-20261222/stage4/compare-01-seek60.png`、`compare-02-seek120.png`、`compare-03-seek200.png`、`compare-04-cockpit.png`（左=現在の配布版 `d55f487d`、右=修正後 Shipping アーカイブ、同一シード・同一再生時刻。画素差の小さい順に 120/200/コックピット≒0.7、60 は 4.3/255）。起動コマンドは最終報告に記載。

一般車（Road）でも確認できる。Road の比較2組（`compare-road60.png`、`compare-road150.png`、画素差はいずれも約0.3/255）も同じフォルダにある。Road で見る場合は起動引数に `-SimAppRoad` を足す（例: 修正後 exe に `-SimAppVenueWalls -SimAppRoad`）。

KJ の返事: 2026-12-23「問題ないです。進めてください」（GT3 の比較画像と Road の比較画像の両方を確認。起動コマンドも上の PowerShell 形で渡し済み）。その後、色・後方画面・バトル小窓など項目ごとの画像ガイドをこのチャットで提示し、KJ は「全て問題ないです」と再確認した。

## 第5段: 現在の origin/master への試し重ね（ローカルのみ）

- `origin/master` (`2df8791a`) から `kjpc-check-audit-on-master-20261223` を作り、`kjpc-check-audit-20261222` をマージ: **競合なし**（ローカルマージコミット `28df54d2`、push していない）。
- 重ねた結果の `py -I tools/test-fast.py`: 1182 合格 / 1 失敗 / 156 ignore（86 バイナリ）。失敗は既知の `paired_handover_keeps_a_real_shoulder_open` のみで文面も同じ（`hard contact while releasing car 6 at 1245`）。
- `origin/master` 単独（別ワークツリー `build\kjpc-check-master`、比較後に除去）: 1174 合格 / 1 失敗 / 149 ignore（84 バイナリ）、失敗は同じ1件。
- → 重ねたことで増えた失敗はない。合格+8・ignore+7・バイナリ+2 は監査側で足したテスト等による差。ダイジェストは sim-driver 側の変更（`73e53521` 等）があるため第1段の値とは違ってよいため、ここでは比べていない。
- このマージを本物にするかどうか（PR #78 のマージ、reflect 本番手順の使用）は KJ の決定待ち。

## 私のコミット

なし（コード修正は不要だった）。本書と HANDOFF 注記のコミットのみ。作業ブランチには上記の外部コミット2件（正味差分ゼロ）が含まれる。

## 確かめられなかったこと

- 音声警告のコード経路（実ファイルが全て正常で警告が出ないため。コードとビルドのみ確認）。
- `-RenderOffscreen` 時の実際の OS マウス捕捉（オフスクリーンでは意味を持たないため、フラグ値の一致で確認）。
- `-SimAppNoPip` の画像差（短い走行では pip 自体が出なかったため、レポート値で確認）。
- A13 の frame p95 悪化判定（録画で 66.96 ms と異常値だったため）。
- GitHub Actions 上の CI 初回実行と wasm32 ビルド（本確認の範囲外）。
- 画面の細部（第4段は KJ の目視に委ねる）。
