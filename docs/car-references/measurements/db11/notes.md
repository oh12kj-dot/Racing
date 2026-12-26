# Aston Martin DB11 AMR 外装再構築（写真校正）

写真の出典・作者・ライセンス・ハッシュは [sources.csv](sources.csv)（すべて Wikimedia Commons。写真本体は `target/references2/`、Git 管理外）。AMR と標準の DB11 の写真を組み合わせた。AMR 専用の部品（黄緑の縁取り、黒い屋根、黒いグリル）は AMR の写真から取った。

## 作り方

1. `tools/road_sculpt/picks_db11.py` に写真上の目印を記録し、`py tools/road_sculpt/run_calib.py db11` で各写真のカメラと目印の3次元位置を求める。
2. `tools/road_sculpt/db11.py` で車体を1枚の連続した面として作り、灯火・開口・窓・見切り線を同じ面から切り出す。開口にはすべて縁の丸みと奥行きがある。
3. `py tools/road_sculpt/export.py db11` で `ue/Source/RaceSpectator/RoadSculptDb11.inl` を書き出す（生成物なので手で直さない）。

重ね合わせの確認は `py tools/road_sculpt/try_car.py db11`（`target/o_db11.jpg`）。

## 寸法

書き出し後の外形は x −233.1〜242.3 cm（全長 475.4 cm、諸元 475 cm）、半幅 96.2 cm（諸元 97.5 cm）、高さ 128.4 cm（諸元 約129 cm）。長さの補正はしていない。写真からは横幅の縮尺が決まらなかったため、全幅は諸元の値を使って校正した。

## 残る差・未確認

- 後ろの輪郭は、真横の写真が他の4枚より約 3〜8 cm 短く見える。4枚の側に合わせた。原因は未特定。
- ボンネット中央の黄緑の帯は付けていない（装着していない AMR の写真もあるため）。
- [設計契約](../DESIGN-CONTRACT.md) の正式な採点（外形の誤差、IoU、留保写真）は行っていない。合格とは扱わない。
