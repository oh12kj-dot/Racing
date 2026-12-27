# 第2段: コードの整理

`ue/Source/RaceSpectator` を、見た目・音・レースの結果・キー操作を変えずに、役割ごとの部品に分けた。設計は [DESIGN-CONTRACT.md](DESIGN-CONTRACT.md)、これからの置き場所の決まりは [docs/ue-architecture.md](../../ue-architecture.md)。

## 1. 前と後

数え方: `tools/check_ue_structure.py` と同じ字句の読み方。生成物（`RoadSculpt*.inl`、`AoyamaVenueLayout.h`）は除く。関数はヘッダの中のものも数える（第0段の表は .cpp を中心に数えたので、数が少し違う）。

| | 前 | 後 |
|---|---|---|
| ファイル / 行 | 165 / 57,626 | 242 / 62,677 |
| 1,200 行を超えるファイル | 6 | 1（`RaceAudio.cpp`） |
| 150 行を超える関数 | 46 | 38 |
| 300 行を超える関数 | 23 | 20 |
| 最長の関数 | 1,374 行（`FGT3Cockpit::Bind`） | 928 行（`FPitCrewPlayback::Apply`） |

| ファイル | 前 | 後 |
|---|---|---|
| `RaceSpectatorGameMode.cpp` / `.h` | 7,221 / 650 | 413 / 114 |
| `RoadCarGrid.cpp` | 3,910 | 1,021 |
| `PitCrewPlayback.cpp` | 2,563 | 1,086 |
| `GT3Cockpit.cpp` | 2,397 | 1,127 |
| `RoadNewCoupeArt.h` | 1,770 | 1,167 |

全体の行数が 5,000 行ほど増えたのは、ファイルの頭の include、部品の宣言、起動オプションの登録表の分。

## 2. 部品

25 個。一覧と責任、依存の向きは [ue-architecture.md の 2 節](../../ue-architecture.md)。前の関数がどこへ行ったかは [gamemode-map.md](gamemode-map.md)。

## 3. 直した「書き写された条件」

| 条件・計算 | 前 | 後 |
|---|---|---|
| 青山リングのコースか | 13 か所（ほかに `RaceAudio` に 1 か所） | `FTrackGeometry::IsAoyamaRing()`。`RaceAudio` の 1 か所は残した |
| 小窓・後方の画面の絵を撮る部品の作り方 | 3 か所 | `MakeSmallView()`（`SmallView.h`） |
| 8 周のピットの比べをするレースか | 3 か所 | `FRaceRunConfig::IsPitComparisonRace()` |
| ガレージがキーを受けるか | 8 か所 | `FRaceGarageRoom::TakesKeys()` |
| 車とコマの番号が範囲の中か | 3 か所 | `FRaceFacts::HasCar()` |

## 4. 計算だけの処理（2e）

UE の型を使わないヘッダに出し、`tools/app_math_test.cpp` を CI の g++ で走らせる。期待値は、切り出す前のコードをそのまま動かして出した値。わざと間違えた 10 種類を、試験は全部見つけた。

| ヘッダ | 計算 |
|---|---|
| `RaceSectors.h` | 区間の境目をまたいだ時刻と、区間の時間 |
| `RaceOrder.h` | ゴール順と、周回の差 |
| `RaceIncidentRules.h` | コース外・停止・黄旗の判定 |
| `RaceGridShots.h` | スタート前の場面のカットの割り付け |

出さなかった計算:
- **カットの選び方**（`RaceDirectorV1`）: `FVector`・`TArray` を全体で使い、記録の型も読む。出すには型を全部置き換えることになり、浮動小数点の計算の順番が変わる危険がある。今は `-SimAppDirectorTest` と、カットの列の完全一致の比べで守っている。
- **カメラの構図と見通し**（`RaceCameraRig`）: `FVector`・`FRotator` の計算と、会場の形への問い合わせが混ざっている。
- **実況の文の選び方**（`RaceAudio`）: 音の作業中のファイル。

## 5. Shipping から外したもの

