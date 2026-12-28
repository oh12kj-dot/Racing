# UE アプリの構造（`ue/Source/RaceSpectator`）

観戦アプリの C++ が、どの部品に分かれ、どの順番で動き、新しい物をどこへ置くかの正本。
分けた理由と採らなかった案は [DECISIONS.md の ADR-0017](../DECISIONS.md)。部品の地図の機械が読む形は [ue-structure.json](ue-structure.json)、検査は `tools/check_ue_structure.py`。

## 1. データの流れ

```
シミュレーション（Rust、sim_ffi.dll）
   ↓ FSimWorker（専用スレッド）だけが触る。60 Hz の 1 コマごと
記録 FSimRecording（足すだけ。1 コマ = FSimFrame）
   ↓ 読むだけ
再生 Playback（時計・一時停止・早送り・シーク）
   ↓
事実 Facts・IncidentLog → 絵 Field・カメラ・HUD ／ 音 RaceAudio
```

- アプリは記録を読むだけで、シミュレーションへ書き戻さない。試乗の入力（ハンドルとペダル）だけがワーカーへ行く。
- 事実（旗、周回、区間、出来事）は記録から計算する。だから、巻き戻しても同じ結果が出る。
- 乱数を使うときは、レースの種と記録のコマ番号から作る。時計や全体の乱数は使わない（[CLAUDE.md 5 節](../CLAUDE.md)）。

## 2. 部品

GameMode（`ARaceSpectatorGameMode`）は、部品を作り、決まった順番で呼ぶだけ。役割は 1 つずつ部品にある。
部品は `FRacePart` を土台にした普通の C++ クラスで、GameMode が値で持つ（`FRaceField Field{*this};`）。自分の Tick を持てない。

数字の小さい段が下。**部品が読んだり呼んだりしてよいのは、自分より下の段の部品だけ。** 同じ段どうしは触らない。

| 段 | 部品 | ファイル | 責任 |
|---|---|---|---|
| 0 | `Run` | RaceRunConfig | このレースの条件（クラス、周回、雨、種、時間、台本で動かすか）。始めるときに決めたら、あとは読むだけ |
| 0 | `Reports` | RaceReports | 計測と報告の材料の入れ物 |
| 0 | `Screen` | RaceScreen | 画面に出ているウィジェットと、HUD の中身の入れ物 |
| 1 | `Setup` | RaceSetupDesk | 次のレースの構成。起動のしかたごとにどこから読むか、起動オプションの上書き、保存と 5 つの枠。台本・ガレージ・試乗のレースは、これを使わない |
| 1 | `Playback` | RacePlayback | 記録とワーカーの持ち主、再生の時計、速さ、一時停止、追い抜きの一覧 |
| 1 | `Venue` | RaceVenueStage | コースの形、会場、風、場内の画面の板 |
| 2 | `Field` | RaceField | 車体・運転席・煙・雨・ピットの人を、再生の時刻に合わせる |
| 3 | `Facts` | RaceFacts | 旗、ゴール順、周回と区間の時間 |
| 4 | `IncidentLog` | RaceIncidentLog | コース外・停止・接触・黄旗の記録 |
| 5 | `Cabin` | RaceCabinView | 運転席の視点とマウスの取り込み |
| 5 | `FreeCam` | RaceFreeCamera | 自由視点 |
| 5 | `Pip` | RacePipWindow | 小窓（P キー）とバトルの小窓 |
| 5 | `Drive` | RaceTestDrive | 試乗の入力 |
| 6 | `View` | RaceCameraRig | 中継・ヘリ・固定のカメラの位置と向き、見通しのための持ち上げ |
| 7 | `Garage` | RaceGarageRoom | ガレージ、スタジオ、試乗の追いかけカメラ |
| 8 | `Desk` | RaceDirectorDesk | ディレクターへの材料、カットの決定、放送時間の集計 |
| 9 | `Replay` | RaceReplayDesk | リプレイとゴール後の振り返り |
| 9 | `Grid` | RaceGridShow | スタート前の場面 |
| 10 | `Display` | RaceDisplayControl | 解像度・ウィンドウ・HDR |
| 10 | `SeriesDesk` | RaceSeriesDesk | シリーズの得点と保存 |
| 11 | `HudDesk` | RaceHudDesk | HUD の中身、操作バーの自動非表示、場内の画面に出す中身 |
| 12 | `Menu` | RaceMenuFlow | 開始メニュー、設定画面の開閉、導入の画面、読み込みの表示 |
| 13 | `Controls` | RaceControls | 見る人の操作（キーと HUD のボタン）のうち、いくつもの部品にまたがるもの |
| 14 | `Summary` | RaceRunSummary | 終わりのまとめ（ダイジェスト、速さ、報告の書き出し） |
| 15 | `Qa` | RaceSpectatorQa | 台本、自己テスト、メニューと設定の試験 |
| 16 | `Startup` | RaceStartup | レースの準備の順番 |
| 17 | GameMode | RaceSpectatorGameMode | 部品を作り、決まった順で呼ぶ。ガベージコレクションに見せる参照 |

