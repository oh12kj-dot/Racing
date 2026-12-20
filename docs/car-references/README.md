# 実車の参照写真一覧（ロードカー13車種）

2026-12-20 作成。3Dモデルの外形を実車に合わせるときの参照写真と、その使い方の分類。機械可読版は [references.json](references.json)。

## 分類

- **輪郭の基準に使える**（outline）：正対・真横・真後ろでゆがみが少なく、車の端が切れておらず、望遠〜標準レンズ相当、年式とグレードが同じで無改造。形（シルエット）合わせに使ってよい。
- **細部確認だけ**（detail）：角度・レンズ・改造などで輪郭の基準にはならない。ライトやグリルの配置、部品の有無などの確認にだけ使う。形の合否判定には使わない。
- **使えない**（unusable）：ゆがみが強いなどで、形にも細部にも使わない。

集計：輪郭の基準 18／細部確認だけ 20／使えない 1（13車種×3視点＝39）。

## 写真の扱い

写真は著作権があるのでリポジトリに入れない。source_url のページから photo の番号の写真を手元に保存し、local_file（target/ 以下、git管理外）に置いて使う。

視点の定義：正面＝車の真正面、真横＝車の側面、真後ろ＝車の真後ろ。横の写真は元の写真が左右どちらの側面かを確かめ、必要なら左右反転して使う（外形は左右対称とみなす。ハンドル位置やマフラーなど左右で違う部品は反転しない）。

## 三面図

対象の年式・グレードに合う三面図は見つからなかった。getoutlines には GT-R の2016年改良型と NISMO の図面、FL5 は作成依頼の受付ページだけがあり、どれも使っていない。

## 一覧

