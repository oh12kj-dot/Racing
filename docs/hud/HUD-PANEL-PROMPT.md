# 順位表の下の車両パネルを作り直すプロンプト（車の名前とタイヤの状態を足す）

2026-12-26 作成。KJ の依頼「現在の順位表の下の、回転数などが表示されるパネルも見づらいのでリニューアルしてほしいです。車の名前も表示してほしい。タイヤの状態も」を受けて書いた。Claude Code、Codex、そのほかのコーディング用 AI のどれに貼っても同じように動く共通版（ツールごとの版は作らない）。このプロンプト自体はまだ実行していない。

## これは何か
観戦アプリの左上、順位表（計時タワー）のすぐ下にある「いま映っている車」のパネル（`SRaceHud::MakeCarPanel`）を、読みやすく作り直させる。今のパネルは小さな文字の 4 行と細い棒 2 本で、車の名前は出ず、タイヤは「前後の平均温度」を全部表示にしたときだけ 1 行で出る。このプロンプトは KJPC の AI に次をさせる。

1. 今のパネルを決めた場面・決めたカメラで撮り（1080p と 4K）、重さを測る（何も変えない）。
2. タイヤの 4 輪の状態（温度・残り・グリップ）をアプリに届ける最小の道を作る（読み出すだけ。レースの結果は変えない）。
3. 新しいパネルの案を 2 つ、切り替えスイッチの裏で実際のアプリに作り、同じ場面で撮って並べる。→ **止まって KJ が見た目を選ぶ**
4. 選ばれた案を仕上げ、1080p・WQHD・4K（原寸・拡大）で読めること、重さ、記録のメモリ、既存の試験を確かめて既定にする。→ 止まる

push もマージもしない（KJ が言うまで）。

## 今のパネル（2026-12-26、origin/master `8b4b8918` で読んだ）
- 場所: `ue/Source/RaceSpectator/RaceHud.cpp` の `SRaceHud::MakeCarPanel()`（654 行あたり）。タワーと同じ左上の縦の並びの 2 番目で、タワーの真下に出る。中身は `RaceSpectatorGameMode.cpp` の HUD の更新（3355〜3418 行あたり）が毎フレーム `FHudModel` の `Panel*` に文字列を作って入れる。
- 出しているもの:
  - 1 行目（14 pt、黄）: `#7  P3  LAP 4/8`
  - 2 行目（13 pt）: `LAST 1:31.2  BEST 1:30.8  CUR 0:42.1`
  - 全部表示（`bTowerExpanded`）のときだけ（12 pt）: 区間のベスト `S1 … S2 … S3 …`、`TYRE MEDIUM  STINT 4  F 86C  R 91C`、`FUEL 41.2 KG  STOPS 1`
  - 3 行目（13 pt）: `213 KM/H  G5  7420 RPM`（速さ・ギア・回転数が 1 行の文字だけ）
  - THR・BRK の棒（幅 120 px、高さ 8 px、ラベル 10 pt）
- 見づらい理由（読んだ範囲での見立て）: 文字が 10〜14 pt で全部同じ大きさ・同じ色、数字の幅が変わって毎フレーム揺れる、回転数は数字だけで上限が分からない、ギアが小さい、車の名前もドライバーの名前も無い、タイヤは平均温度の文字だけ。
- フォントは UE の既定（`FCoreStyle::GetDefaultFontStyle`、Roboto）、背景は黒 62% の四角。プロジェクトの ini に UI の DPI の設定は無い（UE の既定の DPI の曲線のまま）。

## 車の名前はどこにあるか
- Road（17 車種）: `RoadSportRoster.h` の `DisplayNames`（"Ferrari 296 GTB" など）。車の番号から車種は `RoadSportRoster::FamilyBySlot(Slot)`（sim の `sim_road_family_for_slot`）。
- GT3（5 車種）: `GT3Roster.h` の `DisplayName(GT3Cockpit.BodyStyle(Slot))`（"Mercedes-AMG GT3 EVO" など）。
- Formula: 今は全車 "Formula AX-26"。F1 の作り直し（PR #71 のプロンプト）が入ると、同じ形の `FormulaRoster.h` からチーム名と車名が出る予定。
- ガレージの題 `ARaceSpectatorGameMode::GarageTitle()` がすでに上の 3 つを使い分けている。ドライバーの名前は `RaceRoster::Surname`・`Label`、チームは `RaceRoster::Teams[]`（24 の架空チーム）。

## タイヤの状態はどこにあるか
- アプリに届いているもの（`SimCarStatus`）: `compound_id`（1 = GT スリック medium、2 = 雨、3 = Road の夏タイヤ）、`stint_laps`、`tyre_temp_c[2]`（前軸・後軸の平均。ドライバーのダッシュと同じ、量子化して間を置いて読む値）。
- シミュレーションの中だけにあるもの: 4 輪それぞれの `TyreThermalState`（`temp_c`、`wear` 0〜1、`grip_factor`）。`crates/sim-vehicle/src/state.rs` の `VehicleState::consumables.tyres[4]`（添字は FL、FR、RL、RR）。全クラス（Road・GT3・Formula、晴れ・雨）で消耗品は有効（`sim-session` が `set_consumables(Some(..))`）。コンパウンドの適温 `t_opt_c` と幅 `d_t_cold_c`・`d_t_hot_c` は `TyreCompoundParams`。
- **足りない道**: 4 輪の値を UE に渡す FFI が無い。最小の道は、回転数（`sim_race_engine_rpm`）やギア（`sim_race_gears`）と同じ形の、読み出すだけの関数を `crates/sim-ffi` に 1 つ足し、`SimWorker.cpp` が毎フレーム `FSimFrame` に写すこと。sim-ffi の中で `entry.vehicle.state().consumables` を読むだけなので、**sim-core・sim-driver・sim-vehicle・sim-session（走行の作り直しが変えているクレート）には触らない**。レースの計算は変わらない。
- 回転数の上限: アプリはすでに車の諸元（`assets/vehicles/*.spec.json` の `engine.limiter_rpm`）を読んでいる（GameMode の 1924 行あたり、GT3 のメーター用）。新しい FFI は要らない。

