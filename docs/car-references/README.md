# 実車の参照写真一覧（ロードカー13車種）

2026-12-20 作成。3Dモデルの外形を実車に合わせるときの参照写真と、その使い方の分類。機械可読版は [references.json](references.json)。

## 分類

- **輪郭の基準に使える**（outline）：正対・真横・真後ろでゆがみが少なく、車の端が切れておらず、望遠〜標準レンズ相当、年式とグレードが同じで無改造。形（シルエット）合わせに使ってよい。
- **細部確認だけ**（detail）：角度・レンズ・改造などで輪郭の基準にはならない。ライトやグリルの配置、部品の有無などの確認にだけ使う。形の合否判定には使わない。
- **使えない**（unusable）：ゆがみが強いなどで、形にも細部にも使わない。

集計：輪郭の基準 36／細部確認だけ 3／使えない 0（13車種×3視点＝39）。

## 写真の扱い

写真は著作権があるのでリポジトリに入れない。source_url のページから photo の番号（またはファイル名）の写真を手元に保存し、local_file（target/ 以下、git管理外）に置いて使う。Edmunds の写真は、ページで同じファイル名のいちばん大きい版を選ぶ。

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
| Ford Mustang（S650） | 米国仕様 Mustang GT ファストバック、6速MT、GTパフォーマンスパッケージ＋アクティブバルブ排気付き、2024年モデル以降 | 正面 | **輪郭の基準に使える** | フォードの公式写真（2024年 GT Premium）。正対・望遠で撮っている。逆光で下側が暗く、バンパー下端の線は読み取りにくい。 | [Edmunds の写真ページ（メーカー提供の公式写真） Ford 2024 Mustang](https://www.edmunds.com/ford/mustang/2024/pictures) | ファイル名 2024_ford_mustang_coupe_gt-premium_f_oem_1 |
| Ford Mustang（S650） | 米国仕様 Mustang GT ファストバック、6速MT、GTパフォーマンスパッケージ＋アクティブバルブ排気付き、2024年モデル以降 | 真横 | **輪郭の基準に使える** | フォードの公式写真（2024年 GT Premium、パフォーマンスパッケージの高いリアウイングと青いブレーキキャリパー付き）。真横・中ほどの高さから撮っている。車は左向き。 | [Edmunds の写真ページ（メーカー提供の公式写真） Ford 2024 Mustang](https://www.edmunds.com/ford/mustang/2024/pictures) | ファイル名 2024_ford_mustang_coupe_gt-premium_s_oem_1 |
| Ford Mustang（S650） | 米国仕様 Mustang GT ファストバック、6速MT、GTパフォーマンスパッケージ＋アクティブバルブ排気付き、2024年モデル以降 | 真後ろ | **輪郭の基準に使える** | cars.com がスタジオで撮った2024年 Mustang GT の実車写真（パフォーマンスパッケージの高いウイング付き）。真後ろ・中ほどの高さから撮っている。タイヤの下端がわずかに切れる。 | [cars.com「2024 Ford Mustang Up Close」の写真（cars.com の撮影）](https://cars.com/articles/2024-ford-mustang-up-close-if-this-is-the-last-one-its-surely-the-best-one-456933) | ファイル名 ford-mustang-gt-2024-14-exterior-rear-scaled.jpg |
| BMW M2（G87） | M2 クーペ 6速MT（後輪駆動）、2024年6月改良後（2025年モデル以降） | 正面 | **輪郭の基準に使える** | BMWの公式写真（2023年M2、米国での発表時の撮影）。正対・望遠・低めの位置から撮っている。Edmundsに載った版で画像は小さい（幅500px）。 | [Edmunds の写真ページ（メーカー提供の公式写真） BMW 2023 M2](https://www.edmunds.com/bmw/m2/2023/pictures) | ファイル名 2023_bmw_m2_coupe_base_f_oem_1 |
| BMW M2（G87） | M2 クーペ 6速MT（後輪駆動）、2024年6月改良後（2025年モデル以降） | 真横 | **輪郭の基準に使える** | BMWの公式写真（2023年M2）。真横・中ほどの高さから撮っていて、車全体が写っている。車は左向き。 | [Edmunds の写真ページ（メーカー提供の公式写真） BMW 2023 M2](https://www.edmunds.com/bmw/m2/2023/pictures) | ファイル名 2023_bmw_m2_coupe_base_s_oem_1 |
| BMW M2（G87） | M2 クーペ 6速MT（後輪駆動）、2024年6月改良後（2025年モデル以降） | 真後ろ | **輪郭の基準に使える** | BMWの公式写真（2023年M2）。真後ろ・望遠で撮っている。少し高めの位置からで、屋根がわずかに見える。 | [Edmunds の写真ページ（メーカー提供の公式写真） BMW 2023 M2](https://www.edmunds.com/bmw/m2/2023/pictures) | ファイル名 2023_bmw_m2_coupe_base_r_oem_1 |
| Porsche 718 Cayman GTS 4.0（982） | 米国仕様 718 Cayman GTS 4.0、6速MT、2021年モデル以降 | 正面 | **輪郭の基準に使える** | プロの撮影。正対・望遠で撮っていてゆがみが少ない。 | [PCARMARKET 400-Mile 2025 Porsche 718 Cayman GTS 4.0 6-Speed](https://www.pcarmarket.com/results/2025-porsche-718-cayman-gts-40-1) | 出品写真12 |
| Porsche 718 Cayman GTS 4.0（982） | 米国仕様 718 Cayman GTS 4.0、6速MT、2021年モデル以降 | 真横 | **輪郭の基準に使える** | プロの撮影。真横・中ほどの高さ・望遠で撮っている。サイドマーカーが透明の社外品に替わっている（形には関係しない）。 | [PCARMARKET 400-Mile 2025 Porsche 718 Cayman GTS 4.0 6-Speed](https://www.pcarmarket.com/results/2025-porsche-718-cayman-gts-40-1) | 出品写真4 |
| Porsche 718 Cayman GTS 4.0（982） | 米国仕様 718 Cayman GTS 4.0、6速MT、2021年モデル以降 | 真後ろ | **輪郭の基準に使える** | プロの撮影。真後ろ・望遠で撮っている。やや低い位置からなので、屋根がわずかに小さく写る。 | [PCARMARKET 400-Mile 2025 Porsche 718 Cayman GTS 4.0 6-Speed](https://www.pcarmarket.com/results/2025-porsche-718-cayman-gts-40-1) | 出品写真7 |
| Audi R8 Coupé V10 performance quattro（4S） | 日本仕様 R8 クーペ V10 performance 5.2 FSI quattro、7速Sトロニック、2019年改良後 | 正面 | **輪郭の基準に使える** | アウディの公式写真（2020年 R8 V10 performance クーペ、米国）。走行中を正面から望遠で撮っている。 | [Edmunds の写真ページ（メーカー提供の公式写真） Audi 2020 R8](https://www.edmunds.com/audi/r8/2020/pictures) | ファイル名 2020_audi_r8_coupe_performance_f_oem_2 |
| Audi R8 Coupé V10 performance quattro（4S） | 日本仕様 R8 クーペ V10 performance 5.2 FSI quattro、7速Sトロニック、2019年改良後 | 真横 | **輪郭の基準に使える** | 販売店の写真。真横・中ほどの高さから撮っていて、車全体が写っている。 | [PistonHeads オークション 2020 Audi R8 V10 Performance Quattro（英国）](https://www.pistonheads.com/buy/auction/19713911) | 出品写真（真横） |
| Audi R8 Coupé V10 performance quattro（4S） | 日本仕様 R8 クーペ V10 performance 5.2 FSI quattro、7速Sトロニック、2019年改良後 | 真後ろ | **輪郭の基準に使える** | メーカー公式の静止写真。真後ろから望遠で撮っている。 | [アウディ メディアセンター 静止写真 A192392](https://www.audi.com/en/images/detail/audi-r8-coupe-v10-performance-quattro-until-2024-74451) | A192392 |
| Nissan GT-R（R35） | 日本仕様 GT-R Premium edition（4BA-R35）、2024年モデル | 正面 | **輪郭の基準に使える** | 米国の販売店（Performance Nissan）のターンテーブル写真（2024年型 GT-R Premium、ベイサイドブルー。出品文ではSkyline Edition、車体は同じ）。背景は差し替えてある。真正面・中ほどの高さから撮っていて、純正のまま。 | [CarGurus の2024 GT-R 検索（マイアミ周辺）の販売店出品](https://www.cargurus.com/Cars/l-Used-2024-Nissan-GT-R-Miami-c32856_L5213) | 出品 459766566（Performance Nissan）写真 2/31 |
| Nissan GT-R（R35） | 日本仕様 GT-R Premium edition（4BA-R35）、2024年モデル | 真横 | **輪郭の基準に使える** | 日産の公式写真（2024年型 GT-R Skyline Edition、米国。Premium系で車体は同じ、色とホイールが専用）。真横から撮っている。車は右向き。 | [Edmunds の写真ページ（メーカー提供の公式写真） Nissan 2024 GT-R](https://www.edmunds.com/nissan/gt-r/2024/pictures) | ファイル名 2024_nissan_gt-r_coupe_skyline-edition_s_oem_1 |
| Nissan GT-R（R35） | 日本仕様 GT-R Premium edition（4BA-R35）、2024年モデル | 真後ろ | **細部確認だけ** | 米国の販売店（Performance Nissan）の店頭写真（2024年型 GT-R Premium）。真後ろから撮っていて純正のままだが、近くから撮っているためタイヤが隠れ、少し広角でゆがむ。 | [CarGurus の2024 GT-R 検索（マイアミ周辺）の販売店出品](https://www.cargurus.com/Cars/l-Used-2024-Nissan-GT-R-Miami-c32856_L5213) | 出品 459766566（Performance Nissan）写真 6/31 |
| Honda Civic Type R（FL5） | 日本仕様 シビック タイプR（6BA-FL5）、6速MT、2022年9月発売型 | 正面 | **輪郭の基準に使える** | Car Watch の実車写真（日本仕様、2022年9月の撮影）。正面から望遠で撮っていて、車全体が写っている。タイヤの下端がわずかに切れる。 | [Car Watch「写真で見る ホンダ『シビック TYPE R』（7代目/FL5型）」の写真ページ](https://car.watch.impress.co.jp/img/car/docs/1436/350/html/004_o.jpg.html) | 写真 10/92（ファイル名 004_o.jpg） |
| Honda Civic Type R（FL5） | 日本仕様 シビック タイプR（6BA-FL5）、6速MT、2022年9月発売型 | 真横 | **輪郭の基準に使える** | ホンダの公式写真（2025年米国型シビック タイプR。外形は日本のFL5と同じ）。真横・中ほどの高さから撮っている。車は左向き。 | [Edmunds の写真ページ（メーカー提供の公式写真） Honda 2025 Civic](https://www.edmunds.com/honda/civic/2025/pictures) | ファイル名 2025_honda_civic_4dr-hatchback_type-r_s_oem_2 |
| Honda Civic Type R（FL5） | 日本仕様 シビック タイプR（6BA-FL5）、6速MT、2022年9月発売型 | 真後ろ | **輪郭の基準に使える** | webCG の実車写真（日本仕様、2022年9月の撮影）。真後ろ・中ほどの高さから撮っていて、車全体が写っている。 | [webCG「ホンダ・シビック タイプR」の写真ギャラリー](https://www.webcg.net/articles/gallery/46905) | 写真 6/98（ホンダ・シビック タイプR（リアビュー）） |
| Toyota GR86（ZN8） | 日本仕様 GR86 RZ（3BA-ZN8）、6速MT、2021年10月発売型 | 正面 | **輪郭の基準に使える** | メーカー公式の写真。正対で撮っていてゆがみが少ない。 | [トヨタ グローバルニュースルーム GR86 アルバム（2021年10月28日）](https://global.toyota/en/album/images/36247827) | 画像08 |
| Toyota GR86（ZN8） | 日本仕様 GR86 RZ（3BA-ZN8）、6速MT、2021年10月発売型 | 真横 | **輪郭の基準に使える** | メーカー公式の写真。真横から撮っている。 | [トヨタ グローバルニュースルーム GR86 アルバム（2021年10月28日）](https://global.toyota/en/album/images/36247827) | 画像10 |
| Toyota GR86（ZN8） | 日本仕様 GR86 RZ（3BA-ZN8）、6速MT、2021年10月発売型 | 真後ろ | **輪郭の基準に使える** | メーカー公式の写真。真後ろから撮っている。 | [トヨタ グローバルニュースルーム GR86 アルバム（2021年10月28日）](https://global.toyota/en/album/images/36247827) | 画像09 |
| Chevrolet Corvette ZR1（C8） | 米国仕様 Corvette ZR1 クーペ ZTKパッケージ、2025年モデル | 正面 | **輪郭の基準に使える** | cars.com が2024年7月の発表会で撮った実車写真（ZTKパッケージ付きクーペ、黄）。正面・中ほどの高さから撮っていて、車全体が写っている。 | [cars.com「2025 Chevrolet Corvette ZR1 Up Close」の写真（cars.com の撮影）](https://www.cars.com/articles/2025-chevrolet-corvette-zr1-up-close-if-this-is-the-end-what-a-way-to-go-485995) | ファイル名 Chevrolet-Corvette-ZR1-2025-19-exterior-front.jpg |
| Chevrolet Corvette ZR1（C8） | 米国仕様 Corvette ZR1 クーペ ZTKパッケージ、2025年モデル | 真横 | **輪郭の基準に使える** | cars.com が発表会で撮った実車写真（同じ車）。真横・中ほどの高さから撮っていて、車全体が写っている。車は左向き。 | [cars.com「2025 Chevrolet Corvette ZR1 Up Close」の写真（cars.com の撮影）](https://www.cars.com/articles/2025-chevrolet-corvette-zr1-up-close-if-this-is-the-end-what-a-way-to-go-485995) | ファイル名 Chevrolet-Corvette-ZR1-2025-34-exterior-profile.jpg |
| Chevrolet Corvette ZR1（C8） | 米国仕様 Corvette ZR1 クーペ ZTKパッケージ、2025年モデル | 真後ろ | **輪郭の基準に使える** | cars.com が発表会で撮った実車写真（同じ車）。真後ろ・中ほどの高さから撮っていて、ZTKの大きなウイングまで写っている。 | [cars.com「2025 Chevrolet Corvette ZR1 Up Close」の写真（cars.com の撮影）](https://www.cars.com/articles/2025-chevrolet-corvette-zr1-up-close-if-this-is-the-end-what-a-way-to-go-485995) | ファイル名 Chevrolet-Corvette-ZR1-2025-22-exterior-rear.jpg |
| Chevrolet Camaro ZL1 1LE（6代目） | 米国仕様 Camaro ZL1 1LE クーペ、6速MT、2019年改良後（2019〜2024年モデル） | 正面 | **輪郭の基準に使える** | オークションのプロ撮影。正対・中ほどの高さ・望遠で撮っている。 | [PCARMARKET 2020 Camaro ZL1 1LE Track Package 6-Speed](https://www.pcarmarket.com/results/2020-chevrolet-camaro-zl1) | 出品写真15 |
| Chevrolet Camaro ZL1 1LE（6代目） | 米国仕様 Camaro ZL1 1LE クーペ、6速MT、2019年改良後（2019〜2024年モデル） | 真横 | **輪郭の基準に使える** | オークションのプロ撮影。真横から撮っている。 | [PCARMARKET 2020 Camaro ZL1 1LE Track Package 6-Speed](https://www.pcarmarket.com/results/2020-chevrolet-camaro-zl1) | 出品写真3 |
| Chevrolet Camaro ZL1 1LE（6代目） | 米国仕様 Camaro ZL1 1LE クーペ、6速MT、2019年改良後（2019〜2024年モデル） | 真後ろ | **輪郭の基準に使える** | オークションのプロ撮影。真後ろから撮っている。 | [PCARMARKET 2020 Camaro ZL1 1LE Track Package 6-Speed](https://www.pcarmarket.com/results/2020-chevrolet-camaro-zl1) | 出品写真7 |
| Aston Martin DB11 AMR | DB11 AMR クーペ（V12）、2018年発表〜生産終了。リポジトリは2019年モデル左ハンドル車を指定 | 正面 | **輪郭の基準に使える** | アストンマーティンの公式写真（DB11 AMR）。走行中を正面から望遠で撮っている。下側は影で暗い。 | [Edmunds の写真ページ（メーカー提供の公式写真） Aston Martin DB11](https://www.edmunds.com/aston-martin/db11/2020/pictures) | ファイル名 2019_aston-martin_db11_coupe_amr_f_oem_2 |
| Aston Martin DB11 AMR | DB11 AMR クーペ（V12）、2018年発表〜生産終了。リポジトリは2019年モデル左ハンドル車を指定 | 真横 | **輪郭の基準に使える** | アストンマーティンの公式写真（DB11 AMR、走行中の流し撮り）。真横・中ほどの高さから撮っている。車は右向き。 | [Edmunds の写真ページ（メーカー提供の公式写真） Aston Martin DB11](https://www.edmunds.com/aston-martin/db11/2020/pictures) | ファイル名 2019_aston-martin_db11_coupe_amr_s_oem_1 |
| Aston Martin DB11 AMR | DB11 AMR クーペ（V12）、2018年発表〜生産終了。リポジトリは2019年モデル左ハンドル車を指定 | 真後ろ | **輪郭の基準に使える** | 英国の販売店（Phoenix RC）のスタジオ写真（2018年型 DB11 AMR、黒）。真後ろ・中ほどの高さから撮っていて、車全体が写っている。 | [CarGurus UK の DB11 AMR 検索（ロンドン周辺）の販売店出品](https://www.cargurus.co.uk/Cars/t-Used-Aston-Martin-DB11-AMR-London-ev719250_L948721) | 出品 158039996（Phoenix RC limited）写真 3/44 |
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
- 輪郭の基準に使える写真を探したが見つからなかった場所：日産米国・ASEANニュースルームの2023 Z写真（走行・斜めの写真が中心）、PCARMARKET（2023〜24年のZの出品なし）、Edmunds の2023・2024年 Z の写真ページ（日産公式の正面・真後ろは走行中を高い位置から撮ったもの）、webCG の新型フェアレディZ の写真（真正面・真後ろの写真なし、試乗記の写真は会員限定）、cars.com の2023 Z の写真記事（斜めと真横だけ）、KBB の2023 Z Performance の写真31枚（街中で斜めから撮った写真が中心）、CarGurus の米国2023年 Z と2023年 Z Proto Spec 全国（5台。Spartanburg の1台は社外の前リップとボンネットのラッピングあり）、CarGurus の Discovery Nissan の2024 Z Performance（スタジオの正面は近距離、真後ろは斜めだけ、360度表示は読み込めず）

### Ford Mustang（S650）（`assets/vehicles/road_mustang.spec.json`）

- 特定：米国仕様 Mustang GT ファストバック、6速MT、GTパフォーマンスパッケージ＋アクティブバルブ排気付き、2024年モデル以降
- 特定の不確かな点：GTとGT Premiumは数値で区別できない。トレッド1588/1643mmは2026年版公式値（62.4/64.9in＝1585/1648mm）と数mm違い、リポジトリは2024年版を出典にしている。重量1736kgは公式MT 3,731lb（約1692kg）より重く、装備込みの推定値と思われる。
- 写真について：前と横：Edmunds の写真ページ（メーカー提供の公式写真をまとめたもの）に載ったフォードの2024年 Mustang GT Premium 公式写真、ファイル名 f_oem_1・s_oem_1。後ろ：cars.com「2024 Ford Mustang Up Close」の写真（cars.com がスタジオで撮った2024年 Mustang GT、高いウイング付き）、ファイル名 14-exterior-rear。 前と横の出典は https://www.edmunds.com/ford/mustang/2024/pictures 。後ろの出典は https://cars.com/articles/2024-ford-mustang-up-close-if-this-is-the-last-one-its-surely-the-best-one-456933 。以前の版で載せた販売店のスマホ写真は置き換えた。

### BMW M2（G87）（`assets/vehicles/road_m2.spec.json`）

- 特定：M2 クーペ 6速MT（後輪駆動）、2024年6月改良後（2025年モデル以降）
- 特定の不確かな点：トレッド1617/1605mmは今回見た公式ページに載っておらず未確認。重量1705kgはリポジトリがBMW資料のDIN値としている（英国サイトのEU値はMT 1790kg）。
- 写真について：Edmunds の写真ページ（メーカー提供の公式写真をまとめたもの）に載った BMW の2023年 M2 公式写真（ブルックリングレー、米国での発表時の撮影）、ファイル名 f_oem_1・s_oem_1・r_oem_1。2023年型は2024年6月の改良前だが、外形は同じ（改良は出力、文字の色、内装など）。 以前の版で載せた PCARMARKET の2025年 M2 の出品写真（スマホで近くから）は、この3枚に置き換えた。元の写真は BMW グループのニュースルーム「The all-new BMW M2 - Additional Media Assets」にあるとみられるが、同じ1枚かは確かめていない。

### Porsche 718 Cayman GTS 4.0（982）（`assets/vehicles/road_718.spec.json`）

- 特定：米国仕様 718 Cayman GTS 4.0、6速MT、2021年モデル以降
- 特定の不確かな点：2021〜2025年モデルで数値は同じとみられ、年式は絞れない。GTS 2.5、GT4、Boxsterではない。
- 写真について：PCARMARKET 400-Mile 2025 Porsche 718 Cayman GTS 4.0 6-Speed の出品写真12・4・7（白、プロの撮影）。出品文によるとサイドマーカーを透明品に、給油口キャップをアルミ品に替えている（純正品も付属）。 以前の版で載せたポルシェ公式の横の写真（サムネイル解像度）と、2023年式の出品のスマホ写真は、この3枚に置き換えた。

### Audi R8 Coupé V10 performance quattro（4S）（`assets/vehicles/road_r8.spec.json`）

- 特定：日本仕様 R8 クーペ V10 performance 5.2 FSI quattro、7速Sトロニック、2019年改良後
- 特定の不確かな点：後トレッド1605mmは日本の資料で直接は確認できていない。2019年改良後〜生産終了まで数値はほぼ同じ。
- 写真について：前：Edmunds の写真ページ（メーカー提供の公式写真をまとめたもの）に載ったアウディの2020年 R8 V10 performance クーペ（米国）公式写真、ファイル名 f_oem_2。横：PistonHeads オークション 2020 Audi R8 V10 Performance Quattro（英国、右ハンドル、黒）の出品写真。後ろ：アウディ メディアセンター 静止写真（2019年2月、アスカリブルー、画像番号A192392）。 前の出典は https://www.edmunds.com/audi/r8/2020/pictures 。後ろの公式写真の出典は https://www.audi.com/en/images/detail/audi-r8-coupe-v10-performance-quattro-until-2024-74451 。

### Nissan GT-R（R35）（`assets/vehicles/road_gtr.spec.json`）

- 特定：日本仕様 GT-R Premium edition（4BA-R35）、2024年モデル
- 特定の不確かな点：2025年モデルとの数値差は確認していない。トレッド1590/1600mmは今回の出典に載っておらず未確認。
- 写真について：前と後ろ：Classics on Autotrader に掲載の Sotheby's Motorsport の 2024 GT-R Premium（米国仕様、スーパーシルバー）の出品写真2・6。横：Edmunds の写真ページ（メーカー提供の公式写真をまとめたもの）に載った日産の2024年 GT-R Skyline Edition（米国、Premium系）公式写真、ファイル名 s_oem_1（青）。 横の出典は https://www.edmunds.com/nissan/gt-r/2024/pictures 。横の写真は車が右向き。出品文によると前と後ろの車は排気の中間パイプが社外品。
- 輪郭の基準に使える写真を探したが見つからなかった場所：日産グローバルニュースルーム「GT-R 2025年モデル 日本発売」の32枚（白背景のスタジオ写真もすべて斜め）、webCGの2024年モデル試乗記の写真（細部の写真が中心で読み込めず）、PCARMARKETの2024 GT-R T-spec（エンジンと排気の改造車）、Edmunds の2024年 GT-R の写真ページ（正面・真後ろはT-specとNISMOだけで、T-specの真後ろは高い位置から）、日産USAの2024 GT-R プレスキット、日産グローバルの2024年モデル価格発表、レスポンスの2024年モデル詳細画像（日産提供の37枚、Premium editionは斜め1枚だけ）、webCGの2024年 T-spec 試乗記の写真（会員限定で見られない分がある）、classics.autotrader.com の2024 GT-R Premium の販売店出品（1台は社外ホイールと排気、ほかは斜めの写真しか見えない）、cars.com の2024 GT-R の写真記事（T-specとNISMOだけで、真後ろは高い位置からのショー会場写真）、カーセンサー系の中古車サイト（くるまえらび経由。千葉日産と奈良日産の2024年 Premium edition：斜めと近距離の写真だけ）、car-byebuy（アクセス拒否）、モーターファンの中古車ページ（掲載終了）、CarGurus の米国マイアミ周辺の2024 GT-R（Performance Nissan の真後ろは近距離だけ、Auto Boom は社外マフラー）

### Honda Civic Type R（FL5）（`assets/vehicles/road_fl5.spec.json`）

- 特定：日本仕様 シビック タイプR（6BA-FL5）、6速MT、2022年9月発売型
- 特定の不確かな点：年次改良で数値が変わったかは確認していない。
- 写真について：前：Car Watch「写真で見る ホンダ『シビック TYPE R』（7代目/FL5型）」の写真10/92（日本仕様の白、Car Watch の撮影）。後ろ：webCG「ホンダ・シビック タイプR」写真ギャラリーの6/98「リアビュー」（日本仕様の白、webCG の撮影）。横：Edmunds の写真ページ（メーカー提供の公式写真をまとめたもの）に載ったホンダの2025年米国型シビック タイプR 公式写真、ファイル名 s_oem_2（白）。 前の出典は https://car.watch.impress.co.jp/img/car/docs/1436/350/html/004_o.jpg.html 。後ろの出典は https://www.webcg.net/articles/gallery/46905 。横の出典は https://www.edmunds.com/honda/civic/2025/pictures 。米国型と日本のFL5は外形が同じ。

### Toyota GR86（ZN8）（`assets/vehicles/road_gr86.spec.json`）

- 特定：日本仕様 GR86 RZ（3BA-ZN8）、6速MT、2021年10月発売型
- 特定の不確かな点：以降の年次改良で数値が同じかは確認していない。トレッド1520/1550mmは今回の出典に載っておらず未確認。
- 写真について：トヨタ グローバルニュースルーム GR86 アルバム（2021年10月28日、RZ 6MT クリスタルホワイトパール）画像08・10・09

### Chevrolet Corvette ZR1（C8）（`assets/vehicles/road_zr1.spec.json`）

- 特定：米国仕様 Corvette ZR1 クーペ ZTKパッケージ、2025年モデル
- 特定の不確かな点：ZTKは主にカップ2Rタイヤと空力・足まわりの違いで、寸法では区別できない。内装グレード1LZ/3LZも区別できない。
- 写真について：cars.com「2025 Chevrolet Corvette ZR1 Up Close」の写真（2024年7月の発表会で cars.com が撮った ZTK パッケージ付きクーペ、黄）、ファイル名 19-exterior-front・34-exterior-profile・22-exterior-rear。 出典は https://www.cars.com/articles/2025-chevrolet-corvette-zr1-up-close-if-this-is-the-end-what-a-way-to-go-485995 。以前の版で載せた Classics on Autotrader の販売店 Earth Motorcars の出品写真は、この3枚に置き換えた。

### Chevrolet Camaro ZL1 1LE（6代目）（`assets/vehicles/road_camaro_zl1.spec.json`）

- 特定：米国仕様 Camaro ZL1 1LE クーペ、6速MT、2019年改良後（2019〜2024年モデル）
- 特定の不確かな点：コードの全長4831mm・全高1318mmは2024年ZL1の表（4812mm・1334mm）と違い、1LEの空力部品の差かどうかは確認していない。トレッドはリポジトリ自身が推定値としている。年式はリポジトリが2024年を指定。
- 写真について：PCARMARKET 2020 Chevrolet Camaro ZL1 1LE Track Package 6-Speed の出品写真15・3・7（シャックグリーン、1LEの19インチ鍛造ホイール）。

### Aston Martin DB11 AMR（`assets/vehicles/road_db11.spec.json`）

- 特定：DB11 AMR クーペ（V12）、2018年発表〜生産終了。リポジトリは2019年モデル左ハンドル車を指定
- 特定の不確かな点：トレッド1665/1645mmは今回の出典に載っておらず未確認。AMRの各年式は数値が同じで区別できない。
- 写真について：前と横：Edmunds の写真ページ（メーカー提供の公式写真をまとめたもの）に載ったアストンマーティンの DB11 AMR 公式写真、ファイル名 f_oem_2・s_oem_1（横はシグネチャーエディションのライム色の差し色付き、形は同じ）。後ろ：PCARMARKET 3k-Mile 2020 Aston Martin DB11 AMR の出品写真4（メテオライトグレー）。 前と横の出典は https://www.edmunds.com/aston-martin/db11/2020/pictures 。横の写真は車が右向き。後ろは条件を満たす写真が見つからず、出品写真で代用している。

### Maserati MC20（`assets/vehicles/road_mc20.spec.json`）

- 特定：MC20 クーペ（チェロ・MCPURAではない）、2021年発表の初期型。リポジトリは2022年納車車を指定
- 特定の不確かな点：重量1540kgはリポジトリが「公称1500kgとは別の走行状態の推定値」としている。
- 写真について：PCARMARKET 376-Mile 2022 Maserati MC20 の出品写真1・3・5（ジャッロ・ジェニオ、外装カーボンパッケージ付き）。

## 輪郭の基準に使える写真がない視点

次の視点は形の合否判定に使える写真がない。形は諸元（`spec_file` の寸法）だけで合わせ、写真は細部確認にだけ使う。

z:front, z:rear, gtr:rear
