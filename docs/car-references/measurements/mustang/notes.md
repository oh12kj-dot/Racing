# Ford Mustang GT（2024、S650） 外装再構築（写真校正）

写真の出典とハッシュは [sources.csv](sources.csv)（写真本体は `target/references2/`、Git 管理外）。cars.com の記事の同一車両の写真（幅 1200 px）を使った。解像度が低いため、細部の位置の精度は他の車より劣る。

## 作り方

1. `tools/road_sculpt/picks_mustang.py` に写真上の目印を記録し、`py tools/road_sculpt/run_calib.py mustang` で各写真のカメラと目印の3次元位置を求める。`fit_mustang.py` で断面を目印に合わせる。
2. `tools/road_sculpt/mustang.py` で車体を1枚の連続した面として作り、灯火・開口・窓・見切り線を同じ面から切り出す。フェンダーは `sculpt.py` の `flared()` でタイヤを覆う幅まで張り出す。側窓の黒枠と前柱の幅は `kit.py` の `glassframe()` で付ける。
3. `py tools/road_sculpt/export.py mustang` で `ue/Source/RaceSpectator/RoadSculptMustang.inl` を書き出す。アプリは `RoadSculpt.h` で展開し、左右反転と着色だけを行う。検査は `py tools/check_road_sculpt.py`。

重ね合わせの確認は `py tools/road_sculpt/try_car.py mustang`（`target/o_mustang.jpg`）。

## 寸法

書き出し後の外形は x -244.1〜238.6 cm（長さ 482.7 cm）、ドアミラー込みの半幅 99.7 cm、最高点 138.9 cm（ウイング・アンテナを含む）。諸元は全長 481.1 cm、全幅 191.5 cm（ミラーなし）、全高 139.7 cm。

## 残る差・未確認

- 屋根は写真では黒、モデルは車体色。
- [設計契約](../DESIGN-CONTRACT.md) の正式な採点（外形の誤差、IoU、留保写真）は行っていない。合格とは扱わない。
- `scales.csv` は以前の版の予備確認で、今の外板には使っていない。
