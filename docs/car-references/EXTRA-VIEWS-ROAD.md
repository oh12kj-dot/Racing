# 追加の参考写真（斜め・高い位置・真上・細部）

2026-12-21 作成。[references-road.json](references-road.json) の各車種の `extra_views` を表にしたもの。正面・真横・真後ろの輪郭の基準は [README-ROAD.md](README-ROAD.md)、測り方は [MEASURE-ROAD.md](MEASURE-ROAD.md)。

## 使い方の約束

- ここの写真は形（シルエット）の合否判定に使わない。合否判定は README の輪郭の基準（outline）の写真と、諸元の寸法で行う。
- 「斜め」「高い位置から」「真上」は、カメラの位置を解いて、継ぎ目・塗り分けの線の3D位置を求めることと、出来たモデルの検証に使う。
- 「細部」は、部品の中の比率（縦横比、本数、幅の割合）と、部品の有無・数・配置の確認だけに使う。寸法（mm）を直接は測らない。
- 年式・グレードの一致が「ほぼ一致（違いあり）」の写真は、違いの欄に書いたところを形に入れない。
- 「ファイル名と説明のみ」の写真は、この一覧を作るときに中身を見ていない。使う前に開いて、書いてある部位・車種か確かめる。
- 写真は著作権があるのでリポジトリに入れない。手元では local_file（target/ 以下、git管理外）に保存する。
- Edmunds の写真は、ページで同じファイル名の写真を開き、いちばん大きい版を保存する。種類（Select Type）で絞った一覧の番号で指定したものは、ページで同じ絞り込みをしてから数える。メーカーのCG（白背景の車、ファイル名に izmo を含むもの）は使わない。

## 集計

| 車種 | 斜め前 | 斜め後ろ | 高い位置から | 真上 | 細部 |
|---|---:|---:|---:|---:|---:|
| Toyota GR Supra（A90） | 2 | 2 | 0 | 0 | 3 |
| Nissan Z（RZ34） | 2 | 2 | 0 | 0 | 9 |
| Ford Mustang（S650） | 1 | 2 | 1 | 0 | 6 |
| BMW M2（G87） | 1 | 1 | 2 | 0 | 6 |
| Porsche 718 Cayman GTS 4.0（982） | 2 | 1 | 1 | 0 | 9 |
| Audi R8 Coupé V10 performance quattro（4S） | 1 | 2 | 0 | 0 | 3 |
| Nissan GT-R NISMO（R35） | 2 | 2 | 0 | 0 | 9 |
| Honda Civic Type R（FL5） | 2 | 2 | 0 | 0 | 4 |
| Toyota GR86（ZN8） | 2 | 2 | 0 | 0 | 5 |
| Chevrolet Corvette ZR1（C8） | 1 | 0 | 2 | 0 | 8 |
| Chevrolet Camaro SS 1LE（6代目） | 2 | 2 | 2 | 0 | 7 |
| Aston Martin DB11 AMR | 2 | 2 | 1 | 0 | 5 |
| Maserati MC20 | 1 | 1 | 0 | 1 | 7 |
| 合計 | 21 | 21 | 9 | 1 | 81 |

高い位置からの写真がない車種（スープラ、Z、R8、GT-R、シビック、GR86）は、屋根・ボンネットの面の形を正面・真横・真後ろと斜めの写真から求める。真上の写真は MC20 の1枚だけ。

## Toyota GR Supra（A90）

対象：米国仕様 GR Supra 3.0／3.0 Premium、8速AT、2021〜2025年モデル

| id | 種類 | 部位 | 写真の場所 | 写っている車 | 一致 | 中身の確認 | 用途 |
|---|---|---|---|---|---|---|---|
| supra_x01 | 斜め前 |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/toyota/gr-supra/2023/pictures/) ファイル名 2023_toyota_gr-supra_coupe_30-premium_fq_oem_4 | 2023年 GR Supra 3.0 Premium（米国、メーカー写真）、白、スタジオ。斜め前でいちばん良い。 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| supra_x02 | 斜め前 |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/toyota/gr-supra/2023/pictures/) ファイル名 2023_toyota_gr-supra_coupe_30-premium_fq_oem_1 | 2023年 GR Supra 3.0 Premium（米国、メーカー写真）、赤、屋外で停車 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| supra_x03 | 斜め後ろ |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/toyota/gr-supra/2023/pictures/) ファイル名 2023_toyota_gr-supra_coupe_30-premium_rq_oem_4 | 2023年 GR Supra 3.0 Premium（米国、メーカー写真）、白、スタジオ。斜め後ろでいちばん良い。 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| supra_x04 | 斜め後ろ |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/toyota/gr-supra/2023/pictures/) ファイル名 2023_toyota_gr-supra_coupe_30-premium_rq_oem_1 | 2023年 GR Supra 3.0 Premium（米国、メーカー写真）、赤、屋外で停車 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| supra_x05 | 細部 | ホイール | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/toyota/gr-supra/2023/pictures/) ファイル名 2023_toyota_gr-supra_coupe_30-premium_w_oem_1 | 2023年 GR Supra 3.0 Premium（米国、メーカー写真） | 一致 | 目視確認 | 比率・有無・数 |
| supra_x06 | 細部 | ヘッドライト | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/toyota/gr-supra/2023/pictures/) ファイル名 2023_toyota_gr-supra_coupe_30-premium_edetail_oem_1 | 2023年 GR Supra 3.0 Premium（米国、メーカー写真） | 一致 | 目視確認 | 比率・有無・数 |
| supra_x07 | 細部 | ヘッドライト | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/toyota/gr-supra/2023/pictures/) ファイル名 2023_toyota_gr-supra_coupe_30-premium_edetail_oem_2 | 2023年 GR Supra 3.0 Premium（米国、メーカー写真） | 一致 | 目視確認 | 比率・有無・数 |

## Nissan Z（RZ34）

対象：米国仕様 Z Performance、6速MT、2023〜2024年モデル

| id | 種類 | 部位 | 写真の場所 | 写っている車 | 一致 | 中身の確認 | 用途 |
|---|---|---|---|---|---|---|---|
| z_x01 | 斜め前 |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/z/2023/pictures/) ファイル名 2023_nissan_z_coupe_performance_fq_oem_4 | 2023年 Z Performance（米国、メーカー写真）、青、スタジオ。斜め前でいちばん良い。 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| z_x02 | 斜め前 |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/z/2023/pictures/) ファイル名 2023_nissan_z_coupe_performance_fq_oem_1 | 2023年 Z Performance（米国、メーカー写真）、青、屋外で停車 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| z_x03 | 斜め後ろ |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/z/2023/pictures/) ファイル名 2023_nissan_z_coupe_performance_rq_oem_2 | 2023年 Z Performance（米国、メーカー写真）、青、スタジオ。斜め後ろでいちばん良い。 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| z_x04 | 斜め後ろ |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/z/2023/pictures/) ファイル名 2023_nissan_z_coupe_performance_rq_oem_1 | 2023年 Z Performance（米国、メーカー写真）、青、夕方の屋外 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| z_x05 | 細部 | ホイール | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/z/2023/pictures/) ファイル名 2023_nissan_z_coupe_performance_w_oem_1 | 2023年 Z Performance（米国、メーカー写真）、ほぼ真横 | 一致 | 目視確認 | 比率・有無・数 |
| z_x06 | 細部 | ヘッドライト | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/z/2023/pictures/) ファイル名 2023_nissan_z_coupe_performance_edetail_oem_1 | 2023年 Z Performance（米国、メーカー写真） | 一致 | 目視確認 | 比率・有無・数 |
| z_x07 | 細部 | グリル | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/z/2023/pictures/) ファイル名 2023_nissan_z_coupe_performance_edetail_oem_2 | 2023年 Z Performance（米国、メーカー写真）（グリルとライトの寄り） | 一致 | 目視確認 | 比率・有無・数 |
| z_x08 | 細部 | グリル | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/z/2023/pictures/) ファイル名 2023_nissan_z_coupe_performance_edetail_oem_6 | 2023年 Z Performance（米国、メーカー写真）（グレーの車のグリル） | 一致 | 目視確認 | 比率・有無・数 |
| z_x09 | 細部 | テールランプ | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/z/2023/pictures/) ファイル名 2023_nissan_z_coupe_performance_edetail_oem_3 | 2023年 Z Performance（米国、メーカー写真）（赤、後ろフェンダーとテール） | 一致 | 目視確認 | 比率・有無・数 |
| z_x10 | 細部 | テールランプ | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/z/2023/pictures/) ファイル名 2023_nissan_z_coupe_performance_edetail_oem_4 | 2023年 Z Performance（米国、メーカー写真）（赤、テールの寄り） | 一致 | 目視確認 | 比率・有無・数 |
| z_x11 | 細部 | マフラー | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/z/2023/pictures/) ファイル名 2023_nissan_z_coupe_performance_edetail_oem_7 | 2023年 Z Performance（米国、メーカー写真） | 一致 | 目視確認 | 比率・有無・数 |
| z_x12 | 細部 | 屋根 | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/z/2023/pictures/) ファイル名 2023_nissan_z_coupe_performance_edetail_oem_8 | 2023年 Z Performance（米国、メーカー写真）（屋根と後ろの柱） | 一致 | 目視確認 | 比率・有無・数 |
| z_x13 | 細部 | ホイール | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/z/2023/pictures/) ファイル名 2023_nissan_z_coupe_performance_edetail_oem_9 | 2023年 Z Performance（米国、メーカー写真）（ホイールとキャリパーの寄り） | 一致 | 目視確認 | 比率・有無・数 |

