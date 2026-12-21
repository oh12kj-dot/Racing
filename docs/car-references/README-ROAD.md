# 実車の参照写真一覧（ロードカー13車種）

GT3 と F1 の資料は別のフォルダ（gt3/、f1/。それぞれ別の下書きPR）に置き、ファイル名の末尾で区別する（ロードカーは -ROAD）。

2026-12-20 作成、2026-12-21 更新（カマロを SS 1LE、GT-R を NISMO に差し替え）。3Dモデルの外形を実車に合わせるときの参照写真と、その使い方の分類。機械可読版は [references-road.json](references-road.json)。

## ほかのファイル

- [EXTRA-VIEWS-ROAD.md](EXTRA-VIEWS-ROAD.md)：斜め・高い位置・真上・細部の追加写真（133枚、2026-12-21）。形の合否判定には使わず、継ぎ目・塗り分けの3D位置、検証、細部の比率に使う。
- [MEASURE-ROAD.md](MEASURE-ROAD.md)：写真から形・パーツ・塗装の分かれ目・継ぎ目を測る手順（縮尺の決め方、記録先、許容誤差、写真と寸法が食い違ったときの扱い）。
- [REBUILD-PROMPT-ROAD.md](REBUILD-PROMPT-ROAD.md)：KJPC の Claude Code に渡す作り直しのプロンプト。
- [REBUILD-PROMPT-CODEX-ROAD.md](REBUILD-PROMPT-CODEX-ROAD.md)：同じ作り直しのプロンプトの Codex 版（Design Contract を Codex が書いてユーザーの確認を取る形）。

## 分類

- **輪郭の基準に使える**（outline）：正対・真横・真後ろでゆがみが少なく、車の端が切れておらず、望遠〜標準レンズ相当、年式とグレードが同じで無改造。形（シルエット）合わせに使ってよい。
- **細部確認だけ**（detail）：角度・レンズ・改造などで輪郭の基準にはならない。ライトやグリルの配置、部品の有無などの確認にだけ使う。形の合否判定には使わない。
- **使えない**（unusable）：ゆがみが強いなどで、形にも細部にも使わない。