`-SimAppDebugVenue` と `-SimAppRoadBounds` の 2 つ。どの手順も Shipping で使っていないことを確かめた（[options.md](options.md)）。渡すと `Saved/IgnoredOptions.txt` に名前が出る。ほかの検証用オプションは、計測と撮影の手順が Shipping で使うので残した。

## 6. 分けずに残したもの

目安（1,200 行・150 行）を超えて残るもの。どれも「今より大きくなったら CI が落とす」対象にした。

| もの | 行数 | 理由と、分けるときの案 |
|---|---|---|
| `RaceAudio.cpp` | 5,660 → 分けた（2026-12-27） | 音の作業が入ったあとに 10 ファイルと 2 つのヘッダへ。いちばん大きいもので 932 行。中の長い関数（`DispatchSpeech` 610、`DispatchScored` 532、`Generate` 508、`Update` 371、`PlaySpeech` 340、`LoadExtraSpeech` 156）は残した |
| `FPitCrewPlayback::Apply` | 928 | 12 人の動きが、前の人の計算の途中の値を次々に使う。切ると受け渡しが 30 個ほどの束になる。人ごとの「姿勢を返す関数」へ書き直すのが正しく、移すだけでは済まない |
| `FGT3Cockpit::Bind` | 773（前 1,374） | 切り出せる形（スイッチ盤、胴、ヘルメット、ハンドル）は出した。残りは 1 つの網に頂点を足していく順番に意味がある |
| `FVenueFacilities::Build`、`SpawnTrackMesh`、`SpawnVenueRoadDetail`、`FVenueScene::Build` | 711、611、299、219 | 起動時に 1 回だけ形を作る処理。頂点を足す順番が見た目（重なりの前後）を決める。第5段で「形を前もって作る」案を試すなら、そのとき施設ごとに分ける |
| `FPitCrewPlayback::FormulaService` | 630 | `Apply` と同じ |
| 車体の形（`FCoach::Face`、`Cut`、`Shell`、`Cabin`、`RearFascia`、`Surface` など 10 個） | 155〜486 | 1 台ごとの寸法が並ぶ表に近い。短くするなら、寸法をデータのファイルへ出す |
| `FRoadCarGrid::Bind` | 400 | 車種ごとの組み立てが続く。車種を足すときに、車種ごとの関数へ |
| `FRaceDirectorV1::BuildCandidates`、`UpdateWith` | 302、209 | カットの種類が並ぶ。順番が結果を決める |
| `RunDirectorSelfTest` | 379 | 試験そのもの |
| `SRaceHud::Construct`、`MakeTower`、`FTrackGeometry::Load`、`FRaceWetVisuals::Draw`、`AddRunoff`、`DressBarrier`、`RoadEmblems::Add`、`CoreShape` | 151〜204 | 目安を少し超えるだけ |

## 7. 確認

s01〜s10 は 1 件ずつ、残りはまとめて 1 回で確かめた（1 件 13 分かかり、全部を 1 件ずつにすると約 10 時間かかるため。KJ の指示）。
そのあと第5段の 4 件を足した版で、全部をもう 1 回だけ確かめた。

| 確かめたこと | 結果 |
|---|---|
| レースの結果 S1〜S4、全区間 | 値・コマ数・ゴールのコマが、基準と全部同じ |
| 製品プリセット 7 種 | `sim_ffi.dll` が基準とバイト単位で同じなので、基準の値のまま（走らせ直していない） |
| カットの列とカメラの位置 | 基準と 1 文字も違わない |
| 自己テスト（Shipping と Development） | 終了コードと書き出しが基準と同じ |
| 設定・キー操作・保存の書き出し | 基準と同じ |
| 音 S1・S4 の 60 秒 | サンプルも言葉も基準と同じ |
| 画像 261 枚 | 259 枚が基準の揺れの中。外れた 2 枚は [REPORT.md](REPORT.md) の「見た目」 |
| 構造の検査、起動オプションの表 | 間違い 0。オプション 216 個 |

途中のコミットには、単独ではビルドできないものがあるかもしれない（まとめて積んだ分）。戻すときは、この段をまとめて戻す。