## Ford Mustang（S650）

対象：米国仕様 Mustang GT ファストバック、6速MT、GTパフォーマンスパッケージ＋アクティブバルブ排気付き、2024年モデル以降

| id | 種類 | 部位 | 写真の場所 | 写っている車 | 一致 | 中身の確認 | 用途 |
|---|---|---|---|---|---|---|---|
| mustang_x01 | 斜め前 |  | [cars.com「2024 Ford Mustang Up Close」（cars.com のスタジオ撮影）](https://cars.com/articles/2024-ford-mustang-up-close-if-this-is-the-last-one-its-surely-the-best-one-456933) 外装ギャラリーの写真3/18（ford-mustang-gt-2024-01-exterior-front-angle-scaled.jpg）（[画像](https://images.cars.com/cldstatic/wp-content/uploads/ford-mustang-gt-2024-01-exterior-front-angle-scaled.jpg)） | 2024年 Mustang GT（米国、青のブレンボ・リアスポイラー付き。本文にパフォーマンスパッケージの記載なし）。斜め前でいちばん良い（スタジオ、1200×800）。 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| mustang_x02 | 斜め後ろ |  | [cars.com「2024 Ford Mustang Up Close」（cars.com のスタジオ撮影）](https://cars.com/articles/2024-ford-mustang-up-close-if-this-is-the-last-one-its-surely-the-best-one-456933) 外装ギャラリーの写真11/18（ford-mustang-gt-2024-11-exterior-rear-angle-scaled.jpg）（[画像](https://images.cars.com/cldstatic/wp-content/uploads/ford-mustang-gt-2024-11-exterior-rear-angle-scaled.jpg)） | 2024年 Mustang GT（米国、青のブレンボ・リアスポイラー付き。本文にパフォーマンスパッケージの記載なし）。斜め後ろでいちばん良い（スタジオ）。 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| mustang_x03 | 斜め前（高い位置から） |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/ford/mustang/2024/pictures) ファイル名 2024_ford_mustang_coupe_gt-premium_fq_oem_1 | 2024年 Mustang GT Premium ファストバック（米国、メーカー写真）、スタジオ、高い位置から | ほぼ一致（違いあり）：GT Premium。パフォーマンスパッケージの有無は写真の説明に書かれていない。 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D・上面 |
| mustang_x04 | 斜め後ろ |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/ford/mustang/2024/pictures) ファイル名 2024_ford_mustang_coupe_gt-premium_rq_oem_1 | 2024年 Mustang GT Premium ファストバック（米国、メーカー写真）、スタジオ | ほぼ一致（違いあり）：GT Premium。パフォーマンスパッケージの有無は不明。 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| mustang_x05 | 細部 | ボンネット | [cars.com「2024 Ford Mustang Up Close」（cars.com のスタジオ撮影）](https://cars.com/articles/2024-ford-mustang-up-close-if-this-is-the-last-one-its-surely-the-best-one-456933) 外装ギャラリーの写真4/18（ford-mustang-gt-2024-04-exterior-front-hood-scaled.jpg）（[画像](https://images.cars.com/cldstatic/wp-content/uploads/ford-mustang-gt-2024-04-exterior-front-hood-scaled.jpg)） | 2024年 Mustang GT（米国、青のブレンボ・リアスポイラー付き。本文にパフォーマンスパッケージの記載なし）（ボンネットの通気口の寄り） | 一致 | 目視確認 | 比率・有無・数 |
| mustang_x06 | 細部 | ヘッドライト | [cars.com「2024 Ford Mustang Up Close」（cars.com のスタジオ撮影）](https://cars.com/articles/2024-ford-mustang-up-close-if-this-is-the-last-one-its-surely-the-best-one-456933) 外装ギャラリーの写真9・10/18（ford-mustang-gt-2024-05/06-exterior-headlight-scaled.jpg） | 2024年 Mustang GT（米国、青のブレンボ・リアスポイラー付き。本文にパフォーマンスパッケージの記載なし） | 一致 | ファイル名と説明のみ | 比率・有無・数 |
| mustang_x07 | 細部 | グリル | [cars.com「2024 Ford Mustang Up Close」（cars.com のスタジオ撮影）](https://cars.com/articles/2024-ford-mustang-up-close-if-this-is-the-last-one-its-surely-the-best-one-456933) 外装ギャラリーの写真6/18（ford-mustang-gt-2024-08-exterior-grille-badge-scaled.jpg） | 2024年 Mustang GT（米国、青のブレンボ・リアスポイラー付き。本文にパフォーマンスパッケージの記載なし） | 一致 | ファイル名と説明のみ | 比率・有無・数 |
| mustang_x08 | 細部 | マフラー | [cars.com「2024 Ford Mustang Up Close」（cars.com のスタジオ撮影）](https://cars.com/articles/2024-ford-mustang-up-close-if-this-is-the-last-one-its-surely-the-best-one-456933) 外装ギャラリーの写真16/18（ford-mustang-gt-2024-16-exterior-taiilpipe-scaled.jpg） | 2024年 Mustang GT（米国、青のブレンボ・リアスポイラー付き。本文にパフォーマンスパッケージの記載なし） | 一致 | ファイル名と説明のみ | 比率・有無・数 |
| mustang_x09 | 細部 | ホイール | [cars.com「2024 Ford Mustang Up Close」（cars.com のスタジオ撮影）](https://cars.com/articles/2024-ford-mustang-up-close-if-this-is-the-last-one-its-surely-the-best-one-456933) 外装ギャラリーの写真17・18/18（ford-mustang-gt-2024-17/18-exterior-wheel-scaled.jpg） | 2024年 Mustang GT（米国、青のブレンボ・リアスポイラー付き。本文にパフォーマンスパッケージの記載なし） | 一致 | ファイル名と説明のみ | 比率・有無・数 |
| mustang_x10 | 細部 | テールランプ | [cars.com「2024 Ford Mustang Up Close」（cars.com のスタジオ撮影）](https://cars.com/articles/2024-ford-mustang-up-close-if-this-is-the-last-one-its-surely-the-best-one-456933) 外装ギャラリーの写真15/18（ford-mustang-gt-2024-15-exterior-rear-badge-scaled.jpg） | 2024年 Mustang GT（米国、青のブレンボ・リアスポイラー付き。本文にパフォーマンスパッケージの記載なし）（後ろのバッジ周り） | 一致 | ファイル名と説明のみ | 比率・有無・数 |

## BMW M2（G87）

対象：M2 クーペ 6速MT（後輪駆動）、2024年6月改良後（2025年モデル以降）

| id | 種類 | 部位 | 写真の場所 | 写っている車 | 一致 | 中身の確認 | 用途 |
|---|---|---|---|---|---|---|---|
| m2_x01 | 斜め前 |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/bmw/m2/2025/pictures/) ファイル名 2025_bmw_m2_coupe_base_fq_oem_2 | 2025年 M2 クーペ（BMW のメーカー写真、グレー、屋外）。斜め前でいちばん良い。 | ほぼ一致（違いあり）：写真はBMWの発表時（2023年型）と同じ撮影の可能性がある。2024年6月の改良で外形が変わったという資料は見ていない。 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| m2_x02 | 斜め前（高い位置から） |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/bmw/m2/2025/pictures/) ファイル名 2025_bmw_m2_coupe_base_fq_oem_4 | 2025年 M2 クーペ（BMW のメーカー写真、グレー、屋外）、高い位置から（ボンネットと屋根が見える） | ほぼ一致（違いあり）：写真はBMWの発表時（2023年型）と同じ撮影の可能性がある。2024年6月の改良で外形が変わったという資料は見ていない。 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D・上面 |
| m2_x03 | 斜め後ろ（高い位置から） |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/bmw/m2/2025/pictures/) ファイル名 2025_bmw_m2_coupe_base_rq_oem_1 | 2025年 M2 クーペ（BMW のメーカー写真、グレー、屋外）、高い位置から | ほぼ一致（違いあり）：写真はBMWの発表時（2023年型）と同じ撮影の可能性がある。2024年6月の改良で外形が変わったという資料は見ていない。 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D・上面 |
| m2_x04 | 斜め後ろ |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/bmw/m2/2025/pictures/) ファイル名 2025_bmw_m2_coupe_base_rq_oem_2 | 2025年 M2 クーペ（BMW のメーカー写真、グレー、屋外） | ほぼ一致（違いあり）：写真はBMWの発表時（2023年型）と同じ撮影の可能性がある。2024年6月の改良で外形が変わったという資料は見ていない。 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| m2_x05 | 細部 | ホイール | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/bmw/m2/2025/pictures/) ファイル名 2025_bmw_m2_coupe_base_w_oem_1 | 2025年 M2 クーペ（BMW のメーカー写真、グレー、屋外） | ほぼ一致（違いあり）：写真はBMWの発表時（2023年型）と同じ撮影の可能性がある。2024年6月の改良で外形が変わったという資料は見ていない。 | 目視確認 | 比率・有無・数 |
| m2_x06 | 細部 | グリル | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/bmw/m2/2025/pictures/) ファイル名 2025_bmw_m2_coupe_base_fbdg_oem_1 | 2025年 M2 クーペ（BMW のメーカー写真、グレー、屋外）（キドニーグリルの寄り） | ほぼ一致（違いあり）：写真はBMWの発表時（2023年型）と同じ撮影の可能性がある。2024年6月の改良で外形が変わったという資料は見ていない。 | 目視確認 | 比率・有無・数 |
| m2_x07 | 細部 | テールランプ | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/bmw/m2/2025/pictures/) ファイル名 2025_bmw_m2_coupe_base_rbdg_oem_1 | 2025年 M2 クーペ（BMW のメーカー写真、グレー、屋外）（テールと後ろのバッジ） | ほぼ一致（違いあり）：写真はBMWの発表時（2023年型）と同じ撮影の可能性がある。2024年6月の改良で外形が変わったという資料は見ていない。 | 目視確認 | 比率・有無・数 |
| m2_x08 | 細部 | 後ろの下端 | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/bmw/m2/2025/pictures/) ファイル名 2025_bmw_m2_coupe_base_edetail_oem_1 | 2025年 M2 クーペ（BMW のメーカー写真、グレー、屋外）（ディフューザーとマフラー） | ほぼ一致（違いあり）：写真はBMWの発表時（2023年型）と同じ撮影の可能性がある。2024年6月の改良で外形が変わったという資料は見ていない。 | 目視確認 | 比率・有無・数 |
| m2_x09 | 細部 | マフラー | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/bmw/m2/2025/pictures/) ファイル名 2025_bmw_m2_coupe_base_edetail_oem_2 | 2025年 M2 クーペ（BMW のメーカー写真、グレー、屋外） | ほぼ一致（違いあり）：写真はBMWの発表時（2023年型）と同じ撮影の可能性がある。2024年6月の改良で外形が変わったという資料は見ていない。 | 目視確認 | 比率・有無・数 |
| m2_x10 | 細部 | 屋根 | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/bmw/m2/2025/pictures/) ファイル名 2025_bmw_m2_coupe_base_edetail_oem_3 | 2025年 M2 クーペ（BMW のメーカー写真、グレー、屋外）（カーボン屋根とアンテナ） | ほぼ一致（違いあり）：写真はBMWの発表時（2023年型）と同じ撮影の可能性がある。2024年6月の改良で外形が変わったという資料は見ていない。 | 目視確認 | 比率・有無・数 |