集計：輪郭の基準 39／細部確認だけ 0／使えない 0（13車種×3視点＝39）。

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
| Nissan Z（RZ34） | 米国仕様 Z Performance、6速MT、2023〜2024年モデル | 正面 | **輪郭の基準に使える** | Hagerty Marketplace のオークションに出品者が載せた写真（2023年型 Z Proto Spec、純正のまま）。真正面・少し離れて撮っていて、車全体が写っている。少し高めからなのでボンネットが見える。 | [Hagerty Marketplace「5,100-mile 2023 Nissan Z Proto Spec Six-Speed」のオークション写真](https://www.hagerty.com/marketplace/auction/2023-nissan-z-proto-spec/7qDCr8TPilnSaGetSRNHnD) | 写真 6/164 |
| Nissan Z（RZ34） | 米国仕様 Z Performance、6速MT、2023〜2024年モデル | 真横 | **輪郭の基準に使える** | 販売店のスタジオ写真。真横・中ほどの高さから撮っていて、車全体が写っている。Proto Specのため金色ホイールと黄色キャリパーは量産のPerformanceと違う（形は同じ）。 | [Classics on Autotrader 2023 Z Proto Spec（Duncan Imports）](https://classics.autotrader.com/classic-cars/2023/nissan/z/102781893) | 出品写真4 |
| Nissan Z（RZ34） | 米国仕様 Z Performance、6速MT、2023〜2024年モデル | 真後ろ | **輪郭の基準に使える** | Hagerty Marketplace のオークションに出品者が載せた写真（同じ2023年型 Z Proto Spec）。真後ろ・中ほどの高さから撮っていて、車全体が写っている。ナンバーはぼかした。 | [Hagerty Marketplace「5,100-mile 2023 Nissan Z Proto Spec Six-Speed」のオークション写真](https://www.hagerty.com/marketplace/auction/2023-nissan-z-proto-spec/7qDCr8TPilnSaGetSRNHnD) | 写真 10/164 |
| Ford Mustang（S650） | 米国仕様 Mustang GT ファストバック、6速MT、GTパフォーマンスパッケージ＋アクティブバルブ排気付き、2024年モデル以降 | 正面 | **輪郭の基準に使える** | cars.com がスタジオで撮った実車写真（2024年 Mustang GT、パフォーマンスパッケージ付き）。明るい背景で真正面から撮っていて、車全体とバンパー下端まで写っている。少し高めからなのでボンネットが見え、デイライトが点いている。 | [cars.com「2024 Ford Mustang Up Close」の写真（cars.com の撮影）](https://cars.com/articles/2024-ford-mustang-up-close-if-this-is-the-last-one-its-surely-the-best-one-456933) | 外装ギャラリーの写真 2/18 |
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
| Nissan GT-R NISMO（R35） | 日本仕様 GT-R NISMO（4BA-R35）、2024年モデル（2023年3月〜2024年6月） | 正面 | **輪郭の基準に使える** | 日産の公式スタジオ画像（2024年モデル GT-R NISMO。写真ではなくCGの可能性がある）。真正面・中ほどの高さから写している。下側が暗く、タイヤの下端は見えにくい。 | [evo「2024 Nissan GT-R debuts in base and Nismo variants – pictures」に載った日産の公式画像](https://www.evo.co.uk/nissan/gt-r/205578/2024-nissan-gt-r-debuts-in-base-and-nismo-variants-pictures) | ファイル名 NISSAN-GT-R-NISMO-MY2024_04（MY24 GT-R Nismo – nose） |
| Nissan GT-R NISMO（R35） | 日本仕様 GT-R NISMO（4BA-R35）、2024年モデル（2023年3月〜2024年6月） | 真横 | **輪郭の基準に使える** | メーカー提供の公式写真（米国の2024年 GT-R NISMO、屋外）。真横・中ほどの高さから撮っていて、車全体が写っている。車は左向き。 | [Edmunds の写真ページ（メーカー提供の公式写真） Nissan 2024 GT-R](https://www.edmunds.com/nissan/gt-r/2024/pictures) | 2024年 GT-R NISMO の写真 34/169 |
| Nissan GT-R NISMO（R35） | 日本仕様 GT-R NISMO（4BA-R35）、2024年モデル（2023年3月〜2024年6月） | 真後ろ | **輪郭の基準に使える** | 日産の公式スタジオ画像（2024年モデル GT-R NISMO。写真ではなくCGの可能性がある）。真後ろ・中ほどの高さから写していて、新しいリアウイングまで写っている。下側が暗い。 | [evo「2024 Nissan GT-R debuts in base and Nismo variants – pictures」に載った日産の公式画像](https://www.evo.co.uk/nissan/gt-r/205578/2024-nissan-gt-r-debuts-in-base-and-nismo-variants-pictures) | ファイル名 NISSAN-GT-R-NISMO-MY2024_05（MY24 GT-R Nismo – tail） |
| Honda Civic Type R（FL5） | 日本仕様 シビック タイプR（6BA-FL5）、6速MT、2022年9月発売型 | 正面 | **輪郭の基準に使える** | Car Watch の実車写真（日本仕様、2022年9月の撮影）。正面から望遠で撮っていて、車全体が写っている。タイヤの下端がわずかに切れる。 | [Car Watch「写真で見る ホンダ『シビック TYPE R』（7代目/FL5型）」の写真ページ](https://car.watch.impress.co.jp/img/car/docs/1436/350/html/004_o.jpg.html) | 写真 10/92（ファイル名 004_o.jpg） |
| Honda Civic Type R（FL5） | 日本仕様 シビック タイプR（6BA-FL5）、6速MT、2022年9月発売型 | 真横 | **輪郭の基準に使える** | ホンダの公式写真（2025年米国型シビック タイプR。外形は日本のFL5と同じ）。真横・中ほどの高さから撮っている。車は左向き。 | [Edmunds の写真ページ（メーカー提供の公式写真） Honda 2025 Civic](https://www.edmunds.com/honda/civic/2025/pictures) | ファイル名 2025_honda_civic_4dr-hatchback_type-r_s_oem_2 |
| Honda Civic Type R（FL5） | 日本仕様 シビック タイプR（6BA-FL5）、6速MT、2022年9月発売型 | 真後ろ | **輪郭の基準に使える** | webCG の実車写真（日本仕様、2022年9月の撮影）。真後ろ・中ほどの高さから撮っていて、車全体が写っている。 | [webCG「ホンダ・シビック タイプR」の写真ギャラリー](https://www.webcg.net/articles/gallery/46905) | 写真 6/98（ホンダ・シビック タイプR（リアビュー）） |
| Toyota GR86（ZN8） | 日本仕様 GR86 RZ（3BA-ZN8）、6速MT、2021年10月発売型 | 正面 | **輪郭の基準に使える** | メーカー公式の写真。正対で撮っていてゆがみが少ない。 | [トヨタ グローバルニュースルーム GR86 アルバム（2021年10月28日）](https://global.toyota/en/album/images/36247827) | 画像08 |
| Toyota GR86（ZN8） | 日本仕様 GR86 RZ（3BA-ZN8）、6速MT、2021年10月発売型 | 真横 | **輪郭の基準に使える** | メーカー公式の写真。真横から撮っている。 | [トヨタ グローバルニュースルーム GR86 アルバム（2021年10月28日）](https://global.toyota/en/album/images/36247827) | 画像10 |
| Toyota GR86（ZN8） | 日本仕様 GR86 RZ（3BA-ZN8）、6速MT、2021年10月発売型 | 真後ろ | **輪郭の基準に使える** | メーカー公式の写真。真後ろから撮っている。 | [トヨタ グローバルニュースルーム GR86 アルバム（2021年10月28日）](https://global.toyota/en/album/images/36247827) | 画像09 |
| Chevrolet Corvette ZR1（C8） | 米国仕様 Corvette ZR1 クーペ ZTKパッケージ、2025年モデル | 正面 | **輪郭の基準に使える** | cars.com が2024年7月の発表会で撮った実車写真（ZTKパッケージ付きクーペ、黄）。正面・中ほどの高さから撮っていて、車全体が写っている。 | [cars.com「2025 Chevrolet Corvette ZR1 Up Close」の写真（cars.com の撮影）](https://www.cars.com/articles/2025-chevrolet-corvette-zr1-up-close-if-this-is-the-end-what-a-way-to-go-485995) | ファイル名 Chevrolet-Corvette-ZR1-2025-19-exterior-front.jpg |
| Chevrolet Corvette ZR1（C8） | 米国仕様 Corvette ZR1 クーペ ZTKパッケージ、2025年モデル | 真横 | **輪郭の基準に使える** | cars.com が発表会で撮った実車写真（同じ車）。真横・中ほどの高さから撮っていて、車全体が写っている。車は左向き。 | [cars.com「2025 Chevrolet Corvette ZR1 Up Close」の写真（cars.com の撮影）](https://www.cars.com/articles/2025-chevrolet-corvette-zr1-up-close-if-this-is-the-end-what-a-way-to-go-485995) | ファイル名 Chevrolet-Corvette-ZR1-2025-34-exterior-profile.jpg |
| Chevrolet Corvette ZR1（C8） | 米国仕様 Corvette ZR1 クーペ ZTKパッケージ、2025年モデル | 真後ろ | **輪郭の基準に使える** | cars.com が発表会で撮った実車写真（同じ車）。真後ろ・中ほどの高さから撮っていて、ZTKの大きなウイングまで写っている。 | [cars.com「2025 Chevrolet Corvette ZR1 Up Close」の写真（cars.com の撮影）](https://www.cars.com/articles/2025-chevrolet-corvette-zr1-up-close-if-this-is-the-end-what-a-way-to-go-485995) | ファイル名 Chevrolet-Corvette-ZR1-2025-22-exterior-rear.jpg |
| Chevrolet Camaro SS 1LE（6代目） | 米国仕様 Camaro 2SS クーペ 1LE パッケージ、6速MT、2024年モデル（2020年改良後の顔） | 正面 | **輪郭の基準に使える** | PCARMARKET の個人出品の写真（2024年 2SS 1LE・6速MT、純正のまま）。真正面・少し離れて撮っていて、車全体とスプリッターの下端まで写っている。スマートフォン撮影で少し高めからなので、ボンネットが見える。 | [PCARMARKET「50-Kilometer 2024 Chevrolet Camaro SS Coupe 1LE 6-Speed」の出品写真（個人出品）](https://www.pcarmarket.com/results/2024-chevrolet-camaro-ss-1le) | 写真 1/75 |
| Chevrolet Camaro SS 1LE（6代目） | 米国仕様 Camaro 2SS クーペ 1LE パッケージ、6速MT、2024年モデル（2020年改良後の顔） | 真横 | **輪郭の基準に使える** | 同じ出品の写真。真横・中ほどの高さから撮っていて、車全体が写っている。車は左向き。 | [PCARMARKET「50-Kilometer 2024 Chevrolet Camaro SS Coupe 1LE 6-Speed」の出品写真（個人出品）](https://www.pcarmarket.com/results/2024-chevrolet-camaro-ss-1le) | 写真 5/75 |
| Chevrolet Camaro SS 1LE（6代目） | 米国仕様 Camaro 2SS クーペ 1LE パッケージ、6速MT、2024年モデル（2020年改良後の顔） | 真後ろ | **輪郭の基準に使える** | 同じ出品の写真。真後ろからやや近めに撮っていて、車全体とタイヤの下端まで写っている。ナンバーは付いていない。 | [PCARMARKET「50-Kilometer 2024 Chevrolet Camaro SS Coupe 1LE 6-Speed」の出品写真（個人出品）](https://www.pcarmarket.com/results/2024-chevrolet-camaro-ss-1le) | 写真 7/75 |
| Aston Martin DB11 AMR | DB11 AMR クーペ（V12）、2018年発表〜生産終了。リポジトリは2019年モデル左ハンドル車を指定 | 正面 | **輪郭の基準に使える** | アストンマーティンの公式写真（DB11 AMR）。走行中を正面から望遠で撮っている。下側は影で暗い。 | [Edmunds の写真ページ（メーカー提供の公式写真） Aston Martin DB11](https://www.edmunds.com/aston-martin/db11/2020/pictures) | ファイル名 2019_aston-martin_db11_coupe_amr_f_oem_2 |
| Aston Martin DB11 AMR | DB11 AMR クーペ（V12）、2018年発表〜生産終了。リポジトリは2019年モデル左ハンドル車を指定 | 真横 | **輪郭の基準に使える** | アストンマーティンの公式写真（DB11 AMR、走行中の流し撮り）。真横・中ほどの高さから撮っている。車は右向き。 | [Edmunds の写真ページ（メーカー提供の公式写真） Aston Martin DB11](https://www.edmunds.com/aston-martin/db11/2020/pictures) | ファイル名 2019_aston-martin_db11_coupe_amr_s_oem_1 |
| Aston Martin DB11 AMR | DB11 AMR クーペ（V12）、2018年発表〜生産終了。リポジトリは2019年モデル左ハンドル車を指定 | 真後ろ | **輪郭の基準に使える** | 英国の販売店（Phoenix RC）のスタジオ写真（2018年型 DB11 AMR、黒）。真後ろ・中ほどの高さから撮っていて、車全体が写っている。 | [CarGurus UK の DB11 AMR 検索（ロンドン周辺）の販売店出品](https://www.cargurus.co.uk/Cars/t-Used-Aston-Martin-DB11-AMR-London-ev719250_L948721) | 出品 158039996（Phoenix RC limited）写真 3/44 |
| Maserati MC20 | MC20 クーペ（チェロ・MCPURAではない）、2021年発表の初期型。リポジトリは2022年納車車を指定 | 正面 | **輪郭の基準に使える** | オークションのプロ撮影。正対・望遠で撮っている。 | [PCARMARKET 376-Mile 2022 Maserati MC20](https://www.pcarmarket.com/results/2022-maserati-mc20-4) | 出品写真1 |
| Maserati MC20 | MC20 クーペ（チェロ・MCPURAではない）、2021年発表の初期型。リポジトリは2022年納車車を指定 | 真横 | **輪郭の基準に使える** | オークションのプロ撮影。真横から撮っている。 | [PCARMARKET 376-Mile 2022 Maserati MC20](https://www.pcarmarket.com/results/2022-maserati-mc20-4) | 出品写真3 |
| Maserati MC20 | MC20 クーペ（チェロ・MCPURAではない）、2021年発表の初期型。リポジトリは2022年納車車を指定 | 真後ろ | **輪郭の基準に使える** | オークションのプロ撮影。真後ろから撮っている。 | [PCARMARKET 376-Mile 2022 Maserati MC20](https://www.pcarmarket.com/results/2022-maserati-mc20-4) | 出品写真5 |

## 車種ごとの注意

### Toyota GR Supra（A90）（`assets/vehicles/road_supra.spec.json`）

- 特定：米国仕様 GR Supra 3.0／3.0 Premium、8速AT、2021〜2025年モデル
  - 根拠：全長・全幅・全高 4381/1854/1293mm、ホイールベース2470mm、トレッド1595/1590mmが米国公式値（172.5×73.0×50.9in、WB97.2in、トレッド62.8/62.6in）と一致。
  - 根拠：タイヤ255/35ZR19・275/35ZR19、最終減速比3.15（公式3.154）が一致。
  - 根拠：最大トルク499Nm＝368lb-ft。2021年モデル以降の382hp版の値で、2020年モデル（365lb-ft）ではない。
- 特定の不確かな点：3.0と3.0 Premiumは機械的に同じで数値では区別できない。重量1537kgは公式3,400lb（約1542kg）とほぼ一致。リポジトリの写真資料は2019年の日本仕様RZも使っていて、市場が混ざっている。
- 写真について：トヨタ米国プレスルーム 2023 Toyota GR Supra（3.0、マットホワイト、スタジオ）画像001・004・005 撮影車は6速MTの2023年3.0。外観は8速ATと同じ。

### Nissan Z（RZ34）（`assets/vehicles/road_z.spec.json`）

- 特定：米国仕様 Z Performance、6速MT、2023〜2024年モデル
  - 根拠：トレッド1555/1565mm＝Performanceの61.2/61.6in（Sportは61.6/62.8in）で、グレードが決まる。
  - 根拠：タイヤ255/40R19・275/35R19はPerformance専用（Sportは245/45R18）。
  - 根拠：6速MTのギア比3.79/2.32/1.62/1.27/1.00/0.79と最終減速比3.54が公式（3.795…/3.538）と一致。トルク475Nm＝350lb-ft。
  - 根拠：全長・全幅・全高 4380/1845/1316mm＝172.4×72.6×51.8in。重量1608kgは公式MT 3,536lb（約1604kg）にほぼ一致。
- 特定の不確かな点：2023年と2024年モデルは数値が同じで区別できない。リポジトリの諸元出典は2025年版。
- 写真について：前と後ろ：Hagerty Marketplace のオークション「5,100-mile 2023 Nissan Z Proto Spec Six-Speed」に出品者が載せた写真 6/164・10/164。横：Classics on Autotrader に掲載の販売店 Duncan Imports and Classic Cars の 2023 Z Proto Spec の出品写真4。Proto SpecはPerformanceがベースの240台限定車で、車体と寸法は同じだが、黄色の塗装・ブロンズのホイール・黄色のブレーキキャリパーが違う。 前と後ろの出典は https://www.hagerty.com/marketplace/auction/2023-nissan-z-proto-spec/7qDCr8TPilnSaGetSRNHnD 。後ろの写真のナンバーはぼかした。横の出典は https://classics.autotrader.com/classic-cars/2023/nissan/z/102781893 。

### Ford Mustang（S650）（`assets/vehicles/road_mustang.spec.json`）

- 特定：米国仕様 Mustang GT ファストバック、6速MT、GTパフォーマンスパッケージ＋アクティブバルブ排気付き、2024年モデル以降
  - 根拠：最終減速比3.73はGTパフォーマンスパッケージのTorsen LSD（標準は3.55）。
  - 根拠：トルク567Nm＝418lb-ftはアクティブバルブ排気付きの値（標準415lb-ft）。
  - 根拠：6速MTギア比3.24/2.10/1.42/1.00/0.81/0.62が公式MT-82（3.23/2.10/1.42/1.00/0.81/0.62）とほぼ一致。
  - 根拠：全長4811mm＝189.4in、全高1397mm＝55.0in、ホイールベース2719mm≒107.0in。タイヤ255/40R19・275/40R19は公式の19インチ異径サマータイヤ。
- 特定の不確かな点：GTとGT Premiumは数値で区別できない。トレッド1588/1643mmは2026年版公式値（62.4/64.9in＝1585/1648mm）と数mm違い、リポジトリは2024年版を出典にしている。重量1736kgは公式MT 3,731lb（約1692kg）より重く、装備込みの推定値と思われる。
- 写真について：前と後ろ：cars.com「2024 Ford Mustang Up Close」の写真（cars.com がスタジオで撮った2024年 Mustang GT、パフォーマンスパッケージ付き）、外装ギャラリーの写真 2/18 とファイル名 14-exterior-rear。横：Edmunds の写真ページ（メーカー提供の公式写真をまとめたもの）に載ったフォードの2024年 Mustang GT Premium 公式写真、ファイル名 s_oem_1。 前と後ろの出典は https://cars.com/articles/2024-ford-mustang-up-close-if-this-is-the-last-one-its-surely-the-best-one-456933 。横の出典は https://www.edmunds.com/ford/mustang/2024/pictures 。以前の版の正面（暗い背景で逆光、ライトが光っている公式写真）は置き換えた。

### BMW M2（G87）（`assets/vehicles/road_m2.spec.json`）

- 特定：M2 クーペ 6速MT（後輪駆動）、2024年6月改良後（2025年モデル以降）
  - 根拠：全長・全幅・全高 4580/1887/1403mm、ホイールベース2747mmが公式値と一致。
  - 根拠：最大トルク550NmはMT車の値（8速ATは600Nm）。
  - 根拠：353kW（480hp）は2024年6月の改良で20hp上がった後の値。改良前は338kW（460hp）。
  - 根拠：タイヤ275/35ZR19・285/30ZR20（前19・後20インチ）は標準。
- 特定の不確かな点：トレッド1617/1605mmは今回見た公式ページに載っておらず未確認。重量1705kgはリポジトリがBMW資料のDIN値としている（英国サイトのEU値はMT 1790kg）。
- 写真について：Edmunds の写真ページ（メーカー提供の公式写真をまとめたもの）に載った BMW の2023年 M2 公式写真（ブルックリングレー、米国での発表時の撮影）、ファイル名 f_oem_1・s_oem_1・r_oem_1。2023年型は2024年6月の改良前だが、外形は同じ（改良は出力、文字の色、内装など）。 以前の版で載せた PCARMARKET の2025年 M2 の出品写真（スマホで近くから）は、この3枚に置き換えた。元の写真は BMW グループのニュースルーム「The all-new BMW M2 - Additional Media Assets」にあるとみられるが、同じ1枚かは確かめていない。

### Porsche 718 Cayman GTS 4.0（982）（`assets/vehicles/road_718.spec.json`）

- 特定：米国仕様 718 Cayman GTS 4.0、6速MT、2021年モデル以降
  - 根拠：全長・全幅・全高 4405/1801/1276mm、ホイールベース2475mm、トレッド1527/1535mmがポルシェ米国の技術資料と一致。
  - 根拠：394hp、309lb-ft（420Nm）、空車重量3,166lb＝1436kgが一致。
  - 根拠：20インチ 235/35ZR20・265/35ZR20。
- 特定の不確かな点：2021〜2025年モデルで数値は同じとみられ、年式は絞れない。GTS 2.5、GT4、Boxsterではない。
- 写真について：PCARMARKET 400-Mile 2025 Porsche 718 Cayman GTS 4.0 6-Speed の出品写真12・4・7（白、プロの撮影）。出品文によるとサイドマーカーを透明品に、給油口キャップをアルミ品に替えている（純正品も付属）。 以前の版で載せたポルシェ公式の横の写真（サムネイル解像度）と、2023年式の出品のスマホ写真は、この3枚に置き換えた。

### Audi R8 Coupé V10 performance quattro（4S）（`assets/vehicles/road_r8.spec.json`）

- 特定：日本仕様 R8 クーペ V10 performance 5.2 FSI quattro、7速Sトロニック、2019年改良後
  - 根拠：全長・全幅・全高 4430/1940/1240mm、ホイールベース2650mm、1670kg、620PS/580Nmが日本仕様の値と一致。
  - 根拠：20インチ 245/30R20・305/30R20は日本仕様の値。ドイツ仕様（2024年5月資料）は19インチ・後トレッド1599mm・全高1236mmで、日本仕様と分かる。
- 特定の不確かな点：後トレッド1605mmは日本の資料で直接は確認できていない。2019年改良後〜生産終了まで数値はほぼ同じ。
- 写真について：前：Edmunds の写真ページ（メーカー提供の公式写真をまとめたもの）に載ったアウディの2020年 R8 V10 performance クーペ（米国）公式写真、ファイル名 f_oem_2。横：PistonHeads オークション 2020 Audi R8 V10 Performance Quattro（英国、右ハンドル、黒）の出品写真。後ろ：アウディ メディアセンター 静止写真（2019年2月、アスカリブルー、画像番号A192392）。 前の出典は https://www.edmunds.com/audi/r8/2020/pictures 。後ろの公式写真の出典は https://www.audi.com/en/images/detail/audi-r8-coupe-v10-performance-quattro-until-2024-74451 。

### Nissan GT-R NISMO（R35）（`assets/vehicles/road_gtr.spec.json`）

- 特定：日本仕様 GT-R NISMO（4BA-R35）、2024年モデル（2023年3月〜2024年6月）
  - 根拠：2026年12月21日、KJが差し替え候補からNISMO（2024年）を選んだ（以前の一覧は Premium edition）。
  - 根拠：2024年モデルのGT-R NISMO（2023年3月〜2024年6月）の諸元（221616.com）：全長4700mm・全幅1895mm・全高1370mm、ホイールベース2780mm、車両重量1720kg、600PS（441kW）・652Nm、タイヤ前255/40ZRF20・後285/35ZRF20、6速DCT・フルタイム4WD。
  - 根拠：2024年モデルでNISMOは新しいフロントまわりとスワンネック式の新しいリアウイングになり、ダウンフォースが約13%増えた（GAZOOの発表記事）。全長はPremium editionより10mm短い。
- 特定の不確かな点：2024年モデルのトレッドは出典に載っておらず未確認（旧型NISMOの日産諸元表では前後1600mm）。リポジトリの road_gtr.spec.json は Premium edition の値（全長4710mm・1770kg など）のままで、NISMO の値には直していない。
- 写真について：前と後ろ：evo「2024 Nissan GT-R debuts in base and Nismo variants – pictures」に載った日産の2024年 GT-R NISMO 公式スタジオ画像（ファイル名 NISSAN-GT-R-NISMO-MY2024_04 と _05）。横：Edmunds の写真ページ（メーカー提供の公式写真をまとめたもの）の2024年 GT-R NISMO、34/169枚目。 前と後ろの出典は https://www.evo.co.uk/nissan/gt-r/205578/2024-nissan-gt-r-debuts-in-base-and-nismo-variants-pictures 。横の出典は https://www.edmunds.com/nissan/gt-r/2024/pictures/ 。前と後ろの画像は、背景や映り込みの様子から写真ではなくCGの可能性がある。前と後ろはグレー、横は青の車で、色と一部の部品（ボンネットの素材など）は違うが車体の形は同じ。前と後ろは下側が暗く、タイヤの下端は見えにくい。横の写真は車が左向き。以前の版の写真（2024年 Premium／Skyline Edition）は置き換えた。

### Honda Civic Type R（FL5）（`assets/vehicles/road_fl5.spec.json`）

- 特定：日本仕様 シビック タイプR（6BA-FL5）、6速MT、2022年9月発売型
  - 根拠：全長・全幅・全高 4595/1890/1405mm、ホイールベース2735mm、トレッド1625/1615mm、1430kgがホンダ公式諸元と完全一致。
  - 根拠：ギア比3.625/2.115/1.529/1.125/0.911/0.734と最終減速比3.842も一致。タイヤ265/30ZR19。
- 特定の不確かな点：年次改良で数値が変わったかは確認していない。
- 写真について：前：Car Watch「写真で見る ホンダ『シビック TYPE R』（7代目/FL5型）」の写真10/92（日本仕様の白、Car Watch の撮影）。後ろ：webCG「ホンダ・シビック タイプR」写真ギャラリーの6/98「リアビュー」（日本仕様の白、webCG の撮影）。横：Edmunds の写真ページ（メーカー提供の公式写真をまとめたもの）に載ったホンダの2025年米国型シビック タイプR 公式写真、ファイル名 s_oem_2（白）。 前の出典は https://car.watch.impress.co.jp/img/car/docs/1436/350/html/004_o.jpg.html 。後ろの出典は https://www.webcg.net/articles/gallery/46905 。横の出典は https://www.edmunds.com/honda/civic/2025/pictures 。米国型と日本のFL5は外形が同じ。

### Toyota GR86（ZN8）（`assets/vehicles/road_gr86.spec.json`）

- 特定：日本仕様 GR86 RZ（3BA-ZN8）、6速MT、2021年10月発売型
  - 根拠：全長・全幅・全高 4265/1775/1310mm、ホイールベース2575mm、1270kg、235PS/250NmがRZ 6MTと一致。
  - 根拠：タイヤ215/40R18はRZ。
- 特定の不確かな点：以降の年次改良で数値が同じかは確認していない。トレッド1520/1550mmは今回の出典に載っておらず未確認。
- 写真について：トヨタ グローバルニュースルーム GR86 アルバム（2021年10月28日、RZ 6MT クリスタルホワイトパール）画像08・10・09

### Chevrolet Corvette ZR1（C8）（`assets/vehicles/road_zr1.spec.json`）

- 特定：米国仕様 Corvette ZR1 クーペ ZTKパッケージ、2025年モデル
  - 根拠：全長・全幅・全高 4722/2025/1234mm、ホイールベース2723mm、トレッド1685/1678mmが2025年ZR1クーペと一致。
  - 根拠：1123Nm（828lb-ft）、乾燥重量1665kg。タイヤ275/30ZR20・345/25ZR21。
- 特定の不確かな点：ZTKは主にカップ2Rタイヤと空力・足まわりの違いで、寸法では区別できない。内装グレード1LZ/3LZも区別できない。
- 写真について：cars.com「2025 Chevrolet Corvette ZR1 Up Close」の写真（2024年7月の発表会で cars.com が撮った ZTK パッケージ付きクーペ、黄）、ファイル名 19-exterior-front・34-exterior-profile・22-exterior-rear。 出典は https://www.cars.com/articles/2025-chevrolet-corvette-zr1-up-close-if-this-is-the-end-what-a-way-to-go-485995 。以前の版で載せた Classics on Autotrader の販売店 Earth Motorcars の出品写真は、この3枚に置き換えた。

### Chevrolet Camaro SS 1LE（6代目）（`assets/vehicles/road_camaro_zl1.spec.json`）

- 特定：米国仕様 Camaro 2SS クーペ 1LE パッケージ、6速MT、2024年モデル（2020年改良後の顔）
  - 根拠：2026年12月21日、KJが差し替え候補からSS 1LE（2024年）を選んだ（以前の一覧は ZL1 1LE）。
  - 根拠：2024年SSクーペの諸元（GM Authority）：全長4783mm・全幅1897mm・全高1349mm、ホイールベース2811mm、トレッド前1588mm・後1618mm。1LE付き6速MTの車両重量は1703kg（1LEなしより31kg重い）。6.2L V8（LT1）455hp・455lb-ft（339kW・614Nm）。
  - 根拠：1LEのタイヤは前285/30R20・後305/30R20（グッドイヤーの車種別タイヤ表）。写真の出品車も前285/30のGoodyear Eagle F1、20インチ鍛造ホイール、フロントスプリッター、リアスポイラー、ブレンボ、電子制御LSD付き。
- 特定の不確かな点：1LEのスプリッターとスポイラーで全長・全高が変わるかは出典に載っておらず未確認。6速MTのギア比は出典の列が車種で分かれておらず、SS 1LE 用とは確認できていない。リポジトリの road_camaro_zl1.spec.json は ZL1 1LE の値（全長4831mm・全高1318mm・1734kg・19インチ305/325など）のままで、SS 1LE の値には直していない。
- 写真について：PCARMARKET「50-Kilometer 2024 Chevrolet Camaro SS Coupe 1LE 6-Speed」（個人出品、2024年 2SS 1LE・6速MT、リバーサイドブルー、走行約50km、純正のまま）の写真1・5・7/75枚目。 出典は https://www.pcarmarket.com/results/2024-chevrolet-camaro-ss-1le 。出品者がスマートフォンで撮った屋外の写真で、正面と真後ろはやや近く少し高めから、真横は中ほどの高さから撮っている。ナンバーは付いていない。横の写真は車が左向き。以前の版の写真（2020年 ZL1 1LE）は置き換えた。

### Aston Martin DB11 AMR（`assets/vehicles/road_db11.spec.json`）

- 特定：DB11 AMR クーペ（V12）、2018年発表〜生産終了。リポジトリは2019年モデル左ハンドル車を指定
  - 根拠：全長・全幅・全高 4750/1950/1290mm、ホイールベース2805mmが公式値と一致。
  - 根拠：タイヤ255/40ZR20・295/35ZR20、EU車両重量1870kg、前後重量配分51%、最終減速比2.703、470kW/700Nmが一致。
- 特定の不確かな点：トレッド1665/1645mmは今回の出典に載っておらず未確認。AMRの各年式は数値が同じで区別できない。
- 写真について：前と横：Edmunds の写真ページ（メーカー提供の公式写真をまとめたもの）に載ったアストンマーティンの DB11 AMR 公式写真、ファイル名 f_oem_2・s_oem_1（横はシグネチャーエディションのライム色の差し色付き、形は同じ）。後ろ：CarGurus UK に掲載の英国の販売店 Phoenix RC limited の2018年 DB11 AMR（黒）の出品写真 3/44（スタジオ撮影）。 前と横の出典は https://www.edmunds.com/aston-martin/db11/2020/pictures 。横の写真は車が右向き。後ろは CarGurus UK のロンドン周辺の DB11 AMR 検索（https://www.cargurus.co.uk/Cars/t-Used-Aston-Martin-DB11-AMR-London-ev719250_L948721 ）から出品 158039996 を開いたもの。

### Maserati MC20（`assets/vehicles/road_mc20.spec.json`）

- 特定：MC20 クーペ（チェロ・MCPURAではない）、2021年発表の初期型。リポジトリは2022年納車車を指定
  - 根拠：全長・全幅・全高 4669/1965/1221mm、ホイールベース2700mm、トレッド1681/1649mmが一致（日本の資料は全高1224mm）。
  - 根拠：タイヤ245/35R20・305/30R20。
- 特定の不確かな点：重量1540kgはリポジトリが「公称1500kgとは別の走行状態の推定値」としている。
- 写真について：PCARMARKET 376-Mile 2022 Maserati MC20 の出品写真1・3・5（ジャッロ・ジェニオ、外装カーボンパッケージ付き）。

## 輪郭の基準に使える写真がない視点

次の視点は形の合否判定に使える写真がない。形は諸元（`spec_file` の寸法）だけで合わせ、写真は細部確認にだけ使う。


