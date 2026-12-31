# 第3段: 画面への表示（2027-01-01）

能力の製品の初期値は off のまま。push、master への統合、配布はしていない。

## 変えたもの

- 開始画面の Rules に「Driver Abilities」の切り替え。個性が off のときは暗くし「Needs personality」と出す。
- 起動オプション `-SimAppAbilities=on|off`、`-SimAppNoAbilities`（表示だけ消す）。
- 紹介カードに短い形（英語 `Qualifying+ Starts-`、日本語 `予選◎ スタート△`）。
- 車両パネルに 1 行（`Strong: Qualifying · Weak: Starts` / `得意 予選 · 苦手 スタート`）。
- ログ `SIMAPP ability car=.. pool=.. strong=.. weak=..`。

## 確かめたこと（GT3、小雨、種 12345、エディターの `-game`）

- 画面の得意・苦手はログと一致した（紹介カードの 5 台、車両パネルの #1 と #13、英語と日本語）。
- 30 秒時点まで走らせ、ログに `SIMAPP error` は 0 件。
- 構成画面の自動確認 `-SimAppRaceSetupTest` は `race_setup=pass`（能力の保存の往復を含む）。
- 画像: [images/](images/)（`intro-en/ja`、`panel-en/ja`、`race-30s-en`、`setup-rules-en`）。

## 見つけて直した不具合

紹介カードの行が、能力の文字を足すと右端で切れた（英語）。元の縮小（`SScaleBox`）でも末尾が切れた。
縮小後の描画は測った幅より広くなるため。行の幅を測り、640 を超えるときは文字を小さくする形に置き換えた
（`RaceBroadcastIntro.cpp`）。直したあと、英語と日本語の全行が収まった。

## 確認の結果と時間

| 確認 | 結果 |
|---|---|
| UE のビルド（`build_app.ps1`） | 成功（初回 213 秒で失敗 2 件を修正、差分ビルド 75 秒） |
| `run_checks.py --level quick --changed` の options / structure / cpp-tests / python-tests | 合格 |
| 同 product-digests（能力 off） | 7 種すべて一致（399 秒） |
| 同 rust-changed | 合格（1096 秒。10 分を超えた。事前に聞かなかった） |
| 同 build | 不合格: 前回の完全パッケージより後に `ue/Content` が変わっている（このブランチは `ue/Content` を変えていない） |
| 同 digest-s1 / visual-quick | 走っていない（パッケージが必要） |
| `check_ue_structure.py`（紹介カードの修正後） | エラー 0、警告 1（`RunRaceSetupSelfTest` 170 行） |
| `race_penalty_timeline_test.cpp`（`cpp-tests` の対象外。手で実行） | 合格 |

## 撮影の方法と限界

- 紹介カードはメニュー開始でしか出ないため、撮影の間だけ、メニュー自動確認が保存済みの構成を読む一時変更と、
  数フレーム後に撮る一時変更を入れた。撮影後に戻して再ビルドした（コミットに含まない）。
  このためカードの画は 5 周・晴れ（自動確認の構成）で、他の画（3 周・小雨）と条件が違う。
- パッケージ版（Shipping）では確かめていない。
- 紹介カードの幅の修正は、他のクラス（Formula、一般車、混走）の画では見ていない。
