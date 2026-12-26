# Chevrolet Corvette ZR1（2025） 外装再構築（写真校正）

写真の出典とハッシュは [sources.csv](sources.csv)（写真本体は `target/references2/`、Git 管理外）。同一車両の写真を使った。

## 作り方

1. `tools/road_sculpt/picks_zr1.py` に写真上の目印を記録し、`py tools/road_sculpt/run_calib.py zr1` で各写真のカメラと目印の3次元位置を求める。
2. `tools/road_sculpt/zr1.py` で車体を1枚の連続した面として作り、灯火・開口・窓・見切り線を同じ面から切り出す。隣り合うパネルは縁と陰影を共有する。開口にはすべて縁の丸みと奥行きがある。
3. `py tools/road_sculpt/export.py zr1` で `ue/Source/RaceSpectator/RoadSculptZr1.inl` を書き出す。アプリは `RoadSculpt.h` で展開し、左右反転と着色だけを行う。

重ね合わせの確認は `py tools/road_sculpt/try_car.py zr1`（`target/o_zr1.jpg`）。

## 寸法

書き出し後の外形は x −248.3〜236.1 cm（ウイング・スプリッター込み）、半幅 101.5 cm。諸元は全長 472.2 cm、全幅 202.5 cm。写真から求めた前後端は諸元より長かったため、書き出し時に車軸より外側だけを前 8 cm・後 5 cm 縮めた。それでも、ウイングとスプリッターを含めた長さは諸元より約 12 cm 長い。

## 残る差・未確認

- 写真の車は屋根が黒、カナード付き。その仕様に合わせた。
- [設計契約](../DESIGN-CONTRACT.md) の正式な採点（外形の誤差、IoU、留保写真）は行っていない。合格とは扱わない。