| 車種 | 年式・グレード・市場 | 視点 | 分類 | 理由・注意 | 出典 | 写真 |
|---|---|---|---|---|---|---|
| Toyota GR Supra（A90） | 米国仕様 GR Supra 3.0／3.0 Premium、8速AT、2021〜2025年モデル | 正面 | **輪郭の基準に使える** | メーカー公式のスタジオ写真。正対・遠めから撮っていてゆがみが少なく、車全体が写っている。 | [トヨタ米国プレスルーム 2023 GR Supra アルバム](https://pressroom.toyota.com/album/2023-toyota-gr-supra/) | 画像001 |
| Toyota GR Supra（A90） | 米国仕様 GR Supra 3.0／3.0 Premium、8速AT、2021〜2025年モデル | 真横 | **輪郭の基準に使える** | メーカー公式のスタジオ写真。真横・車の中ほどの高さから撮っている。 | [トヨタ米国プレスルーム 2023 GR Supra アルバム](https://pressroom.toyota.com/album/2023-toyota-gr-supra/) | 画像004 |
| Toyota GR Supra（A90） | 米国仕様 GR Supra 3.0／3.0 Premium、8速AT、2021〜2025年モデル | 真後ろ | **輪郭の基準に使える** | メーカー公式のスタジオ写真。真後ろから撮っていてゆがみが少ない。 | [トヨタ米国プレスルーム 2023 GR Supra アルバム](https://pressroom.toyota.com/album/2023-toyota-gr-supra/) | 画像005 |
| Nissan Z（RZ34） | 米国仕様 Z Performance、6速MT、2023〜2024年モデル | 正面 | **細部確認だけ** | 販売店のスタジオ写真。近くから少し高い位置で撮っていて、ボンネットが短く、前端が大きく写る。 | [Classics on Autotrader 2023 Z Proto Spec（Duncan Imports）](https://classics.autotrader.com/classic-cars/2023/nissan/z/102781893) | 出品写真3 |
| Nissan Z（RZ34） | 米国仕様 Z Performance、6速MT、2023〜2024年モデル | 真横 | **輪郭の基準に使える** | 販売店のスタジオ写真。真横・中ほどの高さから撮っていて、車全体が写っている。Proto Specのため金色ホイールと黄色キャリパーは量産のPerformanceと違う（形は同じ）。 | [Classics on Autotrader 2023 Z Proto Spec（Duncan Imports）](https://classics.autotrader.com/classic-cars/2023/nissan/z/102781893) | 出品写真4 |
| Nissan Z（RZ34） | 米国仕様 Z Performance、6速MT、2023〜2024年モデル | 真後ろ | **細部確認だけ** | 近くから少し高い位置で撮っていて、屋根とトランクが大きく写る。 | [Classics on Autotrader 2023 Z Proto Spec（Duncan Imports）](https://classics.autotrader.com/classic-cars/2023/nissan/z/102781893) | 出品写真6 |
| Ford Mustang（S650） | 米国仕様 Mustang GT ファストバック、6速MT、GTパフォーマンスパッケージ＋アクティブバルブ排気付き、2024年モデル以降 | 正面 | **細部確認だけ** | スマホの広角で近くから撮っていて、前端が大きく写る。 | [Classics on Autotrader 2024 Mustang GT Premium（Hoppermotorplex）](https://classics.autotrader.com/classic-cars/2024/ford/mustang/102840698) | 出品写真2 |
| Ford Mustang（S650） | 米国仕様 Mustang GT ファストバック、6速MT、GTパフォーマンスパッケージ＋アクティブバルブ排気付き、2024年モデル以降 | 真横 | **細部確認だけ** | スマホで撮っていて、少し斜め前からで画像も小さい。後ろのウイングはパフォーマンスパッケージの純正品（高いリアウイングがパッケージに含まれる）と考えられるが、この車で確かめてはいない。 | [Classics on Autotrader 2024 Mustang GT Premium（Hoppermotorplex）](https://classics.autotrader.com/classic-cars/2024/ford/mustang/102840698) | 出品写真4 |
| Ford Mustang（S650） | 米国仕様 Mustang GT ファストバック、6速MT、GTパフォーマンスパッケージ＋アクティブバルブ排気付き、2024年モデル以降 | 真後ろ | **細部確認だけ** | スマホの広角で近くから撮っていて、ナンバー枠は販売店のもの。 | [Classics on Autotrader 2024 Mustang GT Premium（Hoppermotorplex）](https://classics.autotrader.com/classic-cars/2024/ford/mustang/102840698) | 出品写真6 |
| BMW M2（G87） | M2 クーペ 6速MT（後輪駆動）、2024年6月改良後（2025年モデル以降） | 正面 | **細部確認だけ** | スマホで近くかつ少し高めから撮っていて、前バンパー下端が少し切れる。 | [PCARMARKET 2025 BMW M2 Carbon Package](https://www.pcarmarket.com/results/2025-bmw-m2) | 出品写真2 |
| BMW M2（G87） | M2 クーペ 6速MT（後輪駆動）、2024年6月改良後（2025年モデル以降） | 真横 | **細部確認だけ** | スマホで近くから撮っていて、前後の端に遠近のゆがみがある。 | [PCARMARKET 2025 BMW M2 Carbon Package](https://www.pcarmarket.com/results/2025-bmw-m2) | 出品写真5 |
| BMW M2（G87） | M2 クーペ 6速MT（後輪駆動）、2024年6月改良後（2025年モデル以降） | 真後ろ | **細部確認だけ** | スマホで近くから撮っていて、車幅の両端が少し切れる。 | [PCARMARKET 2025 BMW M2 Carbon Package](https://www.pcarmarket.com/results/2025-bmw-m2) | 出品写真8 |
| Porsche 718 Cayman GTS 4.0（982） | 米国仕様 718 Cayman GTS 4.0、6速MT、2021年モデル以降 | 正面 | **輪郭の基準に使える** | プロの撮影。正対・望遠で撮っていてゆがみが少ない。 | [PCARMARKET 400-Mile 2025 Porsche 718 Cayman GTS 4.0 6-Speed](https://www.pcarmarket.com/results/2025-porsche-718-cayman-gts-40-1) | 出品写真12 |
| Porsche 718 Cayman GTS 4.0（982） | 米国仕様 718 Cayman GTS 4.0、6速MT、2021年モデル以降 | 真横 | **輪郭の基準に使える** | プロの撮影。真横・中ほどの高さ・望遠で撮っている。サイドマーカーが透明の社外品に替わっている（形には関係しない）。 | [PCARMARKET 400-Mile 2025 Porsche 718 Cayman GTS 4.0 6-Speed](https://www.pcarmarket.com/results/2025-porsche-718-cayman-gts-40-1) | 出品写真4 |
| Porsche 718 Cayman GTS 4.0（982） | 米国仕様 718 Cayman GTS 4.0、6速MT、2021年モデル以降 | 真後ろ | **輪郭の基準に使える** | プロの撮影。真後ろ・望遠で撮っている。やや低い位置からなので、屋根がわずかに小さく写る。 | [PCARMARKET 400-Mile 2025 Porsche 718 Cayman GTS 4.0 6-Speed](https://www.pcarmarket.com/results/2025-porsche-718-cayman-gts-40-1) | 出品写真7 |
| Audi R8 Coupé V10 performance quattro（4S） | 日本仕様 R8 クーペ V10 performance 5.2 FSI quattro、7速Sトロニック、2019年改良後 | 正面 | **細部確認だけ** | 販売店の写真で、やや低めかつ近めから撮っていて、レンズが分からない。英国のナンバー付き。 | [PistonHeads オークション 2020 Audi R8 V10 Performance Quattro（英国）](https://www.pistonheads.com/buy/auction/19713911) | 出品写真（正面） |
| Audi R8 Coupé V10 performance quattro（4S） | 日本仕様 R8 クーペ V10 performance 5.2 FSI quattro、7速Sトロニック、2019年改良後 | 真横 | **輪郭の基準に使える** | 販売店の写真。真横・中ほどの高さから撮っていて、車全体が写っている。 | [PistonHeads オークション 2020 Audi R8 V10 Performance Quattro（英国）](https://www.pistonheads.com/buy/auction/19713911) | 出品写真（真横） |
| Audi R8 Coupé V10 performance quattro（4S） | 日本仕様 R8 クーペ V10 performance 5.2 FSI quattro、7速Sトロニック、2019年改良後 | 真後ろ | **輪郭の基準に使える** | メーカー公式の静止写真。真後ろから望遠で撮っている。 | [アウディ メディアセンター 静止写真 A192392](https://www.audi.com/en/images/detail/audi-r8-coupe-v10-performance-quattro-until-2024-74451) | A192392 |
| Nissan GT-R（R35） | 日本仕様 GT-R Premium edition（4BA-R35）、2024年モデル | 正面 | **細部確認だけ** | 近めかつ少し高めから撮っていて、ボンネットが大きく写る。 | [Classics on Autotrader 2024 GT-R Premium（Sotheby's Motorsport）](https://classics.autotrader.com/classic-cars/2024/nissan/gt_r/102838544) | 出品写真2 |
| Nissan GT-R（R35） | 日本仕様 GT-R Premium edition（4BA-R35）、2024年モデル | 真横 | **細部確認だけ** | メーカー公式だが少し斜め前から撮っていて、真横ではない。 | [日産グローバルニュースルーム GT-R 2025年モデル 日本発売](https://global.nissannews.com/en/releases/release-97f05e059fef267f8941e9b14316afcb) | 写真9 |
| Nissan GT-R（R35） | 日本仕様 GT-R Premium edition（4BA-R35）、2024年モデル | 真後ろ | **細部確認だけ** | 近めから撮っている。出品文によると排気の中間パイプが社外品で、マフラーの形は信用しない。 | [Classics on Autotrader 2024 GT-R Premium（Sotheby's Motorsport）](https://classics.autotrader.com/classic-cars/2024/nissan/gt_r/102838544) | 出品写真6 |
| Honda Civic Type R（FL5） | 日本仕様 シビック タイプR（6BA-FL5）、6速MT、2022年9月発売型 | 正面 | **細部確認だけ** | 少し高めから撮っていて画像が小さく、前バンパー下端が少し切れる。 | [PistonHeads 2023 Civic Type R（英国ホンダ認定中古車）](https://www.pistonheads.com/buy/listing/20574374) | 出品写真1 |
| Honda Civic Type R（FL5） | 日本仕様 シビック タイプR（6BA-FL5）、6速MT、2022年9月発売型 | 真横 | **細部確認だけ** | メーカー公式だが少し斜めから撮っていて、真横ではない。画像も小さい。 | [ホンダ 新型CIVIC TYPE R発売（2022年9月1日）画像ダウンロード](https://global.honda/jp/news/2022/4220901-civic/image_download.html) | 画像054 |
| Honda Civic Type R（FL5） | 日本仕様 シビック タイプR（6BA-FL5）、6速MT、2022年9月発売型 | 真後ろ | **細部確認だけ** | 少し高めから撮っていて画像が小さい。 | [PistonHeads 2023 Civic Type R（英国ホンダ認定中古車）](https://www.pistonheads.com/buy/listing/20574374) | 出品写真8 |
| Toyota GR86（ZN8） | 日本仕様 GR86 RZ（3BA-ZN8）、6速MT、2021年10月発売型 | 正面 | **輪郭の基準に使える** | メーカー公式の写真。正対で撮っていてゆがみが少ない。 | [トヨタ グローバルニュースルーム GR86 アルバム（2021年10月28日）](https://global.toyota/en/album/images/36247827) | 画像08 |
| Toyota GR86（ZN8） | 日本仕様 GR86 RZ（3BA-ZN8）、6速MT、2021年10月発売型 | 真横 | **輪郭の基準に使える** | メーカー公式の写真。真横から撮っている。 | [トヨタ グローバルニュースルーム GR86 アルバム（2021年10月28日）](https://global.toyota/en/album/images/36247827) | 画像10 |
| Toyota GR86（ZN8） | 日本仕様 GR86 RZ（3BA-ZN8）、6速MT、2021年10月発売型 | 真後ろ | **輪郭の基準に使える** | メーカー公式の写真。真後ろから撮っている。 | [トヨタ グローバルニュースルーム GR86 アルバム（2021年10月28日）](https://global.toyota/en/album/images/36247827) | 画像09 |
| Chevrolet Corvette ZR1（C8） | 米国仕様 Corvette ZR1 クーペ ZTKパッケージ、2025年モデル | 正面 | **細部確認だけ** | 販売店の写真で、低めかつ近めから撮っていて、前のスポイラーが大きく写る。 | [Classics on Autotrader 2025 Corvette ZR1 3LZ ZTK（Earth Motorcars）](https://classics.autotrader.com/classic-cars/2025/chevrolet/corvette/102822045) | 出品写真41 |
| Chevrolet Corvette ZR1（C8） | 米国仕様 Corvette ZR1 クーペ ZTKパッケージ、2025年モデル | 真横 | **細部確認だけ** | 少し斜め前から撮っていて、真横ではない。 | [Classics on Autotrader 2025 Corvette ZR1 3LZ ZTK（Earth Motorcars）](https://classics.autotrader.com/classic-cars/2025/chevrolet/corvette/102822045) | 出品写真12 |
| Chevrolet Corvette ZR1（C8） | 米国仕様 Corvette ZR1 クーペ ZTKパッケージ、2025年モデル | 真後ろ | **細部確認だけ** | 低めから撮っていて、ウイングと屋根の見え方がずれる。 | [Classics on Autotrader 2025 Corvette ZR1 3LZ ZTK（Earth Motorcars）](https://classics.autotrader.com/classic-cars/2025/chevrolet/corvette/102822045) | 出品写真20 |
| Chevrolet Camaro ZL1 1LE（6代目） | 米国仕様 Camaro ZL1 1LE クーペ、6速MT、2019年改良後（2019〜2024年モデル） | 正面 | **輪郭の基準に使える** | オークションのプロ撮影。正対・中ほどの高さ・望遠で撮っている。 | [PCARMARKET 2020 Camaro ZL1 1LE Track Package 6-Speed](https://www.pcarmarket.com/results/2020-chevrolet-camaro-zl1) | 出品写真15 |
| Chevrolet Camaro ZL1 1LE（6代目） | 米国仕様 Camaro ZL1 1LE クーペ、6速MT、2019年改良後（2019〜2024年モデル） | 真横 | **輪郭の基準に使える** | オークションのプロ撮影。真横から撮っている。 | [PCARMARKET 2020 Camaro ZL1 1LE Track Package 6-Speed](https://www.pcarmarket.com/results/2020-chevrolet-camaro-zl1) | 出品写真3 |
| Chevrolet Camaro ZL1 1LE（6代目） | 米国仕様 Camaro ZL1 1LE クーペ、6速MT、2019年改良後（2019〜2024年モデル） | 真後ろ | **輪郭の基準に使える** | オークションのプロ撮影。真後ろから撮っている。 | [PCARMARKET 2020 Camaro ZL1 1LE Track Package 6-Speed](https://www.pcarmarket.com/results/2020-chevrolet-camaro-zl1) | 出品写真7 |
| Aston Martin DB11 AMR | DB11 AMR クーペ（V12）、2018年発表〜生産終了。リポジトリは2019年モデル左ハンドル車を指定 | 正面 | **使えない** | スマホの広角で近くかつ高めから撮っていて、ゆがみが強く、車幅の両端も切れている。ライトやグリルの形もゆがむので細部にも向かない。 | [PCARMARKET 3k-Mile 2020 Aston Martin DB11 AMR](https://www.pcarmarket.com/results/2020-aston-martin-db11-amr) | 出品写真8 |
| Aston Martin DB11 AMR | DB11 AMR クーペ（V12）、2018年発表〜生産終了。リポジトリは2019年モデル左ハンドル車を指定 | 真横 | **細部確認だけ** | スマホで撮っていて、前後の端に遠近のゆがみがある。 | [PCARMARKET 3k-Mile 2020 Aston Martin DB11 AMR](https://www.pcarmarket.com/results/2020-aston-martin-db11-amr) | 出品写真2 |
| Aston Martin DB11 AMR | DB11 AMR クーペ（V12）、2018年発表〜生産終了。リポジトリは2019年モデル左ハンドル車を指定 | 真後ろ | **細部確認だけ** | スマホの広角で少し高めから撮っていて、ゆがみがある。 | [PCARMARKET 3k-Mile 2020 Aston Martin DB11 AMR](https://www.pcarmarket.com/results/2020-aston-martin-db11-amr) | 出品写真4 |
| Maserati MC20 | MC20 クーペ（チェロ・MCPURAではない）、2021年発表の初期型。リポジトリは2022年納車車を指定 | 正面 | **輪郭の基準に使える** | オークションのプロ撮影。正対・望遠で撮っている。 | [PCARMARKET 376-Mile 2022 Maserati MC20](https://www.pcarmarket.com/results/2022-maserati-mc20-4) | 出品写真1 |
| Maserati MC20 | MC20 クーペ（チェロ・MCPURAではない）、2021年発表の初期型。リポジトリは2022年納車車を指定 | 真横 | **輪郭の基準に使える** | オークションのプロ撮影。真横から撮っている。 | [PCARMARKET 376-Mile 2022 Maserati MC20](https://www.pcarmarket.com/results/2022-maserati-mc20-4) | 出品写真3 |
| Maserati MC20 | MC20 クーペ（チェロ・MCPURAではない）、2021年発表の初期型。リポジトリは2022年納車車を指定 | 真後ろ | **輪郭の基準に使える** | オークションのプロ撮影。真後ろから撮っている。 | [PCARMARKET 376-Mile 2022 Maserati MC20](https://www.pcarmarket.com/results/2022-maserati-mc20-4) | 出品写真5 |

## 車種ごとの注意

### Toyota GR Supra（A90）（`assets/vehicles/road_supra.spec.json`）

- 特定：米国仕様 GR Supra 3.0／3.0 Premium、8速AT、2021〜2025年モデル
- 特定の不確かな点：3.0と3.0 Premiumは機械的に同じで数値では区別できない。重量1537kgは公式3,400lb（約1542kg）とほぼ一致。リポジトリの写真資料は2019年の日本仕様RZも使っていて、市場が混ざっている。
- 写真について：トヨタ米国プレスルーム 2023 Toyota GR Supra（3.0、マットホワイト、スタジオ）画像001・004・005 撮影車は6速MTの2023年3.0。外観は8速ATと同じ。

### Nissan Z（RZ34）（`assets/vehicles/road_z.spec.json`）

- 特定：米国仕様 Z Performance、6速MT、2023〜2024年モデル
- 特定の不確かな点：2023年と2024年モデルは数値が同じで区別できない。リポジトリの諸元出典は2025年版。
- 写真について：Classics on Autotrader に掲載の販売店 Duncan Imports and Classic Cars の 2023 Z Proto Spec（6速MT、走行218マイル）の出品写真3・4・6。Proto SpecはPerformanceがベースの240台限定車で、車体と寸法は同じだが、黄色の塗装・ブロンズのホイール・黄色のブレーキキャリパーが違う。
- 輪郭の基準に使える写真を探したが見つからなかった場所：日産米国・ASEANニュースルームの2023 Z写真（走行・斜めの写真が中心）、PCARMARKET（2023〜24年のZの出品なし）

### Ford Mustang（S650）（`assets/vehicles/road_mustang.spec.json`）

- 特定：米国仕様 Mustang GT ファストバック、6速MT、GTパフォーマンスパッケージ＋アクティブバルブ排気付き、2024年モデル以降
- 特定の不確かな点：GTとGT Premiumは数値で区別できない。トレッド1588/1643mmは2026年版公式値（62.4/64.9in＝1585/1648mm）と数mm違い、リポジトリは2024年版を出典にしている。重量1736kgは公式MT 3,731lb（約1692kg）より重く、装備込みの推定値と思われる。
- 写真について：Classics on Autotrader に掲載の販売店 Hoppermotorplex の 2024 Mustang GT Premium ファストバック（6速MT、走行12,858マイル）の出品写真2・4・6。出品文はパフォーマンスパッケージの有無を書いていない。別の出品（Cars & Bids の2024 Mustang GT Premium、無改造）の装備表によると、パフォーマンスパッケージには高いリアウイングが含まれ、黒い19インチホイールは純正の「Nite Pony」パッケージにある。この車の装備表は確かめていない。 装備の確認に使った出品：https://carsandbids.com/auctions/rN5z7vyE/2024-ford-mustang-gt-coupe-premium
- 輪郭の基準に使える写真を探したが見つからなかった場所：Cars & Bids の2024 Mustang GT Premium（6速MT・パフォーマンスパッケージ・無改造、2026年5月落札）＝出品者のスマホ写真で近く広角、PCARMARKET（S650の出品なし）

### BMW M2（G87）（`assets/vehicles/road_m2.spec.json`）

- 特定：M2 クーペ 6速MT（後輪駆動）、2024年6月改良後（2025年モデル以降）
- 特定の不確かな点：トレッド1617/1605mmは今回見た公式ページに載っておらず未確認。重量1705kgはリポジトリがBMW資料のDIN値としている（英国サイトのEU値はMT 1790kg）。
- 写真について：PCARMARKET 2025 BMW M2 Carbon Package の出品写真2・5・8（2025年モデル、8速AT、カーボンルーフ付き。外観は6速MTと同じ）。BMW公式の改良版ギャラリーは画像がダウンロード形式で取り込めなかった。 他の2025年M2の出品も探したが、エアロ改造車や売却済みで写真が見られないものばかりだったため、この1台で3方向をそろえた。
- 輪郭の基準に使える写真を探したが見つからなかった場所：BMWグループのプレスサイト（旧PressClubのスタジオ写真のページは新しいニュースルームへ転送され、検索しても見つからない）、conceptcarz の2023 M2公式写真（英国の走行・風景写真だけ）、PCARMARKETの2024 M2 6速MT（エアロなど改造車）

### Porsche 718 Cayman GTS 4.0（982）（`assets/vehicles/road_718.spec.json`）

- 特定：米国仕様 718 Cayman GTS 4.0、6速MT、2021年モデル以降
- 特定の不確かな点：2021〜2025年モデルで数値は同じとみられ、年式は絞れない。GTS 2.5、GT4、Boxsterではない。
- 写真について：PCARMARKET 400-Mile 2025 Porsche 718 Cayman GTS 4.0 6-Speed の出品写真12・4・7（白、プロの撮影）。出品文によるとサイドマーカーを透明品に、給油口キャップをアルミ品に替えている（純正品も付属）。 以前の版で載せたポルシェ公式の横の写真（サムネイル解像度）と、2023年式の出品のスマホ写真は、この3枚に置き換えた。

### Audi R8 Coupé V10 performance quattro（4S）（`assets/vehicles/road_r8.spec.json`）

- 特定：日本仕様 R8 クーペ V10 performance 5.2 FSI quattro、7速Sトロニック、2019年改良後
- 特定の不確かな点：後トレッド1605mmは日本の資料で直接は確認できていない。2019年改良後〜生産終了まで数値はほぼ同じ。
- 写真について：前と横：PistonHeads オークション 2020 Audi R8 V10 Performance Quattro（英国、右ハンドル、黒）の出品写真。後ろ：アウディ メディアセンター 静止写真（2019年2月、アスカリブルー、画像番号A192392）。 英国車は右ハンドルだが外観は日本仕様と同じ。後ろの公式写真の出典は https://www.audi.com/en/images/detail/audi-r8-coupe-v10-performance-quattro-until-2024-74451 。
- 輪郭の基準に使える写真を探したが見つからなかった場所：PCARMARKETの2022 R8 V10 Performance RWD（グレードが後輪駆動で、写真も出品者のスマホ）、Classics on Autotrader の2020 R8（出品が削除済み）

### Nissan GT-R（R35）（`assets/vehicles/road_gtr.spec.json`）

- 特定：日本仕様 GT-R Premium edition（4BA-R35）、2024年モデル
- 特定の不確かな点：2025年モデルとの数値差は確認していない。トレッド1590/1600mmは今回の出典に載っておらず未確認。
- 写真について：前と後ろ：Classics on Autotrader に掲載の Sotheby's Motorsport（Buy Now）の 2024 GT-R Premium（米国仕様、スーパーシルバー、走行922マイル）の出品写真2・6。横：日産グローバルニュースルーム「GT-R 2025年モデル 日本発売」写真9（ワンガンブルー、白背景）。 米国仕様の外観は日本仕様とほぼ同じ。出品文によると排気の中間パイプは社外品（出口のマフラーが純正かは確かめられていない）。横の公式写真は2025年モデルで、出典は https://global.nissannews.com/en/releases/release-97f05e059fef267f8941e9b14316afcb 。
- 輪郭の基準に使える写真を探したが見つからなかった場所：日産グローバルニュースルーム「GT-R 2025年モデル 日本発売」の32枚（白背景のスタジオ写真もすべて斜め）、webCGの2024年モデル試乗記の写真（細部の写真が中心で読み込めず）、PCARMARKETの2024 GT-R T-spec（エンジンと排気の改造車）

### Honda Civic Type R（FL5）（`assets/vehicles/road_fl5.spec.json`）

- 特定：日本仕様 シビック タイプR（6BA-FL5）、6速MT、2022年9月発売型
- 特定の不確かな点：年次改良で数値が変わったかは確認していない。
- 写真について：前と後ろ：PistonHeads に掲載の英国のホンダ認定中古車 2023 Civic Type R（レーシングブルーパール、6速MT、走行36,390マイル、改造の記載なし）の出品写真1・8。横：ホンダ 新型CIVIC TYPE R発売（2022年9月1日）画像ダウンロード 画像054。 英国仕様は日本仕様と同じ右ハンドルで、外観はほぼ同じ。この出品はすでに売れている。横の公式写真の出典は https://global.honda/jp/news/2022/4220901-civic/image_download.html 。
- 輪郭の基準に使える写真を探したが見つからなかった場所：Car Watch「写真で見る シビック TYPE R（FL5）」（斜め前・斜め後ろの写真）、paultan.org にまとめられたホンダ日本・米国の公式写真75枚（走行と斜めの写真、真正面・真後ろなし）、getoutlines（FL5の三面図は依頼受付中で未作成）

### Toyota GR86（ZN8）（`assets/vehicles/road_gr86.spec.json`）

- 特定：日本仕様 GR86 RZ（3BA-ZN8）、6速MT、2021年10月発売型
- 特定の不確かな点：以降の年次改良で数値が同じかは確認していない。トレッド1520/1550mmは今回の出典に載っておらず未確認。
- 写真について：トヨタ グローバルニュースルーム GR86 アルバム（2021年10月28日、RZ 6MT クリスタルホワイトパール）画像08・10・09

### Chevrolet Corvette ZR1（C8）（`assets/vehicles/road_zr1.spec.json`）

- 特定：米国仕様 Corvette ZR1 クーペ ZTKパッケージ、2025年モデル
- 特定の不確かな点：ZTKは主にカップ2Rタイヤと空力・足まわりの違いで、寸法では区別できない。内装グレード1LZ/3LZも区別できない。
- 写真について：Classics on Autotrader に掲載の販売店 Earth Motorcars の 2025 Corvette ZR1 3LZ クーペ ZTK・カーボンホイール（黒、走行175マイル）の出品写真41・12・20。
- 輪郭の基準に使える写真を探したが見つからなかった場所：PCARMARKET（2025年ZR1の出品なし、2019年の旧型ZR1のみ）

### Chevrolet Camaro ZL1 1LE（6代目）（`assets/vehicles/road_camaro_zl1.spec.json`）

- 特定：米国仕様 Camaro ZL1 1LE クーペ、6速MT、2019年改良後（2019〜2024年モデル）
- 特定の不確かな点：コードの全長4831mm・全高1318mmは2024年ZL1の表（4812mm・1334mm）と違い、1LEの空力部品の差かどうかは確認していない。トレッドはリポジトリ自身が推定値としている。年式はリポジトリが2024年を指定。
- 写真について：PCARMARKET 2020 Chevrolet Camaro ZL1 1LE Track Package 6-Speed の出品写真15・3・7（シャックグリーン、1LEの19インチ鍛造ホイール）。

### Aston Martin DB11 AMR（`assets/vehicles/road_db11.spec.json`）

- 特定：DB11 AMR クーペ（V12）、2018年発表〜生産終了。リポジトリは2019年モデル左ハンドル車を指定
- 特定の不確かな点：トレッド1665/1645mmは今回の出典に載っておらず未確認。AMRの各年式は数値が同じで区別できない。
- 写真について：PCARMARKET 3k-Mile 2020 Aston Martin DB11 AMR の出品写真8・2・4（メテオライトグレー）。 正面と真後ろは条件を満たす写真がほかに見つからず、この出品の写真で代用した。英国のアストンマーティン正規店の認定中古車（2020 DB11 AMR、PistonHeads）や米国の販売店の出品も調べたが、斜めや車内の写真だけだった。
- 輪郭の基準に使える写真を探したが見つからなかった場所：PCARMARKETのほかのDB11（V8・V12で、AMRではない）、PistonHeadsの英国正規店の2020 DB11 AMR（斜め・車内の写真だけ）

### Maserati MC20（`assets/vehicles/road_mc20.spec.json`）

- 特定：MC20 クーペ（チェロ・MCPURAではない）、2021年発表の初期型。リポジトリは2022年納車車を指定
- 特定の不確かな点：重量1540kgはリポジトリが「公称1500kgとは別の走行状態の推定値」としている。
- 写真について：PCARMARKET 376-Mile 2022 Maserati MC20 の出品写真1・3・5（ジャッロ・ジェニオ、外装カーボンパッケージ付き）。

## 輪郭の基準に使える写真がない視点

次の視点は形の合否判定に使える写真がない。形は諸元（`spec_file` の寸法）だけで合わせ、写真は細部確認にだけ使う。

z:front, z:rear, mustang:front, mustang:side, mustang:rear, m2:front, m2:side, m2:rear, r8:front, gtr:front, gtr:side, gtr:rear, fl5:front, fl5:side, fl5:rear, zr1:front, zr1:side, zr1:rear, db11:front, db11:side, db11:rear
