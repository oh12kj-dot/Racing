# Nissan Z Proto Spec（2023） 外装再構築（写真校正）

写真の出典とハッシュは [sources.csv](sources.csv)（写真本体は `target/references2/`、Git 管理外）。Hagerty に出品された同一車両の写真を使った。

## 作り方

1. `tools/road_sculpt/picks_z.py` に写真上の目印を記録し、`py tools/road_sculpt/run_calib.py z` で各写真のカメラと目印の3次元位置を求める。`fit_z.py` で断面を目印に合わせる。
2. `tools/road_sculpt/z.py` で車体を1枚の連続した面として作り、灯火・開口・窓・見切り線を同じ面から切り出す。フェンダーは `sculpt.py` の `flared()` でタイヤを覆う幅まで張り出す。側窓の黒枠と前柱の幅は `kit.py` の `glassframe()` で付ける。
3. `py tools/road_sculpt/export.py z` で `ue/Source/RaceSpectator/RoadSculptZ.inl` を書き出す。アプリは `RoadSculpt.h` で展開し、左右反転と着色だけを行う。検査は `py tools/check_road_sculpt.py`。

重ね合わせの確認は `py tools/road_sculpt/try_car.py z`（`target/o_z.jpg`）。

## 寸法

書き出し後の外形は x -219.7〜219.6 cm（長さ 439.3 cm）、ドアミラー込みの半幅 92.9 cm、最高点 130.5 cm（ウイング・アンテナを含む）。諸元は全長 438.0 cm、全幅 184.5 cm（ミラーなし）、全高 131.6 cm。

## 残る差・未確認

- 柱と屋根の黒は、実車の黒塗装に合わせた。
- [設計契約](../DESIGN-CONTRACT.md) の正式な採点（外形の誤差、IoU、留保写真）は行っていない。合格とは扱わない。
- `scales.csv` は以前の版の予備確認で、今の外板には使っていない。