## Porsche 718 Cayman GTS 4.0（982）

対象：米国仕様 718 Cayman GTS 4.0、6速MT、2021年モデル以降

| id | 種類 | 部位 | 写真の場所 | 写っている車 | 一致 | 中身の確認 | 用途 |
|---|---|---|---|---|---|---|---|
| 718_x01 | 斜め前 |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/porsche/718-cayman/2023/pictures/) ファイル名 2023_porsche_718-cayman_coupe_gts-40_fq_oem_1 | 718 Cayman GTS 4.0（ポルシェのメーカー写真、銀ほか）、銀、屋外で停車 | ほぼ一致（違いあり）：メーカーの撮影車は欧州仕様の可能性があり、米国仕様のサイドマーカーなどが違うことがある。 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| 718_x02 | 斜め前（高い位置から） |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/porsche/718-cayman/2023/pictures/) ファイル名 2023_porsche_718-cayman_coupe_gts-40_fq_oem_4 | 718 Cayman GTS 4.0（ポルシェのメーカー写真、銀ほか）、銀、高い位置から | ほぼ一致（違いあり）：メーカーの撮影車は欧州仕様の可能性があり、米国仕様のサイドマーカーなどが違うことがある。 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D・上面 |
| 718_x03 | 斜め前 |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/porsche/718-cayman/2023/pictures/) ファイル名 2023_porsche_718-cayman_coupe_gts-40_fq_oem_7 | 718 Cayman GTS 4.0（ポルシェのメーカー写真、銀ほか）、銀、明るい背景 | ほぼ一致（違いあり）：メーカーの撮影車は欧州仕様の可能性があり、米国仕様のサイドマーカーなどが違うことがある。 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| 718_x04 | 斜め後ろ |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/porsche/718-cayman/2023/pictures/) ファイル名 2023_porsche_718-cayman_coupe_gts-40_rq_oem_1 | 718 Cayman GTS 4.0（ポルシェのメーカー写真、銀ほか）。rq_oem_1〜4 のうち、停車して全体が写っているものを選ぶ。 | ほぼ一致（違いあり）：メーカーの撮影車は欧州仕様の可能性があり、米国仕様のサイドマーカーなどが違うことがある。 | ファイル名と説明のみ | カメラ位置・検証・継ぎ目・塗り分けの3D |
| 718_x05 | 細部 | ホイール | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/porsche/718-cayman/2023/pictures/?submodel=718%20Cayman%20GTS%204.0) 種類（Select Type）を「718 Cayman GTS 4.0」にした一覧の 24 枚目 | 718 Cayman GTS 4.0（ポルシェのメーカー写真、銀ほか）（ホイール、GTS 4.0 の文字と赤いキャリパー） | ほぼ一致（違いあり）：メーカーの撮影車は欧州仕様の可能性があり、米国仕様のサイドマーカーなどが違うことがある。 | 目視確認 | 比率・有無・数 |
| 718_x06 | 細部 | ホイール | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/porsche/718-cayman/2023/pictures/?submodel=718%20Cayman%20GTS%204.0) 種類（Select Type）を「718 Cayman GTS 4.0」にした一覧の 33 枚目 | 718 Cayman GTS 4.0（ポルシェのメーカー写真、銀ほか）（ホイールの中心とキャリパー） | ほぼ一致（違いあり）：メーカーの撮影車は欧州仕様の可能性があり、米国仕様のサイドマーカーなどが違うことがある。 | 目視確認 | 比率・有無・数 |
| 718_x07 | 細部 | ヘッドライト | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/porsche/718-cayman/2023/pictures/?submodel=718%20Cayman%20GTS%204.0) 種類（Select Type）を「718 Cayman GTS 4.0」にした一覧の 25 枚目 | 718 Cayman GTS 4.0（ポルシェのメーカー写真、銀ほか）（青の車のヘッドライト） | ほぼ一致（違いあり）：メーカーの撮影車は欧州仕様の可能性があり、米国仕様のサイドマーカーなどが違うことがある。 | 目視確認 | 比率・有無・数 |
| 718_x08 | 細部 | ヘッドライト | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/porsche/718-cayman/2023/pictures/?submodel=718%20Cayman%20GTS%204.0) 種類（Select Type）を「718 Cayman GTS 4.0」にした一覧の 34 枚目 | 718 Cayman GTS 4.0（ポルシェのメーカー写真、銀ほか）（白の車のヘッドライト） | ほぼ一致（違いあり）：メーカーの撮影車は欧州仕様の可能性があり、米国仕様のサイドマーカーなどが違うことがある。 | 目視確認 | 比率・有無・数 |
| 718_x09 | 細部 | テールランプ | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/porsche/718-cayman/2023/pictures/?submodel=718%20Cayman%20GTS%204.0) 種類（Select Type）を「718 Cayman GTS 4.0」にした一覧の 26 枚目 | 718 Cayman GTS 4.0（ポルシェのメーカー写真、銀ほか）（銀の車のテールと後ろフェンダー） | ほぼ一致（違いあり）：メーカーの撮影車は欧州仕様の可能性があり、米国仕様のサイドマーカーなどが違うことがある。 | 目視確認 | 比率・有無・数 |
| 718_x10 | 細部 | テールランプ | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/porsche/718-cayman/2023/pictures/?submodel=718%20Cayman%20GTS%204.0) 種類（Select Type）を「718 Cayman GTS 4.0」にした一覧の 36 枚目 | 718 Cayman GTS 4.0（ポルシェのメーカー写真、銀ほか）（白の車のテール） | ほぼ一致（違いあり）：メーカーの撮影車は欧州仕様の可能性があり、米国仕様のサイドマーカーなどが違うことがある。 | 目視確認 | 比率・有無・数 |
| 718_x11 | 細部 | ドアミラー | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/porsche/718-cayman/2023/pictures/?submodel=718%20Cayman%20GTS%204.0) 種類（Select Type）を「718 Cayman GTS 4.0」にした一覧の 28 枚目 | 718 Cayman GTS 4.0（ポルシェのメーカー写真、銀ほか）（銀の車のドアミラー） | ほぼ一致（違いあり）：メーカーの撮影車は欧州仕様の可能性があり、米国仕様のサイドマーカーなどが違うことがある。 | 目視確認 | 比率・有無・数 |
| 718_x12 | 細部 | 横の吸気口・排気口 | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/porsche/718-cayman/2023/pictures/?submodel=718%20Cayman%20GTS%204.0) 種類（Select Type）を「718 Cayman GTS 4.0」にした一覧の 32 枚目 | 718 Cayman GTS 4.0（ポルシェのメーカー写真、銀ほか）（ドア後ろの吸気口） | ほぼ一致（違いあり）：メーカーの撮影車は欧州仕様の可能性があり、米国仕様のサイドマーカーなどが違うことがある。 | 目視確認 | 比率・有無・数 |
| 718_x13 | 細部 | ドア周り | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/porsche/718-cayman/2023/pictures/?submodel=718%20Cayman%20GTS%204.0) 種類（Select Type）を「718 Cayman GTS 4.0」にした一覧の 31 枚目 | 718 Cayman GTS 4.0（ポルシェのメーカー写真、銀ほか）（後ろの横窓と後ろフェンダーの線） | ほぼ一致（違いあり）：メーカーの撮影車は欧州仕様の可能性があり、米国仕様のサイドマーカーなどが違うことがある。 | 目視確認 | 比率・有無・数 |

