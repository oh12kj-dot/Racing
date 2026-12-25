# Toyota GR Supra 3.0（A90/DB42） 外装再構築（写真校正）

写真の出典とハッシュは [sources.csv](sources.csv)（写真本体は `target/references2/`、Git 管理外）。Wikimedia Commons の写真を使った。年式と車両が混ざっている。

## 作り方

1. `tools/road_sculpt/picks_supra.py` に写真上の目印を記録し、`py tools/road_sculpt/run_calib.py supra` で各写真のカメラと目印の3次元位置を求める。`fit_supra.py` で断面を目印に合わせる。
2. `tools/road_sculpt/supra.py` で車体を1枚の連続した面として作り、灯火・開口・窓・見切り線を同じ面から切り出す。フェンダーは `sculpt.py` の `flared()` でタイヤを覆う幅まで張り出す。側窓の黒枠と前柱の幅は `kit.py` の `glassframe()` で付ける。
3. `py tools/road_sculpt/export.py supra` で `ue/Source/RaceSpectator/RoadSculptSupra.inl` を書き出す。アプリは `RoadSculpt.h` で展開し、左右反転と着色だけを行う。検査は `py tools/check_road_sculpt.py`。

重ね合わせの確認は `py tools/road_sculpt/try_car.py supra`（`target/o_supra.jpg`）。

## 寸法

書き出し後の外形は x -212.3〜218.4 cm（長さ 430.7 cm）、ドアミラー込みの半幅 94.3 cm、最高点 127.5 cm（ウイング・アンテナを含む）。諸元は全長 438.1 cm、全幅 185.4 cm（ミラーなし）、全高 129.3 cm。

## 残る差・未確認

- 後端は諸元の比率より 5〜7 cm 短い。
- トランクの角、後輪の上、黒い下部の縁に小さい面の折れが残る。
- 以前の作業メモは [REBUILD-NOTES.md](REBUILD-NOTES.md)（古い外板の記録）。
- [設計契約](../DESIGN-CONTRACT.md) の正式な採点（外形の誤差、IoU、留保写真）は行っていない。合格とは扱わない。