## 走っている作業との関係と、貼る時期
- **走行ロジックの作り直し（PR #87 のプロンプト、KJPC で作業中）**: 変えているのは crates/sim-driver、sim-core の world.rs、sim-session の lib.rs、drive_review。このプロンプトはどれも変えない（足すのは sim-ffi の読み出し 1 つ）。並べて動かしてよい。走行の作業の決まり「ネイティブ ABI を変えない」は向こうの作業ブランチの中の話で、こちらは関数を足すだけ（既存の形は変えない）なので、あとで master を取り込んでもぶつからない。
- **車の音（PR #85）**: RaceAudio だけ。ファイルはぶつからない。`FSimFrame` に欄が増えるので、向こうは取り込んだあと UE を作り直すだけ。
- **最適化と整理（PR #88）: 2026-12-26 に KJPC で実行中**（KJ「最適化と整理は実行中です」）。GameMode を役割ごとの部品に分け、RaceHud・SimWorker・SimRecording も見て、ファイルと関数の行数の上限・起動オプションの登録表を CI の点検（check_ue_structure.py など）に入れる。**同じファイルにぶつかる**ので、**最適化が master に入ってから貼る**。早く貼った場合は、AI が準備で気づき、第0段（何も変えない）まで進めて止まって聞く。最適化が入ったあとの master では、パネルの中身を作る処理を docs/ue-architecture.md の決まりどおりの部品として置き、検証用の起動オプションは登録表から足し、行数の上限と点検を通す（このプロンプトの「置き場所」はその決まりに合わせて読み替える）。
- **F1（PR #71）**: F1 のプロンプトはチーム名・車名を `FormulaRoster.h` に置き、HUD はそこから出すと書いている。こちらは車の名前を 1 つの関数（例 `RaceCarNames::Display(Car)`）から出し、`FormulaRoster.h` が master にあればそれを使い、無ければ "Formula AX-26" を出す。F1 が先に入ってもあとに入っても、その関数の Formula の分岐を直すだけで済む。F1 がいま HUD を変えている最中なら、準備で気づいて止まって聞く。
- **途中から再開（PR #91）**: crates の中だけで、ue と sim-ffi の ABI には触らない。ぶつからない。
- まとめると、貼るのは**最適化（PR #88）が master に入ったあと**。走行・音・途中から再開とは並べてよい。F1 とは、どちらかが先に master に入ってからが確実。1 回目に止まるのは見た目の確認なので、KJ が画面を見られる時間に貼るのがよい。

## このプロンプトが触るファイル
- 変える（ファイル名は今の master のもの。最適化が入ったあとは、HUD を作る処理が移った先の部品のファイルに読み替える）: `ue/Source/RaceSpectator/RaceHud.h`・`RaceHud.cpp`（パネルの描画）、`RaceSpectatorGameMode.cpp` か、最適化で分かれた HUD との連携の部品（パネルの中身を作っている所を新しいファイルの呼び出し 1 つにする。ほかは変えない）、`SimRecording.h`（4 輪のタイヤの欄）、`SimWorker.cpp`（写す 1 か所）、`crates/sim-ffi/src/lib.rs`・`crates/sim-ffi/include/sim_ffi.h`（cbindgen で作り直す）・`crates/sim-ffi/tests/header.rs`（読み出しの関数 1 つ）。
- 新しく作る: `ue/Source/RaceSpectator/RaceCarPanel.h`・`.cpp`（パネルに出す値を記録のフレームから作る。車の名前の関数もここか小さなヘッダー）、`docs/hud/`（設計・前後の画像の一覧・測った数字）。検証用に起動オプションを足すなら、最適化が作る起動オプションの登録表（無ければ `docs/simapp-options.md` と `tools/list_simapp_options.py` の照合）も。
- 触らない: crates/sim-core・sim-driver・sim-vehicle・sim-session・sim-race・sim-wasm、`RaceAudio.*`、`FormulaGrid.*`、`assets/**`、`ue/Config/*.ini`、タワー・地図・小窓など、ほかの HUD の部品（パネルの位置の都合でタワーとの間を直すのは可）。

## 段の一覧
- 準備: 作業フォルダ `build\wt-hud-panel-YYYYMMDD` とブランチ `hud-panel-YYYYMMDD` を origin/master から作り、ほかの作業を調べる（本体のフォルダは変えない）
- 第0段: 今のパネルを決めた場面で撮る、重さとメモリを測る（何も変えない）
- 第1段: 設計の短い文書、タイヤの読み出しの道、案 A・案 B をスイッチの裏で作って撮る → **止まって KJ が選ぶ**
- 第2段: 選ばれた案を仕上げて既定にする、解像度ごとの確認、重さ、試験 → **止まる**

