# Maserati MC20 外装再構築（写真校正）

写真の出典・作者・ライセンス・ハッシュは [sources.csv](sources.csv)（すべて Wikimedia Commons。写真本体は `target/references2/`、Git 管理外）。複数の同型車の写真を組み合わせた。

## 作り方

1. `tools/road_sculpt/picks_mc20.py` に写真上の目印を記録し、`py tools/road_sculpt/run_calib.py mc20` で各写真のカメラと目印の3次元位置を求める。
2. `tools/road_sculpt/mc20.py` で車体を1枚の連続した面として作り、灯火・開口・窓・見切り線を同じ面から切り出す。開口にはすべて縁の丸みと奥行きがある。
3. `py tools/road_sculpt/export.py mc20` で `ue/Source/RaceSpectator/RoadSculptMc20.inl` を書き出す（生成物なので手で直さない）。

重ね合わせの確認は `py tools/road_sculpt/try_car.py mc20`（`target/o_mc20.jpg`）。

## 寸法

書き出し後の外形は x −227.1〜243.3 cm（全長 470.4 cm、諸元 466.9 cm。スプリッター込みで約 3.5 cm 長い）、半幅 97.8 cm（諸元 98.25 cm）、高さ 122.3 cm（諸元 122.1 cm）。前後端は書き出し時に各 6 cm 伸ばした。全幅は諸元の値を使って校正した。

## 残る差・未確認

- エンジンフードのガラス越しに見えるエンジンは簡略な形のまま。
- [設計契約](../DESIGN-CONTRACT.md) の正式な採点（外形の誤差、IoU、留保写真）は行っていない。合格とは扱わない。
