# 足す4台の参照写真の一覧（README）

2026-12-24 作成。機械可読版は [references-add4.json](references-add4.json)。形式は市販車13台の一覧（ブランチ car-references-2026-12-20 の references-road.json）と同じ `car-references/v2`。違うのは、輪郭の基準の写真がすべて **候補（outline_candidate）** になっていること。

この一覧は、ページの文字（写真の説明とファイル名）だけを読んで作った。作った環境から写真そのものも Wikimedia Commons も開けなかったので、写真を目で見た人はまだいない。KJPC の AI は、使う前に1枚ずつ開いて確かめる（正対しているか、ゆがみ、車の端が切れていないか、年式とグレード、CG でないか）。外れた候補は alternates から選び、それでも足りなければ web で探して足す（[ADD4-PROMPT-ROAD.md](ADD4-PROMPT-ROAD.md) の「外装」）。

| 車 | 正面・真横・真後ろの候補 | 予備（alternates） | 斜め・細部（extra_views） | 足りないもの |
|---|---:|---:|---:|---|
| Ferrari 296 GTB | 3 | 16 | 28 | 真上の写真。高い位置からの斜めは報道写真1枚だけ |
| McLaren 765LT Coupé | 3 | 5 | 17 | 報道写真以外の正面・真横・真後ろ。細部は出所未記載か走行中 |
| Lamborghini Revuelto | 3 | 3 | 14 | 真上・高い位置からの写真。斜め後ろは1枚 |
| 1970 Charger R/T | 0（未特定） | 0 | 9（販売ページ5、映画の車の記事4） | 正面・真横・真後ろが1枚も特定できていない。2001年の映画の車の三方向の写真とホイールの大きさ |

## 主な出どころ
- 296 GTB: [Autocar India の写真ページ](https://www.autocarindia.com/cars/ferrari/296-gtb/images/rear-view)（編集部が屋外で撮った試乗車。Front View・Left Side View・Rear View などの説明つき）、[evo の発表時ギャラリー](https://www.evo.co.uk/ferrari/203961/2022-ferrari-296-gtb-unveiled-pictures)（フェラーリの報道写真。Assetto Fiorano の写真は使わない）、[vehiclesizes.com](https://www.vehiclesizes.com/cars/ferrari/296/296-gtb-coupe-2021/images/)（展示車の写真）。
- 765LT: [NetCarShow](https://www.netcarshow.com/mclaren/2021-765lt)（マクラーレンの報道写真。Front・Side Profile・Rear）、[OTO.com](https://oto.com/en/mobil-baru/mclaren/765lt/gambar)（出所未記載。真上が1枚ある）、[evo の試乗ギャラリー](https://www.evo.co.uk/mclaren/203131/mclaren-765lt-2020-review-pictures)。
- Revuelto: [CarDekho](https://www.cardekho.com/lamborghini/revuelto/pictures)（Front View・Side View (Left)）、[vehiclesizes.com](https://www.vehiclesizes.com/cars/lamborghini/revuelto/revuelto-lb744-coupe-2024/images/)（展示車の写真23枚）、[evo の試乗ギャラリー](https://www.evo.co.uk/lamborghini/revuelto/206185/lamborghini-revuelto-2023-review-pictures)（説明なし）。
- Charger: 販売中の 1970 R/T のページ（RK Motors、Vanguard、Streetside Classics、ClassicCars.com）と Wikimedia Commons。映画の部品は [Hagerty](https://www.hagerty.com/media/?p=154544)・[Motor1](https://www.motor1.com/news/713352/dom-charger-fast-furious-fake-supercharger/)・[Motor Authority](https://www.motorauthority.com/news/1128915_deep-dive-dominic-toretto-s-dodge-charger-from-the-fast-and-the-furious)（2001年の映画）と [Edmunds](https://edmunds.com/car-reviews/features/fast-and-furious-cars-1970-dodge-charger.html)（2009年の映画。ホイールと過給機の大きさが 2001年と違う）。

## 使わないと決めたもの
各車の `not_used` に書いた。296 GTB の Assetto Fiorano と GTS の写真、765LT の Spider と説明が convertible の写真、Revuelto SV、別の映画の Charger（Furious 7 の LS3 の車など）。

## 写真の扱い
写真は著作権があるのでリポジトリに入れない。local_file（target/ 以下、git 管理外）に保存し、出典・作者・ライセンス（または利用条件）・SHA-256・幅と高さを docs/car-references/measurements/<id>/sources.csv に書く。
