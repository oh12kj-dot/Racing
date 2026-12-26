# Porsche 718 Cayman GTS 4.0（2025） 外装再構築（写真校正）

写真の出典とハッシュは [sources.csv](sources.csv)（写真本体は `target/references2/`、Git 管理外）。PCARMARKET に出品された同一車両の写真を使った。

## 作り方

1. `tools/road_sculpt/picks_cayman.py` に写真上の目印を記録し、`py tools/road_sculpt/run_calib.py cayman` で各写真のカメラと目印の3次元位置を求める。`fit_cayman.py` で断面を目印に合わせる。
2. `tools/road_sculpt/cayman.py` で車体を1枚の連続した面として作り、灯火・開口・窓・見切り線を同じ面から切り出す。フェンダーは `sculpt.py` の `flared()` でタイヤを覆う幅まで張り出す。側窓の黒枠と前柱の幅は `kit.py` の `glassframe()` で付ける。
3. `py tools/road_sculpt/export.py cayman` で `ue/Source/RaceSpectator/RoadSculptCayman.inl` を書き出す。アプリは `RoadSculpt.h` で展開し、左右反転と着色だけを行う。検査は `py tools/check_road_sculpt.py`。

重ね合わせの確認は `py tools/road_sculpt/try_car.py cayman`（`target/o_cayman.jpg`）。

## 寸法

書き出し後の外形は x -213.3〜222.8 cm（長さ 436.1 cm）、ドアミラー込みの半幅 94.6 cm、最高点 127.2 cm（ウイング・アンテナを含む）。諸元は全長 440.5 cm、全幅 180.1 cm（ミラーなし）、全高 127.6 cm。

## 残る差・未確認

- 窓の黒枠は幅 2.2 cm の一定幅にした。実車のゴムの段差は省いた。
- 後部側面の細いナンバー灯、床下の細部は写真で読めず、簡略にした。
- [設計契約](../DESIGN-CONTRACT.md) の正式な採点（外形の誤差、IoU、留保写真）は行っていない。合格とは扱わない。
- `scales.csv` は以前の版の予備確認で、今の外板には使っていない。