## Audi R8 Coupé V10 performance quattro（4S）

対象：日本仕様 R8 クーペ V10 performance 5.2 FSI quattro、7速Sトロニック、2019年改良後

| id | 種類 | 部位 | 写真の場所 | 写っている車 | 一致 | 中身の確認 | 用途 |
|---|---|---|---|---|---|---|---|
| r8_x01 | 斜め前 |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/audi/r8/2020/pictures) ファイル名 2020_audi_r8_coupe_performance_fq_oem_1 | 2020年 R8 V10 performance クーペ（米国、アウディのメーカー写真、赤、屋外）。斜め前でいちばん良い。 | ほぼ一致（違いあり）：米国仕様。日本仕様とは灯火類の細部が違う可能性がある。 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| r8_x02 | 斜め後ろ |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/audi/r8/2020/pictures) ファイル名 2020_audi_r8_coupe_performance_rq_oem_2 | 2020年 R8 V10 performance クーペ（米国、アウディのメーカー写真、赤、屋外）。斜め後ろでいちばん良い。 | ほぼ一致（違いあり）：米国仕様。日本仕様とは灯火類の細部が違う可能性がある。 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| r8_x03 | 斜め後ろ |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/audi/r8/2020/pictures) ファイル名 2020_audi_r8_coupe_performance_rq_oem_1 | 2020年 R8 V10 performance クーペ（米国、アウディのメーカー写真、赤、屋外） | ほぼ一致（違いあり）：米国仕様。日本仕様とは灯火類の細部が違う可能性がある。 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| r8_x04 | 細部 | ホイール | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/audi/r8/2020/pictures) ファイル名 2020_audi_r8_coupe_performance_w_oem_1 | 2020年 R8 V10 performance クーペ（米国、アウディのメーカー写真、赤、屋外） | ほぼ一致（違いあり）：米国仕様。日本仕様とは灯火類の細部が違う可能性がある。 | 目視確認 | 比率・有無・数 |
| r8_x05 | 細部 | ヘッドライト | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/audi/r8/2020/pictures) ファイル名 2020_audi_r8_coupe_performance_edetail_oem_1 | 2020年 R8 V10 performance クーペ（米国、アウディのメーカー写真、赤、屋外） | ほぼ一致（違いあり）：米国仕様。日本仕様とは灯火類の細部が違う可能性がある。 | ファイル名と説明のみ | 比率・有無・数 |
| r8_x06 | 細部 | いろいろ | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/audi/r8/2020/pictures) ファイル名 2020_audi_r8_coupe_performance_edetail_oem_2 〜 edetail_oem_8 | 2020年 R8 V10 performance クーペ（米国、アウディのメーカー写真、赤、屋外）。外装の細部7枚。何が写っているかは開いて確かめる。 | ほぼ一致（違いあり）：米国仕様。日本仕様とは灯火類の細部が違う可能性がある。 | ファイル名と説明のみ | 比率・有無・数 |

## Nissan GT-R NISMO（R35）

対象：日本仕様 GT-R NISMO（4BA-R35）、2024年モデル（2023年3月〜2024年6月）

| id | 種類 | 部位 | 写真の場所 | 写っている車 | 一致 | 中身の確認 | 用途 |
|---|---|---|---|---|---|---|---|
| gtr_x01 | 斜め前 |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/gt-r/2024/pictures/) ファイル名 2024_nissan_gt-r_coupe_nismo_fq_oem_4 | 2024年 GT-R NISMO（米国、日産のメーカー写真）、グレー、暗いスタジオ。斜め前でいちばん良い。 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| gtr_x02 | 斜め前 |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/gt-r/2024/pictures/) ファイル名 2024_nissan_gt-r_coupe_nismo_fq_oem_1 | 2024年 GT-R NISMO（米国、日産のメーカー写真）、グレー、砂漠で停車 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| gtr_x03 | 斜め後ろ |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/gt-r/2024/pictures/) ファイル名 2024_nissan_gt-r_coupe_nismo_rq_oem_5 | 2024年 GT-R NISMO（米国、日産のメーカー写真）、グレー、暗いスタジオ。斜め後ろでいちばん良い。 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| gtr_x04 | 斜め後ろ |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/gt-r/2024/pictures/) ファイル名 2024_nissan_gt-r_coupe_nismo_rq_oem_1 | 2024年 GT-R NISMO（米国、日産のメーカー写真）、グレー、砂漠で停車 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| gtr_x05 | 細部 | ホイール | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/gt-r/2024/pictures/?submodel=GT-R%20NISMO) 種類（Select Type）を「GT-R NISMO」にした一覧の 20 枚目 | 2024年 GT-R NISMO（米国、日産のメーカー写真）（ホイール） | 一致 | 目視確認 | 比率・有無・数 |
| gtr_x06 | 細部 | ヘッドライト | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/gt-r/2024/pictures/?submodel=GT-R%20NISMO) 種類（Select Type）を「GT-R NISMO」にした一覧の 21 枚目 | 2024年 GT-R NISMO（米国、日産のメーカー写真）（青の車のヘッドライトと前フェンダー） | 一致 | 目視確認 | 比率・有無・数 |
| gtr_x07 | 細部 | 横の吸気口・排気口 | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/gt-r/2024/pictures/?submodel=GT-R%20NISMO) 種類（Select Type）を「GT-R NISMO」にした一覧の 25 枚目 | 2024年 GT-R NISMO（米国、日産のメーカー写真）（前フェンダーの排気口） | 一致 | 目視確認 | 比率・有無・数 |
| gtr_x08 | 細部 | ドア周り | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/gt-r/2024/pictures/?submodel=GT-R%20NISMO) 種類（Select Type）を「GT-R NISMO」にした一覧の 24 枚目 | 2024年 GT-R NISMO（米国、日産のメーカー写真）（暗い車のドア・横の排気口） | 一致 | 目視確認 | 比率・有無・数 |
| gtr_x09 | 細部 | リアウイング | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/gt-r/2024/pictures/?submodel=GT-R%20NISMO) 種類（Select Type）を「GT-R NISMO」にした一覧の 22 枚目 | 2024年 GT-R NISMO（米国、日産のメーカー写真）（青の車のリアウイングとテール） | 一致 | 目視確認 | 比率・有無・数 |
| gtr_x10 | 細部 | テールランプ | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/gt-r/2024/pictures/?submodel=GT-R%20NISMO) 種類（Select Type）を「GT-R NISMO」にした一覧の 23 枚目 | 2024年 GT-R NISMO（米国、日産のメーカー写真）（テールの寄り） | 一致 | 目視確認 | 比率・有無・数 |
| gtr_x11 | 細部 | タイヤ | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/gt-r/2024/pictures/?submodel=GT-R%20NISMO) 種類（Select Type）を「GT-R NISMO」にした一覧の 26 枚目 | 2024年 GT-R NISMO（米国、日産のメーカー写真）（タイヤとキャリパーの寄り） | 一致 | 目視確認 | 比率・有無・数 |
| gtr_x12 | 細部 | 前の角 | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/gt-r/2024/pictures/?submodel=GT-R%20NISMO) 種類（Select Type）を「GT-R NISMO」にした一覧の 27 枚目 | 2024年 GT-R NISMO（米国、日産のメーカー写真）（前の角（スタジオ）） | 一致 | 目視確認 | 比率・有無・数 |
| gtr_x13 | 細部 | バッジ | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/nissan/gt-r/2024/pictures/?submodel=GT-R%20NISMO) 種類（Select Type）を「GT-R NISMO」にした一覧の 28 枚目 | 2024年 GT-R NISMO（米国、日産のメーカー写真）（前のバッジ） | 一致 | 目視確認 | 比率・有無・数 |

## Honda Civic Type R（FL5）

対象：日本仕様 シビック タイプR（6BA-FL5）、6速MT、2022年9月発売型