どの段からも使ってよい GameMode の窓口は `GetWorld()`、`Camera`、`AppCam`、`RaceAudio`、`Fail()` だけ。

**書いてよいのは持ち主だけ。** ほかの部品は、持ち主の関数を呼んで頼む。例外は 4 つで、`ue-structure.json` の `writers` に書いてある:
入れ物の 3 部品（`Run`・`Reports`・`Screen`）に決まった部品が書くこと、`Setup` の構成を開始メニューと構成の画面が変えること、`Startup` が始める前に入れること、`Qa` が試験のために状態を作ること。

**UObject の参照**: 部品に `UPROPERTY` は置けない。強い参照が要る物は GameMode に置く（今は `Camera` と `AppCam`）。部品は `TWeakObjectPtr` か、レベルが持つアクターだけを持つ。
`TStrongObjectPtr` で握るときは、外側（Outer）を GameMode やレベルにしない。握ったままレベルを開き直すと「Fatal World Leaks」で落ちる（雨の水滴で実際に起きた。一時パッケージ `GetTransientPackage()` を外側にする）。

### 部品の外のファイル

| 頭の文字 | 中身 |
|---|---|
| `Venue*`、`TrackMesh`、`Course*` | コース・会場・効果の形と材質。`Venue` と `Field` が使う |
| `GT3*`、`Formula*`、`Road*`、`PitCrew*` | クラスごとの車体・運転席・ピットの人。`Field` が使う |
| `RaceDirector*`、`BroadcastReplay` | カットを選ぶ計算。`Desk`・`Replay` が使う |
| `RaceHud*`、`RaceStartMenu`、`RaceSettings`、`Race*Widget` | 画面のウィジェット（Slate） |
| `RaceSectors`、`RaceOrder`、`RaceIncidentRules`、`RaceGridShots`、`CornerCompare`、`CommentaryMemory`、`SeriesStore` | UE の型を使わない計算。`tools/` の C++ 試験で確かめる |
| `RoadSculpt*.inl`、`AoyamaVenueLayout.h` | 生成物。手で直さない。大きさの検査からも外す |
| `RaceAudio*` | 音と実況。クラスは `FRaceAudio` の 1 つで、仕事ごとにファイルを分けてある（下の表） |

これらのファイルは、GameMode のヘッダを include しない。

音と実況（`FRaceAudio`）のファイル:

| ファイル | 中身 |
|---|---|
| `RaceAudio.cpp` | 始まり、1 コマごとの更新、シーク、終わり |
| `RaceAudioAcoustics.cpp` | 聞こえ方。壁、ピットの建物、金網、路面、場内のスピーカーの向き |
| `RaceAudioMix.cpp` | 音を作って混ぜる 1 サンプルごとの計算 |
| `RaceAudioTone.h` | 車ごとの機関音の数字と、音を形づくる小さな計算 |
| `RaceAudioSettings.cpp` | 音量、消音、字幕、5.1ch と、その保存 |
| `RaceAudioReport.cpp` | WAV と、何を話したかの記録 |
| `RaceAudioSpeechBank.cpp` | 録音した文。読み込み、字幕の時刻、前のレースで聞いた文 |
| `RaceAudioSpeechPlay.cpp` | 1 つの文を話す。言い回し、順番待ち、画面との一致 |
| `RaceAudioSpeechRace.cpp` | 走っている間の実況。差、バトル、周回、ピット、無線 |
| `RaceAudioSpeechEvents.cpp` | 出来事の実況。スタート前、追い抜き、事故、リプレイ、レース後 |
| `RaceAudioSpeechTopics.cpp` | 何も無いときの話題。点数で選ぶ話題、コーナー、シリーズ、予想、選手の紹介 |
| `RaceAudioCues.h` | 実況のファイルが共に使う小さな計算 |

