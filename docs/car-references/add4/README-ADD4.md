# 足す4台の参照写真の一覧（README）

2026-12-24 作成、同じ日にクラウドのブラウザで写真を1枚ずつ開いて選び直した。機械可読版は [references-add4.json](references-add4.json)。形式は市販車13台の一覧（ブランチ car-references-2026-12-20 の references-road.json）と同じ `car-references/v2`。

正面・真横・真後ろの写真（views）は、写真そのものを開いて、正対しているか、年式とグレード、手が入っていないか、CG でないかを目で確かめたものだけを `outline` にした。斜めと細部（extra_views）も、写真を開いて見たか、サムネイルで見たかを `checked` に書いてある。

| 車 | 正面・真横・真後ろ | 斜め・細部 | 足りないもの |
|---|---:|---:|---|
| Ferrari 296 GTB | 3（Autocar India の屋外の試乗車、同じ1台） | 3 | 真上の写真 |
| McLaren 765LT Coupé | 3（マクラーレンのスタジオ写真、右ハンドル） | 2 | 真上の写真、左ハンドルの車 |
| Lamborghini Revuelto | 3（ランボルギーニのスタジオ写真） | 3 | 屋外の駐車写真、真上の写真 |
| 1970 Charger R/T | 3（Hagerty のオークションの R/T 440、同じ1台） | 5 | 2001年の映画の車そのものの写真、映画の車のホイールの大きさ、真上の写真 |

## 出どころ
- 296 GTB: [Autocar India の写真ページ](https://www.autocarindia.com/cars/ferrari/296-gtb/images/rear-view)。濃い青の標準車（Assetto Fiorano の部品なし）、6720×4480。
- 765LT: [Auto Express の発表記事](https://www.autoexpress.co.uk/mclaren/351782/new-2020-mclaren-765lt-revealed-latest-longtail-model-pictures) にあるマクラーレンの報道写真。オレンジ、2400×1350。
- Revuelto: [Auto Express の発表記事](https://www.autoexpress.co.uk/lamborghini/revuelto/359895/new-lamborghini-revuelto-plug-hybrid-v12-supercar-revealed-pictures) にあるランボルギーニの報道写真。オレンジ、3200×1800。照明が強く、背景は加工されているかもしれない。
- Charger: [Hagerty Marketplace の 1970 Charger R/T 440](https://www.hagerty.com/marketplace/auction/1970-dodge-charger/d96937c0-6c91-4f07-83c4-730db18c99af)。194枚の写真のうち11枚目（正面）、12枚目（真横）、8枚目（真後ろ）。Hemi オレンジに黒いビニールの屋根なので、車体の形だけを取る。映画の部品（ボンネットの上の過給機、黒い塗装、ホイール）は文章の資料だけで、[Edmunds](https://edmunds.com/car-reviews/features/fast-and-furious-cars-1970-dodge-charger.html) の記事は 2009年の4作目の車（過給機がボンネットの穴から出る、18インチ）なので 2001年とは違う。

## 使わないと決めたもの
- 296 GTB: Autocar India の GT_05197（説明は Front View だが、遠くからの走行中の写真）。evo にあるフェラーリの 2021年6月の報道写真の組（CG に見えた）。
- 765LT: Classics on Autotrader の2台（屋根の吸気口とチューニングのある車）。
- Revuelto: vehiclesizes の展示会の写真（近すぎる。細部だけなら使える）。
- Charger: Hellcat を載せた作り直しの車、2009年の映画で使った車、映画の場面写真、出品車の Magnum 500 型ホイール。

## 写真の扱い
写真は著作権があるのでリポジトリに入れない。local_file（target/ 以下、git 管理外）に保存し、出典・作者・ライセンス（または利用条件）・SHA-256・幅と高さを docs/car-references/measurements/<id>/sources.csv に書く。Charger の写真はページの写真一覧の何枚目かで書いてあるので、ページを開いて同じ写真を選ぶ。
