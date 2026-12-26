# Nissan GT-R NISMO Special edition（R35、2024 年モデル） 外装再構築（写真校正）

写真の出典とハッシュは [sources.csv](sources.csv)（写真本体は `target/references2/`、Git 管理外）。同じ仕様の複数の車両の写真を使った（正面・斜め前・後ろはメーカー写真、側面は展示車）。

## 作り方

1. `tools/road_sculpt/picks_gtr.py` に写真上の目印を記録し、`py tools/road_sculpt/run_calib.py gtr` で各写真のカメラと目印の3次元位置を求める。`fit_gtr.py` で断面を目印に合わせる。
2. `tools/road_sculpt/gtr.py` で車体を1枚の連続した面として作り、灯火・開口・窓・見切り線を同じ面から切り出す。フェンダーは `sculpt.py` の `flared()` でタイヤを覆う幅まで張り出す。側窓の黒枠と前柱の幅は `kit.py` の `glassframe()` で付ける。
3. `py tools/road_sculpt/export.py gtr` で `ue/Source/RaceSpectator/RoadSculptGtr.inl` を書き出す。アプリは `RoadSculpt.h` で展開し、左右反転と着色だけを行う。検査は `py tools/check_road_sculpt.py`。

重ね合わせの確認は `py tools/road_sculpt/try_car.py gtr`（`target/o_gtr.jpg`）。

## 寸法

書き出し後の外形は x -233.2〜226.1 cm（長さ 459.3 cm）、ドアミラー込みの半幅 96.0 cm、最高点 136.5 cm（ウイング・アンテナを含む）。諸元は全長 471.0 cm、全幅 189.5 cm（ミラーなし）、全高 137.0 cm。

## 残る差・未確認

- 大きいテールランプは、斜めから見ると少し楕円に見える。
- キャリパーは橙色で、実車（黄色）と違う。
- 前フェンダーのルーバーは羽根4枚に簡略化した。
- [設計契約](../DESIGN-CONTRACT.md) の正式な採点（外形の誤差、IoU、留保写真）は行っていない。合格とは扱わない。
- `scales.csv` は以前の版の予備確認で、今の外板には使っていない。