| id | 種類 | 部位 | 写真の場所 | 写っている車 | 一致 | 中身の確認 | 用途 |
|---|---|---|---|---|---|---|---|
| fl5_x01 | 斜め前 |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/honda/civic/2023/pictures/) ファイル名 2023_honda_civic_4dr-hatchback_type-r_fq_oem_1 | 2023年 Civic Type R（米国、ホンダのメーカー写真）、白。斜め前でいちばん良い。 | ほぼ一致（違いあり）：米国仕様。日本仕様とは前後のナンバー周り、サイドマーカーが違う可能性がある。 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| fl5_x02 | 斜め前 |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/honda/civic/2023/pictures/) ファイル名 2023_honda_civic_4dr-hatchback_type-r_fq_oem_3 | 2023年 Civic Type R（米国、ホンダのメーカー写真）、白、砂漠 | ほぼ一致（違いあり）：米国仕様。日本仕様とは前後のナンバー周り、サイドマーカーが違う可能性がある。 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| fl5_x03 | 斜め後ろ |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/honda/civic/2023/pictures/) ファイル名 2023_honda_civic_4dr-hatchback_type-r_rq_oem_4 | 2023年 Civic Type R（米国、ホンダのメーカー写真）、白。斜め後ろでいちばん良い。 | ほぼ一致（違いあり）：米国仕様。日本仕様とは前後のナンバー周り、サイドマーカーが違う可能性がある。 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| fl5_x04 | 斜め後ろ |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/honda/civic/2023/pictures/) ファイル名 2023_honda_civic_4dr-hatchback_type-r_rq_oem_5 | 2023年 Civic Type R（米国、ホンダのメーカー写真）、白 | ほぼ一致（違いあり）：米国仕様。日本仕様とは前後のナンバー周り、サイドマーカーが違う可能性がある。 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| fl5_x05 | 細部 | ホイール | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/honda/civic/2023/pictures/?submodel=Civic%20Type%20R) 種類（Select Type）を「Civic Type R」にした一覧の 22 枚目（青い車が白背景の写真はCGなので使わない） | 2023年 Civic Type R（米国、ホンダのメーカー写真）（赤の車のホイール） | ほぼ一致（違いあり）：米国仕様。日本仕様とは前後のナンバー周り、サイドマーカーが違う可能性がある。 | 目視確認 | 比率・有無・数 |
| fl5_x06 | 細部 | 前の角 | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/honda/civic/2023/pictures/?submodel=Civic%20Type%20R) 種類（Select Type）を「Civic Type R」にした一覧の 23 枚目（青い車が白背景の写真はCGなので使わない） | 2023年 Civic Type R（米国、ホンダのメーカー写真）（黒の車の前の角） | ほぼ一致（違いあり）：米国仕様。日本仕様とは前後のナンバー周り、サイドマーカーが違う可能性がある。 | 目視確認 | 比率・有無・数 |
| fl5_x07 | 細部 | リアウイング | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/honda/civic/2023/pictures/?submodel=Civic%20Type%20R) 種類（Select Type）を「Civic Type R」にした一覧の 24 枚目（青い車が白背景の写真はCGなので使わない） | 2023年 Civic Type R（米国、ホンダのメーカー写真）（赤の車のリアウイングとテール） | ほぼ一致（違いあり）：米国仕様。日本仕様とは前後のナンバー周り、サイドマーカーが違う可能性がある。 | 目視確認 | 比率・有無・数 |
| fl5_x08 | 細部 | マフラー | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/honda/civic/2023/pictures/?submodel=Civic%20Type%20R) 種類（Select Type）を「Civic Type R」にした一覧の 25 枚目（青い車が白背景の写真はCGなので使わない） | 2023年 Civic Type R（米国、ホンダのメーカー写真）（3本出しマフラー） | ほぼ一致（違いあり）：米国仕様。日本仕様とは前後のナンバー周り、サイドマーカーが違う可能性がある。 | 目視確認 | 比率・有無・数 |

## Toyota GR86（ZN8）

対象：日本仕様 GR86 RZ（3BA-ZN8）、6速MT、2021年10月発売型

| id | 種類 | 部位 | 写真の場所 | 写っている車 | 一致 | 中身の確認 | 用途 |
|---|---|---|---|---|---|---|---|
| gr86_x01 | 斜め前 |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/toyota/gr86/2022/pictures/) ファイル名 2022_toyota_gr-86_coupe_premium_fq_oem_1 | 2022年 GR86 Premium（米国、トヨタのメーカー写真）、赤、サーキットで停車。斜め前でいちばん良い。 | ほぼ一致（違いあり）：米国仕様 Premium（18インチは日本の RZ と同じ）。米国仕様のサイドマーカー・反射器は日本仕様と違う可能性がある。 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| gr86_x02 | 斜め前 |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/toyota/gr86/2022/pictures/) ファイル名 2022_toyota_gr-86_coupe_premium_fq_oem_3 | 2022年 GR86 Premium（米国、トヨタのメーカー写真）、白 | ほぼ一致（違いあり）：米国仕様 Premium（18インチは日本の RZ と同じ）。米国仕様のサイドマーカー・反射器は日本仕様と違う可能性がある。 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| gr86_x03 | 斜め後ろ |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/toyota/gr86/2022/pictures/) ファイル名 2022_toyota_gr-86_coupe_premium_rq_oem_1 | 2022年 GR86 Premium（米国、トヨタのメーカー写真）、赤。斜め後ろでいちばん良い。 | ほぼ一致（違いあり）：米国仕様 Premium（18インチは日本の RZ と同じ）。米国仕様のサイドマーカー・反射器は日本仕様と違う可能性がある。 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| gr86_x04 | 斜め後ろ |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/toyota/gr86/2022/pictures/) ファイル名 2022_toyota_gr-86_coupe_premium_rq_oem_3 | 2022年 GR86 Premium（米国、トヨタのメーカー写真）、赤、少し高い位置から | ほぼ一致（違いあり）：米国仕様 Premium（18インチは日本の RZ と同じ）。米国仕様のサイドマーカー・反射器は日本仕様と違う可能性がある。 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| gr86_x05 | 細部 | ヘッドライト | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/toyota/gr86/2022/pictures/) ファイル名 2022_toyota_gr-86_coupe_base_edetail_oem_1 | 2022年 GR86（米国、標準グレード、17インチ） | ほぼ一致（違いあり）：標準グレードの写真。ライトは同じ部品だが、ホイールは違うので形の確認に使わない。 | 目視確認 | 比率・有無・数 |
| gr86_x06 | 細部 | グリル | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/toyota/gr86/2022/pictures/) ファイル名 2022_toyota_gr-86_coupe_base_fbdg_oem_1 | 2022年 GR86（米国、標準グレード、17インチ） | ほぼ一致（違いあり）：標準グレードの写真。 | 目視確認 | 比率・有無・数 |
| gr86_x07 | 細部 | テールランプ | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/toyota/gr86/2022/pictures/) ファイル名 2022_toyota_gr-86_coupe_premium_rbdg_oem_1 | 2022年 GR86 Premium（米国、トヨタのメーカー写真）、白 | 一致 | 目視確認 | 比率・有無・数 |
| gr86_x08 | 細部 | テールランプ | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/toyota/gr86/2022/pictures/) ファイル名 2022_toyota_gr-86_coupe_base_rbdg_oem_1 | 2022年 GR86（米国、標準グレード、17インチ）、暗い色 | ほぼ一致（違いあり）：標準グレードの写真。 | 目視確認 | 比率・有無・数 |
| gr86_x09 | 細部 | ボンネット | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/toyota/gr86/2022/pictures/) ファイル名 2022_toyota_gr-86_coupe_base_edetail_oem_3 | 2022年 GR86（米国、標準グレード、17インチ）（ボンネットの面） | ほぼ一致（違いあり）：標準グレードの写真。 | 目視確認 | 比率・有無・数 |

## Chevrolet Corvette ZR1（C8）

対象：米国仕様 Corvette ZR1 クーペ ZTKパッケージ、2025年モデル

