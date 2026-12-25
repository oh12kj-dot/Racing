# Lamborghini Revuelto 外装（写真校正）

写真の出典とハッシュは [sources.csv](sources.csv)（Lamborghini の発表写真を Auto Express が掲載したもの。写真本体は `target/car-references/`、Git 管理外）。

## 作り方

1. `tools/road_sculpt/picks_revuelto.py` に写真上の目印を記録し、`py tools/road_sculpt/run_calib.py revuelto` でカメラと目印の3次元位置を求める。
2. `py tools/road_sculpt/fit_revuelto.py` で、写真からなぞった輪郭に断面を合わせる（`fit_revuelto.json`）。
3. `tools/road_sculpt/revuelto.py` で車体を作り、`py tools/road_sculpt/export.py revuelto` で `RoadSculptRevuelto.inl` を書き出す（生成物なので手で直さない）。
4. エンブレムは `py tools/gen_add4_emblems.py`、内装・ホイール・メーターは `RoadAdd4.h`。

フロントガラスは、断面の補間で波打つので、できた面に低い次数の1枚の面を当てはめて置き換えている（`revuelto.py` の `screen()`）。

## 寸法

外形は x −231.2〜262.7 cm、高さ 115.8 cm（諸元 116.0 cm）、半幅はミラー込みで 114.5 cm。

## 残る差・未確認

- 灯火の中の構造は簡略。リヤの羽根は固定。エンジンは上から見える部分だけの簡略形。
- 内装は発表写真を見て作った。寸法は測っていない。
- 正式な採点（輪郭の誤差、IoU、留保写真）は、ユーザーとの合意で行っていない。
