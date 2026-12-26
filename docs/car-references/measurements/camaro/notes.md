# Chevrolet Camaro ZL1 1LE（2023） 外装再構築（写真校正）

写真の出典とハッシュは [sources.csv](sources.csv)（写真本体は `target/references2/`、Git 管理外）。同一車両の写真を使った。

## 作り方

1. `tools/road_sculpt/picks_camaro.py` に写真上の目印を記録し、`py tools/road_sculpt/run_calib.py camaro` で各写真のカメラと目印の3次元位置を求める。
2. `tools/road_sculpt/camaro.py` で車体を1枚の連続した面として作り、灯火・開口・窓・見切り線を同じ面から切り出す。隣り合うパネルは縁と陰影を共有する。開口にはすべて縁の丸みと奥行きがある。
3. `py tools/road_sculpt/export.py camaro` で `ue/Source/RaceSpectator/RoadSculptCamaro.inl` を書き出す。アプリは `RoadSculpt.h` で展開し、左右反転と着色だけを行う。

重ね合わせの確認は `py tools/road_sculpt/try_car.py camaro`（`target/o_camaro.jpg`）。

## 寸法

書き出し後の外形は x −242.5〜240.6 cm（全長 483.1 cm、諸元 483.1 cm）、半幅 95.7 cm（ダイブプレーン込み、諸元 95.25 cm）。写真から求めた前後端は諸元より短かったため、書き出し時に車軸より外側だけを前 9.6 cm・後 5.4 cm 伸ばした。全長の一致はこの補正の結果で、独立した確認ではない。

## 残る差・未確認

- 側面写真は後輪ハブの再投影誤差が約 8 px 残る。
- 旧版の灯火部品（`RoadCamaroLampPress.inl`）と確認用スクリプトは置き換えに伴い削除した。
- [設計契約](../DESIGN-CONTRACT.md) の正式な採点（外形の誤差、IoU、留保写真）は行っていない。合格とは扱わない。
