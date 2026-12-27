# 車パネル作り直し: 作業ノート（2026-12-27）

ブランチ `hud-panel-20261227`。基準のコミット `c3c517b5d94e5cddfcd4e97de57003d09bb93f93`（= origin/master）。
指示は [HUD-PANEL-PROMPT.md](../HUD-PANEL-PROMPT.md)。このノートは UE を動かす前に書いた。

## 場面

seed はすべて `1812594824`。周回は指定しない（既定の 5 周）。全部に `-SimAppSeed=1812594824 -SimAppVenueWalls -SimAppStopAtFinish -SimAppAudioSilentDeviceCheck` を付ける。

| 場面 | 追加の引数 | 時刻 A（冷たい） | 時刻 B（温まって減った） |
|---|---|---|---|
| S1 GT3 晴れ | `-SimAppEnableInstantReplay` | 30 秒 | 400 秒（5 周目の途中） |
| S2 Road | `-SimAppRoad` | 30 秒 | 480 秒 |
| S3 Formula | `-SimAppFormula` | 30 秒 | 300 秒 |
| S4 GT3 小雨 | `-SimAppLightRain` | 30 秒 | 400 秒 |

時刻はスクリプトの `seek:` の秒（再生の時計）。スタートの合図が数秒なので、時刻 A は「スタートから約 20 秒」にあたる。最初の回でログを読んで確かめる。

## 車

- 1 台目: その時刻のタワー 1 位。
- 2 台目: その時刻のタワー 10〜18 位で、前の車との差が 1 秒未満（`boardstate` の `bClose`）の最初の 1 台。いなければ 12 位。
- 車番は、時刻ごとに `boardstate` を 1 回取ってから下の表に書き、そのあとに撮る。

| 場面・時刻 | 先頭の車番 | 中団の車番 |
|---|---|---|
| S1 時刻 A (30 s) | #1 | #8 (P10) |
| S1 時刻 B (400 s) | #1 | #6 (P10) |
| S2 時刻 A (30 s) | #1 | #8 (P10) |
| S2 時刻 B (480 s) | #1 | #11 (P11) |
| S3 時刻 A (30 s) | #1 | #11 (P10) |
| S3 時刻 B (300 s) | #1 | #16 (P15) |
| S4 時刻 A (30 s) | #1 | #8 (P10) |
| S4 時刻 B (400 s) | #1 | #11 (P11) |

## カメラ・解像度・表示の形

- `venueview:road`（固定の 1 台のカメラ。リポジトリの画面確認と同じ）。前後で同じ。
  - `-SimAppNoDirector` は使わない。基準のコミットのままでも落ちる（コース形状を読まないので `FTrackGeometry::At` が空配列を参照。`RaceStartup.cpp` の `bUseDirector` の分岐）。このパネルとは関係ないので直さない。
- 撮る手順: `waitframes` → `pause` → `seek` → `venueview:road` → `select:N` → `wait:3` → `shot:`。
- 1080p（`-ResX=1920 -ResY=1080 -RenderOffscreen`）。qhd / 4k / 4k-upscaled は `resolution:` の操作。モニターは 2560x1440 なので、4k は `-SimAppResolutionTestDesktop` を使う。
- たたんだ形が基本。全部表示は `key:T`。全部表示・qhd・4k・4k-upscaled は、S1 の時刻 B の先頭と、S2 の時刻 B の先頭の 2 枚。

- 追記（撮影中にわかったこと）: テスト用の 4k デスクトップで `resolution:qhd` を使っても画面は 3840x2160 のままなので、qhd は `-ResX=2560 -ResY=1440` の別の回で撮る。

## 合格の値

- ダイジェスト: 製品プリセット 7 種と SIMAPP S1〜S4 が基準と完全一致。
- SIMAPP ダイジェストは、リポジトリで記録済みの定義（`tools/diagnostics/course_vfx/scenes.py digest`、2 周、`tools/check/digests.json` に値あり）を使う。撮影の場面（5 周）とは別。ダイジェストは車体の姿勢だけから作るので、`FSimFrame` に欄を足しても変わらないのが正しい。
- 重さ: S1、自動の中継カメラ、たたんだ形、`waitplay:10;perfreset;waitplay:70;quit` の 60 秒。1080p と 4k で基準は 2 回ずつ。
  - HUD の p95 ≤ 基準 2 回の平均 + 0.1 ms。
  - frame（wall）の p95 ≤ 基準 2 回の平均 + 2 回の差。
  - ほかの重いプロセスが動いた回（`meta.json` の `contaminated`）は測定にしない。
