# Ferrari 296 GTB 外装（写真校正）

写真の出典とハッシュは [sources.csv](sources.csv)（すべて Autocar India の同じ1台。写真本体は `target/car-references/`、Git 管理外）。

## 作り方

1. `tools/road_sculpt/picks_f296.py` に写真上の目印を記録し、`py tools/road_sculpt/run_calib.py f296` でカメラと目印の3次元位置を求める。
2. `py tools/road_sculpt/fit_f296.py` で、写真からなぞった輪郭に断面を合わせる（`fit_f296.json`）。
3. `tools/road_sculpt/f296.py` で車体を作り、`py tools/road_sculpt/export.py f296` で `RoadSculptF296.inl` を書き出す（生成物なので手で直さない）。
4. エンブレムは `py tools/gen_add4_emblems.py`、内装・ホイール・メーターは `RoadAdd4.h`。

## 寸法

外形は x −210.0〜249.3 cm（スプリッター込み。諸元の全長 456.5 cm より約 2.8 cm 長い）、高さ 118.3 cm（諸元 118.7 cm）、半幅はミラー込みで 114.9 cm。

## 残る差・未確認

- 灯火の中の構造は簡略。リヤの凹みの端がわずかに荒い。
- 内装は公表されている配置をもとにした推定で、写真からは測っていない。エンジンの窓の中は作っていない（ふさいだ面）。
- 正式な採点（輪郭の誤差、IoU、留保写真）は、ユーザーとの合意で行っていない。