## 渡し方
1. KJPC で、使うコーディング用 AI を Racing の作業フォルダ（いつものもの、`C:\AI\App_Dev\Racing`）で起動する。AI は自分で作業フォルダ `build\wt-hud-panel-YYYYMMDD` を作り、そこで作業する（本体のフォルダのブランチは切り替えない）。
2. 下の「プロンプト」の節の中身（```text から ``` の間）を、最初のメッセージとしてそのまま貼る。貼り付け用のファイルは同じ中身。
3. 第1段のあと、案 A・案 B の画像を見て「A で」「B で、ギアをもっと大きく」のように答える。第2段のあとで止まるので、画像と数字を見て、master に入れるかを決める。
4. UE のビルドが要る（Development、最後に Shipping）。レースを頭から最後まで走らせることはしない。

## 渡す前に KJ が決めること（決めなければ下の既定で進む）
1. **パネルに出すもの**: 既定は、車の名前（"Ferrari 296 GTB" など）、順位、車番と色、ドライバーの名字、先頭との差と前の車との差、最終周・ベスト・今の周、速さ、ギア、回転数（上限つきの棒）、アクセルとブレーキ、4 輪のタイヤ（温度・残り）、コンパウンドと何周目のタイヤか。区間タイムと燃料・ピット回数は全部表示のときだけ。チーム名は出さない（架空のチームなので）。
2. **タイヤの見せ方**: 既定は 4 輪の図（左前・右前・左後・右後）を温度で色分け（冷たい = 青、適温 = 緑、熱い = 赤。境目はコンパウンドの適温と幅から決める）、各輪に温度（°C）と残り（%、新品 = 100%）。グリップの数字は出さない（色を決めるのに使うだけ）。
3. **文字の言葉**: 既定は今の HUD と同じ英語の短い言葉（LAP、GAP、TYRE など）。日本語にしたいなら書き足す。
4. **大きさ**: 既定は、1080p でいちばん小さい文字 14 pt 以上、ギアと速さの数字は大きく、パネルの幅はタワーの幅に合わせる。タワーを全部表示（24 台）にしても画面の下にはみ出さないこと。
5. **数字の更新**: 既定は、速さと回転数の数字を 0.1 秒ごと（記録の 6 フレームごと、同じ時刻に戻せば同じ数字）に変える。棒は毎フレーム。
6. **案の数**: 既定は 2 つ（A: 今の場所と大きさのまま整理した案、B: 中継の画面のように数字を大きくした案）。
7. **古いパネル**: 既定は、仕上げたら新しいパネルを既定にし、古いパネルは作業中の比べのためだけに残して、第2段の最後に消す（スイッチも消す）。
8. **重さの上限**: 既定は、HUD の処理時間（`-SimAppTimingReport` の HUD の列）の p95 が今より 0.1 ms 以内、フレーム全体の p95 が基準の揺れの範囲、記録のメモリ（`sizeof(FSimFrame)` × フレーム数）の増え方が 5% 以内。
9. **push**: 既定はしない。KJ が言ったら作業ブランチを push して下書き PR にする。

## リポジトリで確かめた前提（2026-12-26、origin/master `8b4b8918`）
- パネルの中身は毎フレーム `FString::Printf` で作り直している。数字の幅が揃っていない。
- 撮る・測る道具: `-SimAppScript=`（`;` 区切り。`seek:`、`select:`、`pause`、`resolution:1080p|qhd|4k|4k-upscaled`、`perfreset`、`key:`、`hudsettings`、`barstate` など。`RunScript()`）、`-SimAppNoDirector`（自動の中継カメラを切って固定カメラにする）、`-SimAppRaceHudCapture=`（レース開始直後の画面）、F12 の画面写真（`RaceScreenshot.h`、HDR を普通の sRGB にして保存）、`-SimAppResolutionTestDesktop`（画面なし実行で 3840x2160 とみなす）、`-SimAppTimingReport=`（フレームごとの wall・game・render・GPU と、scan・parts・director・effects・audio・HUD の時間。使い方は docs/race-spectator-frame-pacing.md）、`-SimAppBroadcastHudReport=`（HUD の中身の記録）。決めた時刻に画面を撮る操作がスクリプトに無ければ、第1段の最初のコミットで検証用の操作を 1 つ足してよい（Shipping には入れない）。
- 記録: `FSimRecording` はレースの長さ分のフレームを最初に確保する（GameMode の 2090 行あたり）。起動のログに `sizeof(FSimFrame)` が出る。
- CI: master は既知の 2 件（paired_handover、formula_narrow_outward_wall）で赤。新しい失敗が無いことで判定する。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）の観戦アプリ（UE の RaceSpectator）で、左上の順位表（計時タワー）のすぐ下にある「いま映っている車」のパネルを、読みやすく作り直してください。KJ の言葉は「現在の順位表の下の、回転数などが表示されるパネルも見づらいのでリニューアルしてほしいです。車の名前も表示してほしい。タイヤの状態も」です。この KJPC で作業し、対象は今の origin/master です。レースの計算と結果は変えません。