| id | 種類 | 部位 | 写真の場所 | 写っている車 | 一致 | 中身の確認 | 用途 |
|---|---|---|---|---|---|---|---|
| zr1_x01 | 斜め前（高い位置から） |  | [cars.com「2025 Chevrolet Corvette ZR1 Up Close」（発表会の実車をcars.comが撮影）](https://www.cars.com/articles/2025-chevrolet-corvette-zr1-up-close-if-this-is-the-end-what-a-way-to-go-485995) ファイル名 Chevrolet-Corvette-ZR1-2025-20-exterior-front-angle.jpg（[画像](http://carsdotcom.wpengine.com/wp-content/uploads/2024/07/Chevrolet-Corvette-ZR1-2025-20-exterior-front-angle.jpg)） | 2025年 Corvette ZR1 クーペ、ZTK（黄、高いウイングとカーボン部品付き）、高い位置から（ボンネットと屋根が見える、約8000px）。斜め前でいちばん良い。 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D・上面 |
| zr1_x02 | 斜め後ろ（高い位置から） |  | [cars.com「2025 Chevrolet Corvette ZR1 Up Close」（発表会の実車をcars.comが撮影）](https://www.cars.com/articles/2025-chevrolet-corvette-zr1-up-close-if-this-is-the-end-what-a-way-to-go-485995) ファイル名 Chevrolet-Corvette-ZR1-2025-36-exterior-rear-angle.jpg（[画像](http://carsdotcom.wpengine.com/wp-content/uploads/2024/07/Chevrolet-Corvette-ZR1-2025-36-exterior-rear-angle.jpg)） | 2025年 Corvette ZR1 クーペ、ZTK（黄、高いウイングとカーボン部品付き）、高い位置から車全体。斜め後ろでいちばん良い。 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D・上面 |
| zr1_x03 | 細部 | リアウイング | [cars.com「2025 Chevrolet Corvette ZR1 Up Close」（発表会の実車をcars.comが撮影）](https://www.cars.com/articles/2025-chevrolet-corvette-zr1-up-close-if-this-is-the-end-what-a-way-to-go-485995) ファイル名 Chevrolet-Corvette-ZR1-2025-33-exterior-rear-angle.jpg（[画像](http://carsdotcom.wpengine.com/wp-content/uploads/2024/07/Chevrolet-Corvette-ZR1-2025-33-exterior-rear-angle.jpg)） | 2025年 Corvette ZR1 クーペ、ZTK（黄、高いウイングとカーボン部品付き）（後ろ半分の寄り、ウイング・テール・ディフューザー） | 一致 | 目視確認 | 比率・有無・数 |
| zr1_x04 | 斜め前 |  | [cars.com「2025 Chevrolet Corvette ZR1 Up Close」（発表会の実車をcars.comが撮影）](https://www.cars.com/articles/2025-chevrolet-corvette-zr1-up-close-if-this-is-the-end-what-a-way-to-go-485995) ファイル名 Chevrolet-Corvette-ZR1-2025-29-exterior-front-angle.jpg（[画像](http://carsdotcom.wpengine.com/wp-content/uploads/2024/07/Chevrolet-Corvette-ZR1-2025-29-exterior-front-angle.jpg)） | 2025年 Corvette ZR1 クーペ、ZTK（黄、高いウイングとカーボン部品付き） | 一致 | ファイル名と説明のみ | カメラ位置・検証・継ぎ目・塗り分けの3D |
| zr1_x05 | 細部 | ボンネット | [cars.com「2025 Chevrolet Corvette ZR1 Up Close」（発表会の実車をcars.comが撮影）](https://www.cars.com/articles/2025-chevrolet-corvette-zr1-up-close-if-this-is-the-end-what-a-way-to-go-485995) ファイル名 Chevrolet-Corvette-ZR1-2025-26-exterior-hood.jpg（[画像](http://carsdotcom.wpengine.com/wp-content/uploads/2024/07/Chevrolet-Corvette-ZR1-2025-26-exterior-hood.jpg)） | 2025年 Corvette ZR1 クーペ、ZTK（黄、高いウイングとカーボン部品付き） | 一致 | ファイル名と説明のみ | 比率・有無・数 |
| zr1_x06 | 細部 | 前の角 | [cars.com「2025 Chevrolet Corvette ZR1 Up Close」（発表会の実車をcars.comが撮影）](https://www.cars.com/articles/2025-chevrolet-corvette-zr1-up-close-if-this-is-the-end-what-a-way-to-go-485995) ファイル名 Chevrolet-Corvette-ZR1-2025-31-exterior-front-detail.jpg（[画像](http://carsdotcom.wpengine.com/wp-content/uploads/2024/07/Chevrolet-Corvette-ZR1-2025-31-exterior-front-detail.jpg)） | 2025年 Corvette ZR1 クーペ、ZTK（黄、高いウイングとカーボン部品付き） | 一致 | ファイル名と説明のみ | 比率・有無・数 |
| zr1_x07 | 細部 | 横の吸気口・排気口 | [cars.com「2025 Chevrolet Corvette ZR1 Up Close」（発表会の実車をcars.comが撮影）](https://www.cars.com/articles/2025-chevrolet-corvette-zr1-up-close-if-this-is-the-end-what-a-way-to-go-485995) ファイル名 Chevrolet-Corvette-ZR1-2025-24-exterior-door-detail.jpg（[画像](http://carsdotcom.wpengine.com/wp-content/uploads/2024/07/Chevrolet-Corvette-ZR1-2025-24-exterior-door-detail.jpg)） | 2025年 Corvette ZR1 クーペ、ZTK（黄、高いウイングとカーボン部品付き） | 一致 | ファイル名と説明のみ | 比率・有無・数 |
| zr1_x08 | 細部 | リアウイング | [cars.com「2025 Chevrolet Corvette ZR1 Up Close」（発表会の実車をcars.comが撮影）](https://www.cars.com/articles/2025-chevrolet-corvette-zr1-up-close-if-this-is-the-end-what-a-way-to-go-485995) ファイル名 Chevrolet-Corvette-ZR1-2025-32-exterior-spoiler.jpg（[画像](http://carsdotcom.wpengine.com/wp-content/uploads/2024/07/Chevrolet-Corvette-ZR1-2025-32-exterior-spoiler.jpg)） | 2025年 Corvette ZR1 クーペ、ZTK（黄、高いウイングとカーボン部品付き） | 一致 | ファイル名と説明のみ | 比率・有無・数 |
| zr1_x09 | 細部 | 後ろの下端 | [cars.com「2025 Chevrolet Corvette ZR1 Up Close」（発表会の実車をcars.comが撮影）](https://www.cars.com/articles/2025-chevrolet-corvette-zr1-up-close-if-this-is-the-end-what-a-way-to-go-485995) ファイル名 Chevrolet-Corvette-ZR1-2025-25-exterior-rear-detail.jpg（[画像](http://carsdotcom.wpengine.com/wp-content/uploads/2024/07/Chevrolet-Corvette-ZR1-2025-25-exterior-rear-detail.jpg)） | 2025年 Corvette ZR1 クーペ、ZTK（黄、高いウイングとカーボン部品付き） | 一致 | ファイル名と説明のみ | 比率・有無・数 |
| zr1_x10 | 細部 | ホイール | [cars.com「2025 Chevrolet Corvette ZR1 Up Close」（発表会の実車をcars.comが撮影）](https://www.cars.com/articles/2025-chevrolet-corvette-zr1-up-close-if-this-is-the-end-what-a-way-to-go-485995) ファイル名 Chevrolet-Corvette-ZR1-2025-27-exterior-tire.jpg（[画像](http://carsdotcom.wpengine.com/wp-content/uploads/2024/07/Chevrolet-Corvette-ZR1-2025-27-exterior-tire.jpg)） | 2025年 Corvette ZR1 クーペ、ZTK（黄、高いウイングとカーボン部品付き） | 一致 | ファイル名と説明のみ | 比率・有無・数 |
| zr1_x11 | 細部 | キャリパー | [cars.com「2025 Chevrolet Corvette ZR1 Up Close」（発表会の実車をcars.comが撮影）](https://www.cars.com/articles/2025-chevrolet-corvette-zr1-up-close-if-this-is-the-end-what-a-way-to-go-485995) ファイル名 Chevrolet-Corvette-ZR1-2025-15-exterior-brakes.jpg（[画像](http://carsdotcom.wpengine.com/wp-content/uploads/2024/07/Chevrolet-Corvette-ZR1-2025-15-exterior-brakes.jpg)） | 2025年 Corvette ZR1 クーペ、ZTK（黄、高いウイングとカーボン部品付き） | 一致 | ファイル名と説明のみ | 比率・有無・数 |

## Chevrolet Camaro SS 1LE（6代目）

対象：米国仕様 Camaro 2SS クーペ 1LE パッケージ、6速MT、2024年モデル（2020年改良後の顔）

| id | 種類 | 部位 | 写真の場所 | 写っている車 | 一致 | 中身の確認 | 用途 |
|---|---|---|---|---|---|---|---|
| camaro_x01 | 斜め前 |  | [PCARMARKET「50-Kilometer 2024 Chevrolet Camaro SS Coupe 1LE 6-Speed」（個人出品、スマホ撮影、雪の屋外）](https://www.pcarmarket.com/results/2024-chevrolet-camaro-ss-1le) 写真 3/75（ギャラリーの一覧表示で番号を確認）（[画像](https://assets.basta.app/accounts/005fe31d-e133-4f0b-ac58-2c2cd5f3301c/images/88bd77d7-7fcb-4e61-9aca-528e6e41b309?width=1000&quality=75&format=webp)） | 2024年 Camaro SS クーペ 1LE、6速MT（リバーサイドブルー、純正のまま、輪郭の基準と同じ車）、左斜め前 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| camaro_x02 | 斜め前 |  | [PCARMARKET「50-Kilometer 2024 Chevrolet Camaro SS Coupe 1LE 6-Speed」（個人出品、スマホ撮影、雪の屋外）](https://www.pcarmarket.com/results/2024-chevrolet-camaro-ss-1le) 写真 12/75（ギャラリーの一覧表示で番号を確認）（[画像](https://assets.basta.app/accounts/005fe31d-e133-4f0b-ac58-2c2cd5f3301c/images/96618222-6a4c-400b-b7df-ef94c41d7dd6?width=1000&quality=75&format=webp)） | 2024年 Camaro SS クーペ 1LE、6速MT（リバーサイドブルー、純正のまま、輪郭の基準と同じ車）、右斜め前 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| camaro_x03 | 斜め前（高い位置から） |  | [PCARMARKET「50-Kilometer 2024 Chevrolet Camaro SS Coupe 1LE 6-Speed」（個人出品、スマホ撮影、雪の屋外）](https://www.pcarmarket.com/results/2024-chevrolet-camaro-ss-1le) 写真 16/75（ギャラリーの一覧表示で番号を確認）（[画像](https://assets.basta.app/accounts/005fe31d-e133-4f0b-ac58-2c2cd5f3301c/images/96710861-3d16-403a-b536-d19daba2fb8c?width=1000&quality=75&format=webp)） | 2024年 Camaro SS クーペ 1LE、6速MT（リバーサイドブルー、純正のまま、輪郭の基準と同じ車）、右斜め前を高い位置から（ボンネットが見える）。高い位置からの写真でいちばん良い。 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D・上面 |
| camaro_x04 | 斜め後ろ |  | [PCARMARKET「50-Kilometer 2024 Chevrolet Camaro SS Coupe 1LE 6-Speed」（個人出品、スマホ撮影、雪の屋外）](https://www.pcarmarket.com/results/2024-chevrolet-camaro-ss-1le) 写真 6/75（ギャラリーの一覧表示で番号を確認）（[画像](https://assets.basta.app/accounts/005fe31d-e133-4f0b-ac58-2c2cd5f3301c/images/70589333-dd57-4220-ae2d-68558f66f196?width=1000&quality=75&format=webp)） | 2024年 Camaro SS クーペ 1LE、6速MT（リバーサイドブルー、純正のまま、輪郭の基準と同じ車）、左斜め後ろ | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| camaro_x05 | 斜め後ろ |  | [PCARMARKET「50-Kilometer 2024 Chevrolet Camaro SS Coupe 1LE 6-Speed」（個人出品、スマホ撮影、雪の屋外）](https://www.pcarmarket.com/results/2024-chevrolet-camaro-ss-1le) 写真 8/75（ギャラリーの一覧表示で番号を確認）（[画像](https://assets.basta.app/accounts/005fe31d-e133-4f0b-ac58-2c2cd5f3301c/images/7a95ceb5-8161-4a71-905d-9583bd00dcea?width=1000&quality=75&format=webp)） | 2024年 Camaro SS クーペ 1LE、6速MT（リバーサイドブルー、純正のまま、輪郭の基準と同じ車）、右斜め後ろ（少し高い） | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| camaro_x06 | 斜め後ろ（高い位置から） |  | [PCARMARKET「50-Kilometer 2024 Chevrolet Camaro SS Coupe 1LE 6-Speed」（個人出品、スマホ撮影、雪の屋外）](https://www.pcarmarket.com/results/2024-chevrolet-camaro-ss-1le) 写真 17/75（ギャラリーの一覧表示で番号を確認）（[画像](https://assets.basta.app/accounts/005fe31d-e133-4f0b-ac58-2c2cd5f3301c/images/5f0cf3ac-cadf-4223-beb0-1cde8e83aeb6?width=1000&quality=75&format=webp)） | 2024年 Camaro SS クーペ 1LE、6速MT（リバーサイドブルー、純正のまま、輪郭の基準と同じ車）、左斜め後ろを高い位置から | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D・上面 |
| camaro_x07 | 細部 | ホイール | [PCARMARKET「50-Kilometer 2024 Chevrolet Camaro SS Coupe 1LE 6-Speed」（個人出品、スマホ撮影、雪の屋外）](https://www.pcarmarket.com/results/2024-chevrolet-camaro-ss-1le) 写真 22/75（ギャラリーの一覧表示で番号を確認）（[画像](https://assets.basta.app/accounts/005fe31d-e133-4f0b-ac58-2c2cd5f3301c/images/7ba24b9b-b8ff-4f6d-9504-3157485a26e6?width=1000&quality=75&format=webp)） | 2024年 Camaro SS クーペ 1LE、6速MT（リバーサイドブルー、純正のまま、輪郭の基準と同じ車）（20インチ鍛造ホイール、ほぼ真横） | 一致 | 目視確認 | 比率・有無・数 |
| camaro_x08 | 細部 | キャリパー | [PCARMARKET「50-Kilometer 2024 Chevrolet Camaro SS Coupe 1LE 6-Speed」（個人出品、スマホ撮影、雪の屋外）](https://www.pcarmarket.com/results/2024-chevrolet-camaro-ss-1le) 写真 23/75（ギャラリーの一覧表示で番号を確認）（[画像](https://assets.basta.app/accounts/005fe31d-e133-4f0b-ac58-2c2cd5f3301c/images/dae48b84-0934-4e6a-8ac6-90ff8419f304?width=1000&quality=75&format=webp)） | 2024年 Camaro SS クーペ 1LE、6速MT（リバーサイドブルー、純正のまま、輪郭の基準と同じ車）（ブレンボのキャリパー） | 一致 | 目視確認 | 比率・有無・数 |
| camaro_x09 | 細部 | タイヤ | [PCARMARKET「50-Kilometer 2024 Chevrolet Camaro SS Coupe 1LE 6-Speed」（個人出品、スマホ撮影、雪の屋外）](https://www.pcarmarket.com/results/2024-chevrolet-camaro-ss-1le) 写真 24/75（ギャラリーの一覧表示で番号を確認）（[画像](https://assets.basta.app/accounts/005fe31d-e133-4f0b-ac58-2c2cd5f3301c/images/1a334556-b0bf-400f-96f8-85f1d86a80be?width=1000&quality=75&format=webp)） | 2024年 Camaro SS クーペ 1LE、6速MT（リバーサイドブルー、純正のまま、輪郭の基準と同じ車）（前タイヤの側面 285/30ZR20） | 一致 | 目視確認 | 比率・有無・数 |
| camaro_x10 | 細部 | タイヤ | [PCARMARKET「50-Kilometer 2024 Chevrolet Camaro SS Coupe 1LE 6-Speed」（個人出品、スマホ撮影、雪の屋外）](https://www.pcarmarket.com/results/2024-chevrolet-camaro-ss-1le) 写真 27/75（ギャラリーの一覧表示で番号を確認）（[画像](https://assets.basta.app/accounts/005fe31d-e133-4f0b-ac58-2c2cd5f3301c/images/3dadc73e-fa22-4ea1-b161-06871e9c9065?width=1000&quality=75&format=webp)） | 2024年 Camaro SS クーペ 1LE、6速MT（リバーサイドブルー、純正のまま、輪郭の基準と同じ車）（後ろタイヤの側面） | 一致 | 目視確認 | 比率・有無・数 |
| camaro_x11 | 細部 | 前の角 | [PCARMARKET「50-Kilometer 2024 Chevrolet Camaro SS Coupe 1LE 6-Speed」（個人出品、スマホ撮影、雪の屋外）](https://www.pcarmarket.com/results/2024-chevrolet-camaro-ss-1le) 写真 28/75（ギャラリーの一覧表示で番号を確認）（[画像](https://assets.basta.app/accounts/005fe31d-e133-4f0b-ac58-2c2cd5f3301c/images/de0bc850-88bd-4a05-af91-b994c65e9dbc?width=1000&quality=75&format=webp)） | 2024年 Camaro SS クーペ 1LE、6速MT（リバーサイドブルー、純正のまま、輪郭の基準と同じ車）（前バンパーの角・スプリッター・ライトの端） | 一致 | 目視確認 | 比率・有無・数 |
| camaro_x12 | 細部 | 前の角 | [PCARMARKET「50-Kilometer 2024 Chevrolet Camaro SS Coupe 1LE 6-Speed」（個人出品、スマホ撮影、雪の屋外）](https://www.pcarmarket.com/results/2024-chevrolet-camaro-ss-1le) 写真 31/75（ギャラリーの一覧表示で番号を確認）（[画像](https://assets.basta.app/accounts/005fe31d-e133-4f0b-ac58-2c2cd5f3301c/images/fc96e79d-e361-4079-853e-552dfcb9a204?width=1000&quality=75&format=webp)） | 2024年 Camaro SS クーペ 1LE、6速MT（リバーサイドブルー、純正のまま、輪郭の基準と同じ車）（前の角とスプリッター） | 一致 | 目視確認 | 比率・有無・数 |
| camaro_x13 | 細部 | テールランプ | [PCARMARKET「50-Kilometer 2024 Chevrolet Camaro SS Coupe 1LE 6-Speed」（個人出品、スマホ撮影、雪の屋外）](https://www.pcarmarket.com/results/2024-chevrolet-camaro-ss-1le) 写真 33/75（ギャラリーの一覧表示で番号を確認）（[画像](https://assets.basta.app/accounts/005fe31d-e133-4f0b-ac58-2c2cd5f3301c/images/7f1087f2-8e36-4c64-96c3-9e8ed6cb918e?width=1000&quality=75&format=webp)） | 2024年 Camaro SS クーペ 1LE、6速MT（リバーサイドブルー、純正のまま、輪郭の基準と同じ車）（テールと後ろの角） | 一致 | 目視確認 | 比率・有無・数 |

## Aston Martin DB11 AMR

対象：DB11 AMR クーペ（V12）、2018年発表〜生産終了。リポジトリは2019年モデル左ハンドル車を指定

| id | 種類 | 部位 | 写真の場所 | 写っている車 | 一致 | 中身の確認 | 用途 |
|---|---|---|---|---|---|---|---|
| db11_x01 | 斜め前 |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/aston-martin/db11/2020/pictures) ファイル名 2019_aston-martin_db11_coupe_amr_fq_oem_1 | DB11 AMR クーペ（アストンマーティンのメーカー写真、ファイル名は2019年）、グレーにライムの差し色、屋外の道。屋外の走行シーンに近いので、写真がぶれていないか確かめる。 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| db11_x02 | 斜め前 |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/aston-martin/db11/2020/pictures) ファイル名 2019_aston-martin_db11_coupe_amr_fq_oem_2 | DB11 AMR クーペ（アストンマーティンのメーカー写真、ファイル名は2019年）、暗い色、屋外の道 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| db11_x03 | 斜め後ろ |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/aston-martin/db11/2020/pictures) ファイル名 2019_aston-martin_db11_coupe_amr_rq_oem_3 | DB11 AMR クーペ（アストンマーティンのメーカー写真、ファイル名は2019年）、グレー、屋外の道 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| db11_x04 | 斜め後ろ |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/aston-martin/db11/2020/pictures) ファイル名 2019_aston-martin_db11_coupe_amr_rq_oem_2 | DB11 AMR クーペ（アストンマーティンのメーカー写真、ファイル名は2019年）、暗い色 | 一致 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| db11_x05 | 斜め後ろ（高い位置から） |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/aston-martin/db11/2020/pictures) ファイル名 2019_aston-martin_db11_coupe_v8_rq_oem_1 | DB11 V8 クーペ（白、ほぼ真上に近い高さから） | ほぼ一致（違いあり）：V8 で AMR ではない。車体の板金は同じだが、グリル・前の下端・サイドシル・飾りの色が違う。屋根・ボンネット・トランクの面と継ぎ目の確認だけに使う。 | 目視確認 | 上面 |
| db11_x06 | 細部 | ホイール | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/aston-martin/db11/2020/pictures) ファイル名 2019_aston-martin_db11_coupe_amr_w_oem_1 | DB11 AMR クーペ（アストンマーティンのメーカー写真、ファイル名は2019年） | 一致 | 目視確認 | 比率・有無・数 |
| db11_x07 | 細部 | ホイール | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/aston-martin/db11/2020/pictures) ファイル名 2019_aston-martin_db11_coupe_amr_w_oem_2 | DB11 AMR クーペ（アストンマーティンのメーカー写真、ファイル名は2019年） | 一致 | ファイル名と説明のみ | 比率・有無・数 |
| db11_x08 | 細部 | いろいろ | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/aston-martin/db11/2020/pictures) ファイル名 2019_aston-martin_db11_coupe_amr_edetail_oem_1 | DB11 AMR クーペ（アストンマーティンのメーカー写真、ファイル名は2019年） | 一致 | ファイル名と説明のみ | 比率・有無・数 |
| db11_x09 | 細部 | いろいろ | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/aston-martin/db11/2020/pictures) ファイル名 2019_aston-martin_db11_coupe_amr_edetail_oem_2 | DB11 AMR クーペ（アストンマーティンのメーカー写真、ファイル名は2019年） | 一致 | ファイル名と説明のみ | 比率・有無・数 |
| db11_x10 | 細部 | グリル | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/aston-martin/db11/2020/pictures) ファイル名 2019_aston-martin_db11_coupe_amr_fbdg_oem_1 | DB11 AMR クーペ（アストンマーティンのメーカー写真、ファイル名は2019年）（前のバッジとグリル） | 一致 | ファイル名と説明のみ | 比率・有無・数 |

## Maserati MC20

対象：MC20 クーペ（チェロ・MCPURAではない）、2021年発表の初期型。リポジトリは2022年納車車を指定

| id | 種類 | 部位 | 写真の場所 | 写っている車 | 一致 | 中身の確認 | 用途 |
|---|---|---|---|---|---|---|---|
| mc20_x01 | 斜め前 |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/maserati/mc20/2022/pictures/) ファイル名 2022_maserati_mc20_coupe_base_fq_oem_1 | 2022年 MC20 クーペ（マセラティのメーカー画像、白、スタジオ）。斜め前でいちばん良い。 | ほぼ一致（違いあり）：メーカーの発表用画像で、写真かCGかは確かめていない。 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| mc20_x02 | 斜め後ろ |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/maserati/mc20/2022/pictures/) ファイル名 2022_maserati_mc20_coupe_base_rq_oem_2 | 2022年 MC20 クーペ（マセラティのメーカー画像、白、スタジオ）。斜め後ろでいちばん良い。 | ほぼ一致（違いあり）：メーカーの発表用画像で、写真かCGかは確かめていない。 | 目視確認 | カメラ位置・検証・継ぎ目・塗り分けの3D |
| mc20_x03 | 真上 |  | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/maserati/mc20/2022/pictures/) ファイル名 2022_maserati_mc20_coupe_base_edetail_oem_3 | 2022年 MC20 クーペ（マセラティのメーカー画像、白、スタジオ）、真上から。13車種で唯一の真上からの画像。 | ほぼ一致（違いあり）：メーカーの発表用画像で、写真かCGかは確かめていない。真上の画像はこれだけ。 | 目視確認 | 上面・継ぎ目・塗り分けの3D |
| mc20_x04 | 細部 | ヘッドライト | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/maserati/mc20/2022/pictures/) ファイル名 2022_maserati_mc20_coupe_base_edetail_oem_1 | 2022年 MC20 クーペ（マセラティのメーカー画像、白、スタジオ） | ほぼ一致（違いあり）：メーカーの発表用画像で、写真かCGかは確かめていない。 | 目視確認 | 比率・有無・数 |
| mc20_x05 | 細部 | テールランプ | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/maserati/mc20/2022/pictures/) ファイル名 2022_maserati_mc20_coupe_base_edetail_oem_6 | 2022年 MC20 クーペ（マセラティのメーカー画像、白、スタジオ） | ほぼ一致（違いあり）：メーカーの発表用画像で、写真かCGかは確かめていない。 | 目視確認 | 比率・有無・数 |
| mc20_x06 | 細部 | ホイール | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/maserati/mc20/2022/pictures/) ファイル名 2022_maserati_mc20_coupe_base_edetail_oem_4 | 2022年 MC20 クーペ（マセラティのメーカー画像、白、スタジオ）（ホイールとキャリパー） | ほぼ一致（違いあり）：メーカーの発表用画像で、写真かCGかは確かめていない。 | 目視確認 | 比率・有無・数 |
| mc20_x07 | 細部 | 横の吸気口・排気口 | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/maserati/mc20/2022/pictures/) ファイル名 2022_maserati_mc20_coupe_base_edetail_oem_9 | 2022年 MC20 クーペ（マセラティのメーカー画像、白、スタジオ）（ドア後ろの吸気口） | ほぼ一致（違いあり）：メーカーの発表用画像で、写真かCGかは確かめていない。 | 目視確認 | 比率・有無・数 |
| mc20_x08 | 細部 | 横の吸気口・排気口 | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/maserati/mc20/2022/pictures/) ファイル名 2022_maserati_mc20_coupe_base_edetail_oem_11 | 2022年 MC20 クーペ（マセラティのメーカー画像、白、スタジオ） | ほぼ一致（違いあり）：メーカーの発表用画像で、写真かCGかは確かめていない。 | 目視確認 | 比率・有無・数 |
| mc20_x09 | 細部 | ドア周り | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/maserati/mc20/2022/pictures/) ファイル名 2022_maserati_mc20_coupe_base_edetail_oem_8 | 2022年 MC20 クーペ（マセラティのメーカー画像、白、スタジオ）（ドアの横のバッジ周り） | ほぼ一致（違いあり）：メーカーの発表用画像で、写真かCGかは確かめていない。 | 目視確認 | 比率・有無・数 |
| mc20_x10 | 細部 | ボンネット | [Edmunds の写真ページ（メーカー提供の写真をまとめたもの）](https://www.edmunds.com/maserati/mc20/2022/pictures/) ファイル名 2022_maserati_mc20_coupe_base_edetail_oem_12 | 2022年 MC20 クーペ（マセラティのメーカー画像、白、スタジオ）（ボンネットの通気口、青い照明） | ほぼ一致（違いあり）：メーカーの発表用画像で、写真かCGかは確かめていない。 | 目視確認 | 比率・有無・数 |
