# Audi R8 V10 performance quattro（2020 年以降の後期型） 外装再構築（写真校正）

写真の出典とハッシュは [sources.csv](sources.csv)（写真本体は `target/references2/`、Git 管理外）。校正には PistonHeads に出品された同一車両の写真を使った。細部の確認には Wikimedia Commons の別車両（Spyder を含む）も使った。

## 作り方

1. `tools/road_sculpt/picks_r8.py` に写真上の目印を記録し、`py tools/road_sculpt/run_calib.py r8` で各写真のカメラと目印の3次元位置を求める。`fit_r8.py` で断面を目印に合わせる。
2. `tools/road_sculpt/r8.py` で車体を1枚の連続した面として作り、灯火・開口・窓・見切り線を同じ面から切り出す。フェンダーは `sculpt.py` の `flared()` でタイヤを覆う幅まで張り出す。側窓の黒枠と前柱の幅は `kit.py` の `glassframe()` で付ける。
3. `py tools/road_sculpt/export.py r8` で `ue/Source/RaceSpectator/RoadSculptR8.inl` を書き出す。アプリは `RoadSculpt.h` で展開し、左右反転と着色だけを行う。検査は `py tools/check_road_sculpt.py`。

重ね合わせの確認は `py tools/road_sculpt/try_car.py r8`（`target/o_r8.jpg`）。

## 寸法

書き出し後の外形は x -207.2〜230.7 cm（長さ 437.9 cm）、ドアミラー込みの半幅 100.2 cm、最高点 124.1 cm（ウイング・アンテナを含む）。諸元は全長 443.0 cm、全幅 194.0 cm（ミラーなし）、全高 124.0 cm。

## 残る差・未確認

- フロントガラスの下端は、写真に合わせてボンネット後端まで下げた。
- 格子の目は実車より少し大きい（遠景での見え方を優先）。
- [設計契約](../DESIGN-CONTRACT.md) の正式な採点（外形の誤差、IoU、留保写真）は行っていない。合格とは扱わない。
- `scales.csv` は以前の版の予備確認で、今の外板には使っていない。