進め方は次のとおりです。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。
- 準備: 作業フォルダとブランチを作り、走っているほかの作業を調べる（本体のフォルダは何も変えない）。
- 第0段: 今のパネルを決めた場面・決めたカメラで撮り、重さとメモリを測る（何も変えない）。
- 第1段: 短い設計、タイヤの 4 輪の値をアプリに届ける最小の道、新しいパネルの案 A と案 B を切り替えスイッチの裏で作り、同じ場面で撮って並べる。→ 止まって KJ に見た目を選んでもらう。
- 第2段: KJ が選んだ案を、KJ の注文どおりに仕上げて既定にし、解像度ごとの確認、重さ、試験をする。→ 止まって報告する。
KJ が「止まらずに最後まで」と言っても、第1段のあとの見た目の確認では必ず止まります（見た目は KJ が決めるので）。

## 検証の決まり（KJ の指示 2026-12-26。CLAUDE.md の 9 節と AGENTS.md の中身。どの段もこれに従う）
1. 先に決める: UE やレースを動かす前に、何をどの値で確かめるか、使う場面（クラス・天気・seed・時刻・車の番号・カメラ・解像度）を docs/hud/YYYY-MM-DD/notes.md に書く。決まっていないうちは動かさない。
2. ログを詳しく残す: 走らせた回は target\hud-panel-YYYYMMDD\runs\<連番>_<名前>\ に、起動の引数、コミット、画像、-SimAppTimingReport の CSV、-SimAppBroadcastHudReport の記録、起動のログ（sizeof(FSimFrame) を含む）を残し、runs\index.csv に 1 行足す。あとで一部を見たいときは、まずこのログを読む。
3. 長いフルレースはしない: このパネルの確認に、レースを頭から最後まで走らせる必要はない。場面は、スタートから決めた秒数まで先に計算させて、その時刻に移動して一時停止して撮る。タイヤの温度と残りが動いて見える時刻（例 Road・GT3 は 5 周目の途中）を選び、そこまでだけ計算させる。
4. 早めに止める: 測った値が合格の値から外れたら、その時点で打ち切り、原因を特定して 1 回で直す。
5. 最後にまとめて 1 回: 製品プリセットのダイジェスト 7 種と、SIMAPP のダイジェスト（S1〜S4）の確認は、基準のコミットと第2段の最後に 1 回ずつ。
6. ゲートは緩めない: ダイジェストの完全一致、画像の確認を省いたり緩めたりしない。
7. 報告に、UE を起動した回数と時間、ビルドの回数と時間を書く。

## 言葉の意味
- 場面: 次の 4 つ。S1 GT3 24 台・晴れ（デスクトップのショートカットと同じ引数 -SimAppVenueWalls を付ける）、S2 Road 24 台（-SimAppRoad）、S3 Formula 24 台（-SimAppFormula）、S4 GT3 の雨（-SimAppLightRain）。seed は notes.md に書いた固定の値。各場面で時刻を 2 つ（スタートから 20 秒あたりの、タイヤがまだ冷たい所と、決めた周の途中のタイヤが温まって減っている所）。車は 2 台（先頭と、中団で前の車と競っている 1 台）。
- 固定のカメラ: -SimAppNoDirector の固定カメラ、またはスクリプトの操作で毎回同じ位置・同じ車を写すカメラ。前後の画像は同じ場面・同じ時刻・同じ車・同じカメラ・同じ解像度で撮る。
- 解像度: 1080p、qhd（WQHD）、4k（原寸）、4k-upscaled（4K 拡大）。スクリプトの resolution: の値。モニターが 4K でなければ -SimAppResolutionTestDesktop を使い、使ったことを書く。
- 表示の形: タワーをたたんだ形（上位 10 台 + 映っている車の前後）と、全部表示（24 台、H でなく全部表示の切り替え。今のコードの bTowerExpanded）。
- 製品プリセットのダイジェスト 7 種: master にある docs/audit/2026-12-21/audit_digest.rs.txt を crates/sim-session/examples/audit_digest.rs に一時的に写し、`cargo run --release -p sim-session --example audit_digest -- <case> <ticks>` を app5 30000、gt3_5 30000、gt3_5_rain 30000、gt3_8 48000、legacy 9000、road 30000、road_rain 30000 で取ったもの。写したファイルは終わったら消し、コミットしない。
- SIMAPP のダイジェスト: Development 版を S1〜S4 の引数で起動したときに出る `SIMAPP digest=`。

