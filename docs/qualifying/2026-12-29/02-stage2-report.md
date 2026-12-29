# 予選 第2段の報告（アプリ、2026-12-29）

結論: 構成の画面の「Qualifying」を On にすると、裏で予選を計算し、結果の表を出して、その順のグリッドでレースが始まる。Enter で飛ばせる。既定は off。

## できたもの

- 構成の画面: CARS に「Mixed grid」（Mixed かつ予選 on のときだけ選べる。ほかは暗くして「Mixed races only」「Needs qualifying」）、RACE に「Qualifying」。
- 保存: `RaceSetup.json` の `qualifying`、`mixed_grid`。古いファイルは off。
- 起動: `-SimAppQualifying=on|off`、`-SimAppQualifyingBoard=0..60`、`-SimAppMixedGrid=qualifying|slow_first`。
- 部品: `RaceQualifying.*`（進行と計算）、`RaceQualifyingBoard.*`（表）。紹介の表に「GRID SET BY QUALIFYING / POLE #n」。

画像: `result-gt3.png`、`result-mixed-qualifying-order.png`、`result-mixed-slow-first.png`、`setup-mixed-grid-row.png`。

## 数字

| 項目 | 値 |
|---|---|
| Q6 Enter で飛ばしてもグリッドが同じ | 3 通り（飛ばさない、計算中、表）で 24 台のタイムと順が一致 |
| 計算の時間（開発版のエディター、ほかのビルドと同時） | 6〜22 秒。単体の測定（第1段）は 4.6〜7.0 秒 |
| Q7 Start からグリッドの場面まで | 予選 off より「計算の時間 + 表の 10 秒」長い。製品の版では測っていない |

## 確認

| 確認 | 結果 |
|---|---|
| エディターのビルド | 合格 |
| 構成の画面の自動確認（`-SimAppRaceSetupTest`、予選の on/off の往復を含む） | pass（88 秒） |
| `check_ue_structure.py`、`list_simapp_options.py` | 合格 |

## 予定との違い・未確認

- コマンドラインだけの直接の起動（`FRaceSetup` を使わない道）で on を渡した場合は、ログに書いて予選をしない。
- 紹介の表の 1 行と、実際のキー操作の Enter は画面で確かめていない（Enter は起動オプションで押したことにして確かめた）。メニューの Start から通した操作も未確認。
- エディターでは、表の 5 秒が最長 47 秒かかった起動がある（初回のシェーダーの準備で画面が止まるためと見ている。未確認）。
- `-SimAppVenueWalls` を付けて L_Spike を指定した手動の起動では、混走の車が並ばない（L_Spike は GT3 が 3 車種だけ。製品のマップ L_Expanded では正常）。