- メモリ: `max_frames × sizeof(FSimFrame)` の増え方 ≤ 5%。
- 見た目: いちばん小さい文字が 1080p で 14 pt 以上。文字と背景の比 4.5:1 以上。幅はタワーと同じ。全部表示でも画面の下にはみ出さない。4k で文字が切れず、にじまない。

## ビルドと起動

- Development は `tools/ue_build/build_app.ps1 -Target RaceSpectator`（パッケージは作らない）。
- 起動には、基準のコミットから作られた既存の Shipping パッケージ（`build/release-trunk/target/app1/package_Shipping_9be94a38...`、`SOURCE_KEY` が作業フォルダと一致）の中身を `target/hud-panel-20261227/pkg` に写し、exe と `sim_ffi.dll` だけ差し替える（`tools/check/run_checks.py` の quick と同じやり方）。`package_app.ps1` は使わない。元のパッケージは読むだけ。
- Development 版の画面には UE の警告文（VSM など）が出るので、撮影では `-ExecCmds=DisableAllScreenMessages` を前後とも付ける。
- 記録: `target/hud-panel-20261227/runs/<連番>_<名前>/` と `runs/index.csv`。

## 第1段の結果

- ダイジェスト: 基準は製品 7 種と SIMAPP S1〜S4 が記録値と一致。変更後は製品の legacy 9000 だけを取り直して一致（`de2849f867ef4b10`）。残りは第2段の最後に取る。
- メモリ: `frame_bytes` 11,136 → 11,424（+2.6%、上限 5%）。
- テスト: `cargo test -p sim-ffi` は 26 件合格、2 件は以前から ignore。全体の `cargo test --release` は未実行。
- 切り替えなしのパネル: 基準の画像と、パネルの範囲で差が 32 を超える画素は 0%。
- 文字と背景の比: 最低 5.35:1（緑のタイヤの枠の白文字）。
- 重さ: **未測定**。2 時間待ち、走れた 1 回はほかのセッションのビルドと重なって無効。測定の裏処理は時間の上限で止まった。
- 独立レビュー（`sim-ffi` の公開関数の追加）: 未実施。第2段で行う。

## KJ の返事（2026-12-27、そのまま）

> 案Bで、再生バーと同じように、マウス動かした時だけ数秒フル表示し、普段は最小限の表示にできますか？
> あと、タイヤはどのタイヤかわかるように小さく表示して　FR( front left)とか一般的な表記で

読み方: 案 B を選択。注文は (1) 再生バーと同じく、操作したあと数秒だけ全部を出し、ふだんは最小限、(2) タイヤに FL / FR / RL / RR を小さく出す。

## 第2段で確かめること（動かす前に決めた）

- 出し方は再生バーの濃さ（`ControlsOpacity`）をそのまま使う。4 秒、フェード、一時停止中は出たまま、設定で自動消去を切ると常に全部。
- 最小限: 車名・順位・名字・周回、ギア・速さ・差、4 輪（1 行ずつ）とコンパウンド。全部: それに回転バー、アクセル・ブレーキ、残りを 2 段にした 4 輪、ラップ。区間と燃料は全車表示かつ全部のときだけ。
- 画像: 4 場面 × 2 時刻 × 2 台の 1080p（全部の形）。最小限の形は S1〜S4 で 1 枚ずつ（`-SimAppBarAutoHide`、再生して 6 秒待つ）。S1・S2 は全車表示、qhd、4k、4k-upscaled も。
- 値: S1 の時刻 B で、パネルの文字と記録の値を書き出して照合（新しい操作 `carpanel`）。同じ時刻に seek し直して同じ文字になること。ピットのタイヤ交換後に残りが 100% に戻ること（ピットが出る最短の場面）。
- 重さ: 第1段と同じ 60 秒（全部の形 = 重い側）を基準と新で 2 回ずつ、1080p と 4k。
- 試験: `cargo test -p sim-ffi`、Development と Shipping のビルド、`-SimAppHudAutoHideTest`、`test_start_menu_layout.ps1`、`check_ue_structure.py`、ダイジェスト 7 種 + S1〜S4。
- 公開関数の追加と記録の欄の追加は、最後に独立レビューを 1 回。
