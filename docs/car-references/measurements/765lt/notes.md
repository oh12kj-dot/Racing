# McLaren 765LT 外装（写真校正）

写真の出典とハッシュは [sources.csv](sources.csv)（McLaren の発表写真を Auto Express が掲載したもの。同じ1台。写真本体は `target/car-references/`、Git 管理外）。

## 作り方

1. `tools/road_sculpt/picks_lt765.py` に写真上の目印を記録し、`py tools/road_sculpt/run_calib.py lt765` でカメラと目印の3次元位置を求める。
2. `py tools/road_sculpt/fit_lt765.py` で、写真からなぞった輪郭に断面を合わせる（`fit_lt765.json`）。
3. `tools/road_sculpt/lt765.py` で車体を作り、`py tools/road_sculpt/export.py lt765` で `RoadSculptLt765.inl` を書き出す（生成物なので手で直さない）。
4. エンブレムは `py tools/gen_add4_emblems.py`、内装・ホイール・メーターは `RoadAdd4.h`。

## 寸法

外形は x −214.6〜241.3 cm、高さ 118.7 cm（諸元 115.7 cm より 3 cm 高い。写真から解くと、真横でも真後ろでも屋根は 118.5〜119 cm になる）、半幅はミラー込みで 106.9 cm。物理の諸元は公表値の 115.7 cm のまま。

## 残る差・未確認

- 灯火の中の構造は簡略。リヤの羽根は固定（可動・エアブレーキの動きはない）。
- 内装は発表写真1枚を見て作った。寸法は測っていない。
- 正式な採点（輪郭の誤差、IoU、留保写真）は、ユーザーとの合意で行っていない。