`RaceAudioMix.cpp` の計算は、関数に出すだけでも丸めが変わり、音が 1/32768 だけ変わることがある（2026-12-27 に確かめた）。変えたら `run_checks.py` の `sound`（`tools/check/listen.py`）で前の版と比べる。

## 3. 毎フレームの順番

順番は GameMode の `Tick` の 1 か所にだけ書く。

1. メニューと読み込み（この間はここで終わる）
2. 初回だけ: 視点、HUD、キー
3. 助走の間は、記録がたまるのを待って再生を始める
4. 再生の時計を進める
5. 記録から事実を読む: 追い抜き → 旗 → 周回 → 出来事 → ピットの比べ
6. リプレイの出入り
7. 車と見た目を絵の時刻に合わせる（`Field`）
8. カメラを 1 つだけ動かす: 自由視点／スタート前の場面／ディレクター／固定 → 小窓の絵
9. 効果（排気、土ぼこり、煙、かげろう、雨、ブレーキ、黄旗）→ 場内の画面
10. 音
11. HUD
12. 台本を進める、または決めた時間で終える

守ること: カメラは 7 のあと（車の位置が決まってから）、効果と音と HUD は 8 のあと（カメラとカットの印が決まってから）。
並べ替えると、1 コマ遅れたカットや、1 コマずれた煙になる。`tools/diagnostics/visual_check/app_checks.py flow` が、カットの列とカメラの位置を基準の版と比べる。

## 4. 起動オプションと設定

- 起動オプションは `SimAppOptionTable.inl` に 1 行 1 つ。コマンドラインを読むのは `SimAppOptions.cpp` だけで、起動時に 1 回。使う側は `FSimAppOptions::Get().<項目>`。
- 表の列は、名前・分類・既定・入れた日・消してよい条件・説明。`docs/simapp-options.md` は表から作る（`py -I tools/list_simapp_options.py`）。
- 分類は 5 つ: 製品の設定 `Product`、機能を切る `Off`、前の動きに戻す `Revert`、検証 `Check`、その他 `Other`。`Revert` には消してよい条件が要る。
- 設定画面の項目も同じ表から作る（`SIMAPP_PANEL_*` の行）。`Product` の項目に `SIMAPP_PANEL_SWITCH` か `SIMAPP_PANEL_NUMBER` を 1 行足すと、設定画面に 1 行増え、保存と読み込みも付く。何を出すかはユーザーが決める。
- **起動オプションと保存した設定の両方があるときは、起動オプションが勝つ。** 画面に出したスイッチを、その回だけ切るときは `-SimAppXxx=0`。
- 2 つの検証用オプション（`-SimAppDebugVenue`、`-SimAppRoadBounds`）は Shipping に入っていない。渡すと `Saved/IgnoredOptions.txt` に名前が出る。

## 5. 新しい物を足すとき

1. **どの部品の責任か**を 2 節の表で決める。合う部品が無ければ、新しい部品か、部品の外のファイル（形・材質・ウィジェット・計算）にする。GameMode には足さない。
2. 計算だけのもの（時間、距離、順位、選び方）は、UE の型を使わないヘッダに書き、`tools/app_math_test.cpp` のような試験を付ける。部品の側は、UE の型から渡すだけにする。
3. 新しい部品は、`FRacePart` を継いで `Race<役割>.h/.cpp` に置き、`docs/ue-structure.json` に段と書いてよい部品を足し、2 節の表に 1 行足す。
4. 毎フレーム動くものは、`Tick` の 3 節の順番のどこかで呼ぶ。部品やアクターが勝手に Tick を足さない。
5. 前の動きに戻すスイッチを付けるなら、表に入れた日と消してよい条件を書く。60 日過ぎると CI が知らせる。消すかどうかはユーザーが決める。
6. 検証のためだけの処理は `RaceSpectatorQa` か `RaceQaViews` に置く。Shipping で使わないと確かめたものは `#if RACE_QA_TOOLS` で囲む。
7. 目安: 1 ファイル 1,200 行、1 関数 150 行。