## 絶対にしないこと（KJ が言うまで）
- GitHub への push、PR の作成・更新・マージ、ブランチの削除。ローカルの master を変えること。
- 配布版（dist\）、デスクトップのショートカット、reflect_to_desktop.ps1、package_app.ps1。
- レースの計算を変えること。crates/sim-core・sim-driver・sim-vehicle・sim-session・sim-race・sim-wasm の変更。sim-ffi に足すのは、すでにある値を読み出す関数だけ（既存の関数と構造体の形、SimRaceSetup、SimCarStatus は変えない）。
- assets/**（コース、車の諸元、音声など）、ue/Config/*.ini（出荷の既定）、RaceAudio.*、FormulaGrid.* の変更。
- タワー・地図・小窓・再生バー・字幕など、ほかの HUD の部品の見た目を変えること（パネルを置くための間の調整だけは可。変えたら画像で示す）。
- 準備で見つけた「ほかの走っている作業が変えているファイル」の変更（止まる条件を見る）。
- ほかのセッションの作業フォルダを消す・動かす・ブランチを切り替えること。本体のフォルダのブランチを切り替えること。KJ のコミットしていない変更の stash・破棄・コミット。
- 新しいフォントや外部の素材、ソフトやツールを入れること。要るなら止まって聞く。
- 自分が起動していないプロセスを止めること。

## 止まる条件（止まって KJ に報告し、返事を待つ）
- コミットしていない変更が本体にある、作業フォルダが作れない、fetch が失敗した、UE のビルドが通らない（自分の変更の前から）。
- 準備 4 で、まだ master に入っていない作業が RaceHud.*、SimRecording.*、SimWorker.*、crates/sim-ffi/ を変えている。または最適化と整理の作業（optimize-*、PR #88）がまだ master に入っていない（2026-12-26 に実行中。GameMode を分け、行数の上限と起動オプションの登録表を入れる）。このときは第0段（何も変えない）まで進めて止まり、「先にそちらを master に入れるか、今の master で進めて後で取り込み直すか」を聞く（最適化については、入るのを待つのが既定）。F1 の作業（f1-*）が HUD を変えていたら同じ。
- 基準を同じ条件で 2 回取って、ダイジェストが違った（決定性が崩れている）。
- 自分の変更で、製品プリセットのダイジェストか SIMAPP のダイジェストが 1 つでも変わった。すぐ戻し、原因を記録してから止まる。
- 第1段の終わり（見た目の確認）。KJ の返事を待つ。
- 重さかメモリの上限を、2 回直しても超える。上限を緩めたくなったときも止まる。
- タイヤの値を届けるのに、sim-ffi で読むだけでは足りず、ほかのクレートを変える必要がある。

## 準備（本体のフォルダは何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel`、`git remote -v` に github.com/oh12kj-dot/Racing）。CLAUDE.md の冒頭どおり `py -I tools/clean_workspaces.py check` を実行する。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧とブランチ名を報告する。
3. 次を記録する（最後に変わっていないことを確かめる）: 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`、`git fetch origin` のあとの `git rev-list --left-right --count master...origin/master`（差があれば一覧にする。直さない）、`dist\RaceSpectator\SOURCE_COMMIT.txt`、デスクトップのショートカットの TargetPath と Arguments（読むだけ。Save しない）。
4. 走っているほかの作業を調べる。`git branch -a --no-merged origin/master` と `git worktree list` で、まだ master に入っていないブランチと作業ツリーを並べ、それぞれが origin/master から変えているファイルのうち、ue/Source/RaceSpectator/RaceHud.*・RaceSpectatorGameMode.*・SimRecording.*・SimWorker.*・RaceCarPanel.*・FormulaRoster.h と crates/sim-ffi/ に入るものを一覧にする（`git diff --name-only origin/master...<ブランチ>`）。作業ツリーのコミットしていない変更も `git -C <作業ツリー> status --porcelain` で見る（読むだけ）。特に、最適化（optimize-*、PR #88）、F1（f1-*、PR #71）、走行ロジック（driving-*、PR #87）、車の音（sound-real-*、PR #85）。結果は docs/hud/YYYY-MM-DD/00-inventory.md の最初の節に書く。止まる条件に当たったら、第0段まで進めて止まる。
5. 作業フォルダとブランチを作る。本体のフォルダのブランチは切り替えない（ほかのセッションが同じフォルダを使っていることがある）。
   - tools/worktree/new_worktree.ps1 が origin/master にあれば（最適化の作業 PR #88 が作る予定のもの）、`-Name hud-panel-YYYYMMDD -Branch hud-panel-YYYYMMDD` で作る。無ければ `git worktree add build\wt-hud-panel-YYYYMMDD -b hud-panel-YYYYMMDD origin/master`（YYYYMMDD は今日。同じ名前があれば -2 などを付ける）。
   - ue\Content は複製せず、`New-Item -ItemType Junction -Path build\wt-hud-panel-YYYYMMDD\ue\Content -Target <本体の ue\Content>` でつなぐ（HANDOFF.md が別の素材の場所を指定していればそれに従い、理由を書く）。build\distribution と build\race-speech-generated も、起動に要るならジャンクションでつなぐ。
   - 続けて `git fetch origin hud-panel-prompt-2026-12-26` と `git checkout origin/hud-panel-prompt-2026-12-26 -- docs/hud/` で、このプロンプトを作業ブランチに取り込み、最初のコミットにする。
   - 以後の作業はこの作業フォルダで行う。`git rev-parse HEAD` を「基準のコミット」として記録する。
   - tools/clean_workspaces.py が消す対象にならないよう、build\.keep-workspaces.json の書き方（docs/retention.md）に合わせて印を付ける（既存の印は消さない）。
6. 結果の置き場所: target\hud-panel-YYYYMMDD\（git の外。ログ、CSV、画像）。文書と、KJ に見せる画像の縮小版（1 枚 300 KB 以下）だけを docs\hud\YYYY-MM-DD\ に置き、作業ブランチにコミットする。

## 最初に読むもの
1. CLAUDE.md（特に 5 節の不変条件、7 節、9 節の検証の進め方、最適化が足した「新しい機能は GameMode に足さず部品にする」の節）、AGENTS.md、HANDOFF.md、docs/simapp-options.md。最適化が master に入っていれば、docs/ue-architecture.md（部品の置き場所と形、毎フレームの順番の表）、起動オプションの登録表、tools の check_ue_structure.py・check_budget.py（ファイルと関数の上限）、docs/worktrees.md も読み、このプロンプトの置き場所とファイル名はそれに合わせて読み替える（食い違ったら向こうの決まりが優先）。
2. ue/Source/RaceSpectator/RaceHud.h・RaceHud.cpp（MakeCarPanel、MakeTower、Construct の並び、PanelBrush・Font・色）、RaceHudAutoHide.h、docs/hud-auto-hide.md。
3. RaceSpectatorGameMode.cpp の HUD の更新（FillTower のあたりと、パネルの中身を作る所。PanelTitle・PanelLapText・PanelTeleText を作っている 3355〜3418 行あたり）、GarageTitle()（車の名前の使い分け）、車の諸元を読んで limiter_rpm を取っている所（1900〜1940 行あたり）、RunScript()（スクリプトの操作の一覧）、-SimAppRaceHudCapture と -SimAppBroadcastHudReport の所。
4. 車の名前: RoadSportRoster.h、GT3Roster.h、RaceRoster.h（Surname・Label・Teams・Liveries）。master に FormulaRoster.h があればそれも。
5. タイヤ: crates/sim-vehicle/src/state.rs（TyreThermalState、ConsumableState）、crates/sim-vehicle/src/consumable.rs（TyreCompoundParams の t_opt_c・d_t_cold_c・d_t_hot_c、temp_factor、wear_factor）、crates/sim-core/src/consumables.rs（コンパウンドの番号、ダッシュの読み値）、docs/phase-6-tyres-fuel.md。読むだけ。
6. FFI の先例: crates/sim-ffi/src/lib.rs の sim_race_engine_rpm・sim_race_gears・sim_race_pedals（形、guarded、パニックの試験の一覧）、crates/sim-ffi/cbindgen.toml、crates/sim-ffi/tests/header.rs、ue/Source/RaceSpectator/SimWorker.cpp（毎フレーム写している所）、SimRecording.h（FSimFrame）。
7. 撮る・測る: docs/race-spectator-frame-pacing.md（-SimAppTimingReport と perfreset、A/B の取り方）、RaceScreenshot.h、docs/app1-results.md（スクリプトの使い方）、tools/ue_build/build_app.ps1 と HANDOFF.md のビルドの手順。

## 役割の読み替え（CLAUDE.md の Opus・Sonnet）
CLAUDE.md の役割の名前は、使っている AI に読み替える。点検を別のセッションや別のモデルに頼めない道具なら、自分で点検の項目表を作って 1 項目ずつ確かめ、そのことを報告に書く。

## 第0段: 今のパネルを撮って測る（何も変えない）
1. notes.md に、場面（上の「言葉の意味」）、seed、時刻、車の番号、カメラ、解像度、撮る表示の形、合格の値を書く。
2. 基準のコミットで UE の Development をビルドする（時間を書く）。
3. 前の画像: 4 場面 × 時刻 2 つ × 車 2 台を、まず 1080p のたたんだ形で撮る。そのうち S1 の 1 枚と S2 の 1 枚を、全部表示、qhd、4k、4k-upscaled でも撮る。パネルの所だけを切り抜いた画像と、画面全体の画像の両方を残す。決めた時刻に撮る手段が今のスクリプトに無ければ、ここでは F12 の写真か -SimAppRaceHudCapture でできる範囲だけ撮り、足りない分は第1段の最初に検証用の操作を足してから撮り直す（その旨を書く）。
4. 今のパネルの中身の表: 行ごとに、何を出しているか、文字の大きさ、色、どの値から作っているか、全部表示だけか。パネルの幅と高さ（1080p と 4K で、画面の何 % か）、タワーと地図との間。4K で文字が何 px になっているか（UE の DPI の倍率を記録する）。
5. 重さ: S1 の決めた 60 秒（ウォームアップのあと perfreset）を、1080p と 4k で 2 回ずつ -SimAppTimingReport で取る。frame・game・render・GPU・HUD の p50・p95・p99 と、2 回の差（揺れ）を表にする。起動のログの sizeof(FSimFrame) と、場面のレースの長さでの記録の大きさ。
6. 基準のダイジェスト: 製品プリセットの 7 種と、S1〜S4 の SIMAPP のダイジェストを取る。7 種は同じ条件で 2 回取り、同じことを確かめる。
7. 結果を docs/hud/YYYY-MM-DD/00-inventory.md に書き、前の画像の縮小版を docs/hud/YYYY-MM-DD/before/ に置く。止まる条件に当たっていなければ、止まらずに第1段へ進む。

## 第1段: 設計、タイヤの道、案 A と案 B
1. 短い設計を docs/hud/YYYY-MM-DD/01-design.md に書く（長くしない）。
   - パネルに出すもの（KJ が決めたもの、無ければプロンプトの最後の「既定」）。
   - 値の出どころ: 記録の 1 フレームだけから作る（同じ時刻に戻せば同じ表示になる）。今のコードと同じく、ライブのワーカーや撮っているカメラの車ではなく、表示しているフレームから作る。
   - 車の名前の関数: クラスごとに 1 か所から出す（Road は RoadSportRoster::DisplayNames[FamilyBySlot]、GT3 は GT3Roster::DisplayName(BodyStyle)、Formula は FormulaRoster.h があればそれ、無ければ "Formula AX-26"）。ガレージの題と同じ関数を使えるならまとめるが、ガレージの見た目と GameMode のほかの所は変えない。
   - タイヤの道（下の 2）、回転数の上限（諸元の limiter_rpm。車ごとに 1 回だけ読む。今の読み込みを使えるなら使い、GT3 のメーター用の値を変えない）。
   - 毎フレームの文字の作り直しを減らす方法（値が変わったときだけ FText を作る、数字の欄の幅を固定する）。
   - 置き場所: パネルの中身を作る処理は新しい部品（例 RaceCarPanel.h・.cpp）に置き、GameMode（または最適化で分かれた HUD との連携の部品）からは呼び出し 1 つにする。部品の形と毎フレームの順番は docs/ue-architecture.md の決まりに従い、Tick を勝手に足さない。描画は RaceHud.cpp の中で、MakeCarPanel を差し替える形。足したファイルと関数が行数の上限に収まることを点検で確かめる。
   - 4K の扱い: UE の DPI の倍率で文字と枠が一緒に大きくなるか、4k-upscaled でにじまないか。
2. タイヤの 4 輪の値を届ける。
   - crates/sim-ffi に、sim_race_engine_rpm と同じ形の読み出しの関数を 1 つ足す（例 `sim_race_tyres(race, SimTyreState* out, cap, written)`、車ごとに 4 輪、FL・FR・RL・RR の順）。中身は `entry.vehicle.state().consumables` の各輪の temp_c・wear・grip_factor を読んで写すだけ。消耗品が無い車は NaN。コンパウンドの適温と幅（t_opt_c、d_t_cold_c、d_t_hot_c）は、sim-ffi から読めるなら車ごとに 1 回だけ読む別の関数にする。読めなければ色は grip の温度の係数から決める方法を設計に書く（どちらにしたか報告する）。
   - cbindgen で sim_ffi.h を作り直し、tests/header.rs とパニックの試験の一覧に足す。`cargo test -p sim-ffi` を通す。既存の関数と構造体の形が 1 バイトも変わっていないこと（header の差分が足した分だけであること）を確かめる。
   - UE: FSimFrame に 4 輪のタイヤの欄を足す。メモリを抑えるため、表示に足りる細かさに丸めた小さな型にする（例 温度 0.5 °C 刻みの uint16、残りと係数は 0〜255 の uint8）。SimWorker.cpp で毎フレーム写す。sizeof(FSimFrame) の増え方と、いちばん長いレースでの記録の増え方を計算して書く（上限は「既定」の 8）。
   - ここで製品プリセットのダイジェスト 7 種のうち短い 1 つ（legacy 9000）を取り、基準と同じことを確かめる（読み出すだけなので変わらないはず。変わったら止まる）。
3. 案 A と案 B を作る。
   - 検証用のスイッチ（例 `-SimAppCarPanel=old|a|b`。既定は old のまま）で切り替える。スイッチは起動オプションの登録表に「検証用」として足し（登録表が無ければ docs/simapp-options.md に「検証用、第2段で消す」と書き、tools/list_simapp_options.py の照合を通す）、Shipping に入らない形にする。Shipping の既定の見た目はこの段では変えない。
   - 案 A: 今の場所と大きさに近いまま、行を整理して読みやすくした案（数字の幅を固定、見出しは小さく薄く、数字は大きく、ギアを目立たせ、回転数を上限つきの棒に、タイヤは 4 輪の小さな図）。
   - 案 B: 中継の画面のように、速さとギアの数字を大きくし、回転数を太い棒（上限の手前で色が変わる）、タイヤの 4 輪の図を大きくした案。
   - どちらも: 1 行目に車番の色の印、順位、車の名前、ドライバーの名字。いちばん小さい文字は 1080p で 14 pt 以上。文字と背景の明るさの差を十分に取り（WCAG の 4.5:1 を目安に、測った値を書く）、色だけで意味を伝えない（タイヤは色に加えて数字）。タワーと同じ左の線にそろえ、幅はタワーと同じ。タワーを全部表示にしても画面の下にはみ出さない（はみ出すなら、全部表示のときだけパネルを畳むなどの決まりを設計に書く）。数字は 0.1 秒ごとに変える（「既定」の 5）。
4. 撮る: 第0段と同じ場面・時刻・車・カメラで、old・a・b を撮る。1080p のたたんだ形は全部、S1 と S2 の 1 枚ずつは全部表示・qhd・4k・4k-upscaled も。パネルの切り抜きを old・a・b の順に横に並べた比べの画像を、場面ごとに 1 枚作る。
5. 重さ（案ごとに 1 回ずつ、1080p と 4k）: 第0段と同じ 60 秒で HUD と frame の p95。上限を超える案は、その旨を書いて直す（2 回直しても超えるなら止まる）。
6. 報告して止まる（下の「報告」）。KJ に見せる画像は、比べの画像（場面ごと 1 枚）と、案 A・案 B それぞれの 4k の画面全体 1 枚ずつ。

## 第2段: 仕上げて既定にする
KJ の返事（どちらの案か、直してほしい所）を notes.md にそのまま書き写してから始める。
1. 選ばれた案を KJ の注文どおりに直す。注文が両方の案の混ぜ合わせなら、それを 1 つの案として作る。
2. 既定にする: 新しいパネルを既定にし、old のパネルのコードと、検証用のスイッチ（-SimAppCarPanel）を消す（「既定」の 7）。docs/simapp-options.md からも消し、照合を通す。足した撮影用の操作は、ほかでも使えるなら残し（Shipping には入れない）、残す理由を書く。
3. 確かめる:
   - 画像: 第0段と同じ全部の場面・時刻・車で、新しいパネルを撮り直す。1080p・qhd・4k・4k-upscaled、たたんだ形と全部表示。文字が切れない、重ならない、はみ出さない、4K でにじまない。Road・GT3・Formula・雨で、車の名前とコンパウンドの名前が正しい（全クラスで、車番 1 台ずつ以上をガレージの題と照らす）。
   - 値: 決めた 1 場面で、パネルの数字（速さ、ギア、回転数、4 輪の温度と残り）を、その時刻の記録の値（-SimAppBroadcastHudReport か、検証用の書き出し）と照らし、表示の丸め以外の違いが無いこと。同じ時刻に戻して（seek）同じ表示になること。ピットでタイヤを替えたあと、残りが 100% に戻ること（記録の中にピットがある場面を選ぶ。無ければ、ピットのある最短の場面を 1 つ足す。フルレースにしない）。
   - 重さ: 1080p と 4k で 2 回ずつ。HUD と frame の p50・p95・p99 を第0段と並べる。記録の大きさ。
   - 試験: `cargo test -p sim-ffi`、header の試験、UE の Development と Shipping のビルド、-SimAppHudAutoHideTest、test_start_menu_layout.ps1、-SimAppBroadcastHudReport の既存の確認、check_ue_structure.py・check_budget.py などの既存の点検（master にあるもの。行数の上限、起動オプションの登録表）。
   - ダイジェスト: 製品プリセットの 7 種と SIMAPP の S1〜S4 が、基準と 1 ビットも違わないこと。
4. 文書: docs/hud/YYYY-MM-DD/02-result.md（前後の画像の一覧、測った数字、残したこと）。HANDOFF.md の HUD の所に 1〜2 行。CLAUDE.md 7 節の方針どおり、一時的な状態は CLAUDE.md に書かない。
5. 作業ブランチにコミットする（コミットは意味のまとまりごと）。push はしない。
6. 報告して止まる。

## 報告（各段の終わり）
KJ が読むので、短く、日本語の普通の言葉で。最初の 3 行で「何ができたか」「レースの結果（ダイジェスト）は変わっていないか」「KJ に決めてほしいこと」が分かるようにする。そのあとに、段に応じて:
- 第0段は第1段の報告に含める（止まらないので）。今のパネルの中身の表を 5 行以内で。
- 第1段: 案 A と案 B の違いを 1 行ずつ、比べの画像の場所（ファイル名）、案ごとの重さ（HUD の p95 の増え方）、タイヤの値の道（足した関数の名前、記録の増え方）、色の境目の決め方。最後に、KJ に選んでほしいこと（A か B か、直してほしい所の例: 文字の大きさ、出す項目の足し引き、言葉を日本語にするか）。
- 第2段: 前後の画像の場所、解像度ごとの確認の結果、重さとメモリの前後の表、試験とダイジェストの結果、消したもの（古いパネル、スイッチ）、master に入れるときにほかの作業へ伝えること（FSimFrame の欄が増えたので UE の作り直しが要る、など）。
- どの段も: UE を起動した回数と時間、ビルドの回数と時間、不合格・未解決・試していないもの（理由つき）、ほかの作業との関係（どのファイルを避けたか、取り込み直しが要るか）、KJ に決めてほしいこと（番号つき）。
最後に、準備 3 で記録したもの（本体のブランチ、master、ほかの作業ツリー、配布版、ショートカット）が変わっていないことを確かめて書く。

## 既定（KJ が何も言わなければこれで進む）
1. パネルに出すもの: 車の名前、順位、車番と色、ドライバーの名字、先頭との差と前の車との差、最終周・ベスト・今の周、速さ、ギア、回転数（上限つきの棒）、アクセルとブレーキ、4 輪のタイヤ（温度・残り）、コンパウンドと何周目のタイヤか。区間タイムと燃料・ピット回数は全部表示のときだけ。チーム名は出さない。
2. タイヤ: 4 輪の図を温度で色分け（冷たい = 青、適温 = 緑、熱い = 赤。境目はコンパウンドの適温と幅から）、各輪に温度（°C）と残り（%、新品 = 100%）。グリップの数字は出さない。
3. 言葉: 今の HUD と同じ英語の短い言葉。
4. 大きさ: 1080p でいちばん小さい文字 14 pt 以上、幅はタワーと同じ、タワーを全部表示にしてもはみ出さない。
5. 数字の更新: 速さと回転数の数字は 0.1 秒ごと（記録の 6 フレームごと）、棒は毎フレーム。
6. 案は 2 つ（A 整理した案、B 数字を大きくした案）。
7. 仕上げたら新しいパネルを既定にし、古いパネルとスイッチは消す。
8. 重さとメモリの上限: HUD の p95 は今より 0.1 ms 以内、frame の p95 は基準の揺れの範囲、記録の増え方は 5% 以内。
9. push しない。
```

## 貼り付け用のファイル
上の「プロンプト」の節の中身だけを抜き出したものを、`/mnt/project-files/racing-hud-panel-20261226/HUD-PANEL-prompt.txt` に置いた（Claude の Project のファイル）。中身は同じ。
