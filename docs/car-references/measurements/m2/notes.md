# BMW M2（G87、2025） 外装再構築（写真校正）

写真の出典とハッシュは [sources.csv](sources.csv)（写真本体は `target/references2/`、Git 管理外）。校正にはメーカー写真と Car and Driver の写真を使った。別の車両が混ざっている。以前の版で集めた出品写真の行は、出典の記録として残した。

## 作り方

1. `tools/road_sculpt/picks_m2.py` に写真上の目印を記録し、`py tools/road_sculpt/run_calib.py m2` で各写真のカメラと目印の3次元位置を求める。`fit_m2.py` で断面を目印に合わせる。
2. `tools/road_sculpt/m2.py` で車体を1枚の連続した面として作り、灯火・開口・窓・見切り線を同じ面から切り出す。フェンダーは `sculpt.py` の `flared()` でタイヤを覆う幅まで張り出す。側窓の黒枠と前柱の幅は `kit.py` の `glassframe()` で付ける。
3. `py tools/road_sculpt/export.py m2` で `ue/Source/RaceSpectator/RoadSculptM2.inl` を書き出す。アプリは `RoadSculpt.h` で展開し、左右反転と着色だけを行う。検査は `py tools/check_road_sculpt.py`。

重ね合わせの確認は `py tools/road_sculpt/try_car.py m2`（`target/o_m2.jpg`）。

## 寸法

書き出し後の外形は x -238.6〜220.7 cm（長さ 459.3 cm）、ドアミラー込みの半幅 100.5 cm、最高点 143.3 cm（ウイング・アンテナを含む）。諸元は全長 458.0 cm、全幅 188.7 cm（ミラーなし）、全高 140.3 cm。

## 残る差・未確認

- 全幅は諸元より約 3 cm 広い（タイヤを覆うため、フェンダーを張り出した）。
- [設計契約](../DESIGN-CONTRACT.md) の正式な採点（外形の誤差、IoU、留保写真）は行っていない。合格とは扱わない。
- `scales.csv` は以前の版の予備確認で、今の外板には使っていない。