## 6. 検査

| いつ | 何を | 落ちるか |
|---|---|---|
| CI | `py -I tools/check_ue_structure.py`: 大きすぎるファイル・関数が今より大きくなった、コマンドラインを読む所が増えた、検証用オプションを QA の外で読んだ、部品の向き・書いてよい部品・表の間違い | 落ちる |
| CI | 同じ検査: 新しい大きいファイル・関数、60 日過ぎた戻すスイッチ、括弧が読み取れないファイル、その変更の前からあった違反（`--since`） | 知らせるだけ |
| CI | `py -I tools/perf/check_budget.py --form`: 重さの予算の表の形 | 落ちる |
| CI | `py -I tools/check_ue_format.py`: 変えた行の書き方 | 知らせるだけ |
| CI | `py -I tools/list_simapp_options.py --check`、C++ の計算の試験（g++） | 落ちる |
| KJPC | `py -X utf8 tools/check/run_checks.py --level quick --changed`（変えるたび）／`--level merge --changed`（master に入れる前）。`merge`・`release` の全部は KJ の「はい」のあと（CLAUDE.md の 9 節） | 落ちる |

**どの構造の検査も、理由を書けば外せる。** 作業を止めるためのものではない。
- コードに書く: その行、または関数のすぐ上に `// structure-allow: <理由>`（ファイルの大きさは、最初の 5 行のどこか）。
- PR に書く（急ぐとき）: ラベル `structure-override` を付け、本文に `structure-override: <理由>` の行を書く。

外した所は `docs/optimize/overrides.md` に並ぶ（`py -I tools/check_ue_structure.py --write` が作る）。ラベルで通したものは、master に入ったあとの別の PR を落とさない（知らせるだけになる）が、一覧には「理由が無い」と出続ける。

文字として読む検査なので、見つけられない書き方もある: 参照に受けてから書く（`auto& C = Host.Clock; C.Now = 1;`）、ポインターの先に書く、独自の関数で中身を変える。レビューで見る。
分けて小さくなったら、CI が知らせる。`py -I tools/check_ue_structure.py --update` で基準を下げる。基準は下がるだけで、上がらない。

**月に 1 回の見直し**: `overrides.md` と、60 日過ぎた戻すスイッチの一覧を読み、もう要らない外しと、消してよいスイッチをユーザーに出す。

### `run_checks.py` の使い方

```powershell
py -X utf8 tools/check/run_checks.py base --dev <Development の Windows> --ship <Shipping の Windows>   # 比べる相手を 1 回だけ記録（基準のコミットごと）
py -X utf8 tools/check/run_checks.py --level quick --changed                  # 直している間。変えたファイルに関わるものだけ
py -X utf8 tools/check/run_checks.py --level merge --package <Shipping の Windows>
```

- 入力（ソース、パッケージの全ファイル、道具、比べる相手）が前と 1 バイトも違わない検証は、前の合格を使い回す。不合格は使い回さない。
- **`--changed` と `--only` は段の一部で、全部の証明ではない。** 要約にもそう書かれる。それでも、ふだんはこれを使う（CLAUDE.md の 9 節、KJ 2026-12-28「変更していない部分については検証の必要はない」）。`--level merge`・`--level release` の全部は約 1 時間以上かかるので、見込みの時間を書いて KJ の「はい」をもらってから回す。
- `--package` のパッケージが今のソースから作られていないと、始めに落ちる（`package_app.ps1` が書く `SOURCE_KEY.txt` で見分ける）。
- 実行中に入力が変わった検証は不合格になる。

### 3 つの段が保証すること

| 段 | 保証すること | 保証しないこと |
|---|---|---|
| `quick` | ビルドが通る。構造・オプション・計算の試験。短いレースのダイジェスト。固定視点の一部 | 全区間の決定性、速さ、音 |
| `merge` | S1〜S4 の全区間のダイジェスト、カメラの記録、自己テスト、画面の一式、固定視点の全部、速さの予算、Rust を変えたなら全試験 | 長いレース、耳での確認 |
| `release` | `merge` の全部に加えて、配布パッケージの中身、8 周のレース、録音と見比べの材料 | 耳と目での最後の判断（ユーザーがする） |
