# 1970 Dodge Charger R/T 外装（写真校正）

写真の出典とハッシュは [sources.csv](sources.csv)。車体の形は Hagerty の競売に出た1970年型 R/T の同じ1台で校正した。色・グリル・ホイール・過給機は、ユーザーの指示で 2001年の映画の車の仕様（黒、ボンネットを突き抜けるスーパーチャージャーと3つ穴の吸気口）。写真本体は `target/car-references/`、Git 管理外。

## 作り方

1. `tools/road_sculpt/picks_charger70.py` に写真上の目印を記録し、`py tools/road_sculpt/run_calib.py charger70` でカメラと目印の3次元位置を求める。
2. `py tools/road_sculpt/fit_charger70.py` で、写真からなぞった輪郭に断面を合わせる（`fit_charger70.json`）。
3. `tools/road_sculpt/charger70.py` で車体を作り、`py tools/road_sculpt/export.py charger70` で `RoadSculptCharger70.inl` を書き出す（生成物なので手で直さない）。
4. エンブレムは `py tools/gen_add4_emblems.py`、内装・ホイール・メーターは `RoadAdd4.h`。
5. 過給機は `tools/road_sculpt/blower.py`（2ローブの筒、歯付きプーリーとベルト、キャブレター2基、燃料配管、リンク、3つのバタフライの吸気口）。同じ世代の Charger に付いた実物の写真（sources.csv の blower）を見て作った。大きさは写真の車体との比からの推定。
6. 吸気口のフラップ3枚・軸・リンク棒・キャブのレバーは `RoadBlowerFlaps.h` で作り、記録されたアクセル量に合わせて動かす（直前 0.13 秒の平均。少ない踏み込みでも大きく開く）。撮影は `-SimAppGaragePhotoThrottle=0〜1`。板の色はユーザーの指示で赤。後年の実車の写真（赤いアルマイト）に合わせた。2001年の映画の画面では黒っぽく見え、閉じた状態の色は確かめられていない。
7. めっきと機械加工の金属は、`RoadCarGrid.cpp` の `LiftMetal` で分け、`tools/ue_python/build_road_metal.py` の金属素材（`M_RoadBrightMetal`）で描く。この車だけ。

## 寸法

外形は x −273.0〜251.0 cm、屋根の高さ 137.6 cm（諸元 134.6 cm より 3 cm 高い。物理の車輪半径 33.8 cm に合わせて車体を持ち上げたため。過給機はそれより低い）、半幅はミラー込みで 101.1 cm。

## 残る差・未確認

- タイヤは映画の画面から読んだ幅（前 約23〜24 cm、後 約27〜31 cm）に近い 245/60R15 と 295/50R15。型番は推定。
- 車体全体が、実車の写真より車輪に対して 3 cm 高い。
- 過給機はボンネットの下のエンジン本体を作っていない（穴の中は暗い面）。ベルトとプーリーは回らない。
- 内装は公表写真と一般的な配置からの推定。
- 正式な採点（輪郭の誤差、IoU、留保写真）は、ユーザーとの合意で行っていない。
