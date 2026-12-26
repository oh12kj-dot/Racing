# Honda Civic Type R（FL5） 外装再構築（写真校正）

写真の出典・作者・ライセンス・ハッシュは [sources.csv](sources.csv)（すべて Wikimedia Commons。写真本体は `target/references2/`、Git 管理外）。複数の同型車の写真を組み合わせた。

## 作り方

1. `tools/road_sculpt/picks_civic.py` に写真上の目印を記録し、`py tools/road_sculpt/run_calib.py civic` で各写真のカメラと目印の3次元位置を求める。
2. `tools/road_sculpt/civic.py` で車体を1枚の連続した面として作り、灯火・開口・窓・見切り線を同じ面から切り出す。開口にはすべて縁の丸みと奥行きがある。
3. `py tools/road_sculpt/export.py civic` で `ue/Source/RaceSpectator/RoadSculptCivic.inl` を書き出す（生成物なので手で直さない）。

重ね合わせの確認は `py tools/road_sculpt/try_car.py civic`（`target/o_civic.jpg`）。

## 寸法

書き出し後の外形は x −228.7〜230.9 cm（全長 459.6 cm、諸元 459.5 cm）、半幅 93.7 cm（諸元 94.5 cm）、高さ 139.7 cm（諸元 140.5 cm）。前後端は書き出し時に前 5 cm・後 6.5 cm 伸ばした。全長の一致はこの補正の結果で、独立した確認ではない。

## 残る差・未確認

- 真横の写真がないため、側面の形は斜めの写真から求めた。
- ドアの分割線は写真から読んだ点が 2〜4 cm ばらついたため、滑らかな線にならした（`civic.py` に座標を直接記載）。
- タイヤの外側が車体からわずかに出て見える（正面・真後ろ）。実車では出ていない。
- [設計契約](../DESIGN-CONTRACT.md) の正式な採点（外形の誤差、IoU、留保写真）は行っていない。合格とは扱わない。
