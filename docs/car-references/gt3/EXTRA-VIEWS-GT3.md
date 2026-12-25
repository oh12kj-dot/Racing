# GT3 の追加の参考写真（斜め・高い位置・真上・細部）

2026-12-21 作成。[references-gt3.json](references-gt3.json) の各車種の `extra_views` を表にしたもの。正面・真横・真後ろの輪郭の基準は [README-GT3.md](README-GT3.md)、測り方は [MEASURE-GT3.md](MEASURE-GT3.md)。

## 使い方の約束

- ここの写真は形（シルエット）の合否判定に使わない。合否判定は README-GT3.md の輪郭の基準（outline）の写真と、公式の寸法で行う。
- 「斜め」「高い位置から」「真上」は、カメラの位置を解いて、継ぎ目・材質の分かれ目の線の3D位置を求めることと、出来たモデルの検証に使う。
- 「細部」は、部品の中の比率と、部品の有無・数・配置の確認だけに使う。寸法（mm）を直接は測らない。
- 「ファイル名と説明のみ」の写真は、この一覧を作るときに中身を見ていない。使う前に開いて、車種・仕様（世代・Evo・年）・角度を確かめる。角度が「角度未確認」のものは、開いて種類を決めてから使う。
- 一致が「ほぼ一致（違いあり）」の写真は、違いの欄に書いたところを形に入れない。「未確認」の写真は、開いて目標の仕様と同じか確かめる（見分け方は README-GT3.md の「特定の根拠」）。
- 走行中の写真は車高・ロール・ピッチが静止時と違う。カメラ位置を解くときは、車体の点だけでなくタイヤの接地点を使わない（MEASURE-GT3.md 4.3）。
- 「使わない」の行は、使えないと判断した記録。どの用途にも使わない。
- リバリー・ゼッケン・スポンサーロゴは、どの写真からもモデルに入れない。
- 写真は著作権があるのでリポジトリに入れない。手元では local_file（target/ 以下、git 管理外）に保存する。

## 集計

| 車種 | 斜め前 | 斜め後ろ | 高い位置から | 真上 | 真横（追加） | 細部 | 角度未確認 | 使わない |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| BMW M4 GT3 EVO（旧名 GT Ridge） | 0 | 1 | 1 | 0 | 0 | 3 | 3 | 0 |
| Porsche 911 GT3 R（992、2026年モデル。旧名 GT Flare） | 1 | 2 | 0 | 0 | 0 | 1 | 2 | 0 |
| Mercedes-AMG GT3 EVO（旧名 GT Crest） | 0 | 0 | 0 | 0 | 0 | 1 | 3 | 2 |
| Ford Mustang GT3 EVO（旧名 GT Mesa） | 3 | 2 | 0 | 0 | 1 | 0 | 2 | 0 |
| Lamborghini Huracán GT3 EVO2（旧名 GT Ion） | 1 | 2 | 1 | 1 | 0 | 1 | 0 | 1 |

## BMW M4 GT3 EVO（旧名 GT Ridge）

| id | 種類 | 用途 | 車・撮影 | 一致 | 違い | 確認 | 出典 | ファイル | 注意 |
|---|---|---|---|---|---|---|---|---|---|
| ridge_x01 | 斜め後ろ（高い位置から） | pose_holdout、seam_paint_3d、top_surface | M4 GT3 EVO（2024年スタジオ撮影、Inception リバリー） | 一致 | — | 目視確認 | [BMW M 公式サイト](https://www.bmw-m.com/en/fastlane/motorsport/race-cars/bmw-m4-gt3-evo.html) | 2025/bmw-m4-gt3-evo-hd-07-2.jpg | 高い位置からの斜め後ろ。屋根・トランク・ウイングの上面と、ボンネットの排気口が見える。検証用（pose_holdout）の第一候補。 |
| ridge_x02 | 斜め後ろ | presence | M4 GT3 EVO（同じ撮影） | 一致 | — | 目視確認 | [BMW M 公式サイト](https://www.bmw-m.com/en/fastlane/motorsport/race-cars/bmw-m4-gt3-evo.html) | 2025/bmw-m4-gt3-evo-hd-08-2.jpg | 低い位置・広角の斜め後ろで、遠近が強い。カメラ位置を解く用途には使わず、部品の有無と配置だけに使う。 |
| ridge_x03 | 細部（テールランプ） | detail_ratio、presence | M4 GT3 EVO（同じ撮影） | 一致 | — | 目視確認 | [BMW M 公式サイト](https://www.bmw-m.com/en/fastlane/motorsport/race-cars/bmw-m4-gt3-evo.html) | 2025/bmw-m4-gt3-evo-hd-04-2.jpg | LCI 意匠のテールランプの寄り。ランプの中の線の本数と比率に使う。文字・ロゴはモデルに入れない。 |
| ridge_x04 | 細部（フェンダー上のルーバー） | detail_ratio、presence | M4 GT3 EVO（公式サイトのページにある写真） | 未確認 | — | ファイル名と説明のみ | [BMW M 公式サイト](https://www.bmw-m.com/en/fastlane/motorsport/race-cars/bmw-m4-gt3-evo.html) | bmw-m4-gt3-evo-hd-12.jpg | docs/gt3-surface.md が前輪のルーバーの確認に使った写真。EVO の大きい排気口かどうかを開いて確かめる。 |
| ridge_x05 | 細部（ボンネットの留め具） | detail_ratio、presence | M4 GT3 EVO（公式サイトのページにある写真） | 未確認 | — | ファイル名と説明のみ | [BMW M 公式サイト](https://www.bmw-m.com/en/fastlane/motorsport/race-cars/bmw-m4-gt3-evo.html) | bmw-m4-gt3-evo-hd-10.jpg | docs/gt3-surface.md が留め具の確認に使った写真。 |
| ridge_x06 | 角度未確認 | presence | M4 GT3 EVO（ページの先頭の写真） | 未確認 | — | ファイル名と説明のみ | [BMW M 公式サイト](https://www.bmw-m.com/en/fastlane/motorsport/race-cars/bmw-m4-gt3-evo.html) | 2025/bmw-m4-gt3-evo-hd-06-2.jpg | 角度は開いて確かめ、kind を直して使う。 |
| ridge_x07 | 角度未確認 | presence | M4 GT3 EVO | 未確認 | — | ファイル名と説明のみ | [BMW M 公式サイト](https://www.bmw-m.com/en/fastlane/motorsport/race-cars/bmw-m4-gt3-evo.html) | 2025/bmw-m4-gt3-evo-hd-14-2.jpg / 2025/bmw-m4-gt3-evo-hd-15-2.jpg / bmw-m4-gt3-evo-hd-09.jpg | 3枚。角度と中身は開いて確かめる。 |
| ridge_x08 | 角度未確認 | pose_holdout、seam_paint_3d | #96 Turner Motorsport BMW M4 GT3 EVO（2026年1月、デイトナのテスト） | 未確認 | — | ファイル名と説明のみ | [motorsport.com「2026 The Roar Before the 24 – Friday」写真ギャラリー（IMSA、2026年1月）](https://www.motorsport.com/imsa/galleries/2026-the-roar-before-the-24-friday/11218/) | 96-turner-motorsport-bmw-m4-gt.webp | ギャラリーの写真 13/41。走行中の写真なので車高・姿勢が静止時と違う。チームのリバリーはモデルに入れない。 |

## Porsche 911 GT3 R（992、2026年モデル。旧名 GT Flare）

| id | 種類 | 用途 | 車・撮影 | 一致 | 違い | 確認 | 出典 | ファイル | 注意 |
|---|---|---|---|---|---|---|---|---|---|
| flare_x01 | 斜め前 | pose_holdout、seam_paint_3d | 911 GT3 R MY26（スタジオ、発表用リバリー） | 一致 | — | 目視確認 | [ポルシェ ニュースルーム（MY26 発表記事）](https://newsroom.porsche.com/en_PME/2025/motorsports/porsche-the-new-911-gt3-r-model-year-2026-customer-race-car-40262.html) | id 322131 | 斜め前。前フェンダーのルーバー、ボンネットの開口、前バンパーのリップが見える。 |
| flare_x02 | 斜め後ろ | pose_holdout、seam_paint_3d | 911 GT3 R MY26（スタジオ） | 一致 | — | 目視確認 | [ポルシェ ニュースルーム（MY26 発表記事）](https://newsroom.porsche.com/en_PME/2025/motorsports/porsche-the-new-911-gt3-r-model-year-2026-customer-race-car-40262.html) | id 322132 | 斜め後ろ（右側）。ドア後ろの吸気口、一文字のテール、ウイングの支柱。 |
| flare_x03 | 斜め後ろ | pose_holdout、seam_paint_3d | 911 GT3 R MY26（スタジオ） | 一致 | — | 目視確認 | [ポルシェ ニュースルーム（MY26 発表記事）](https://newsroom.porsche.com/en_PME/2025/motorsports/porsche-the-new-911-gt3-r-model-year-2026-customer-race-car-40262.html) | id 322130 | 真後ろに近い斜め後ろ（左側、約20度）。真後ろの代わりにはしない。中央の2本出しの排気、ディフューザー、ウイングの翼端板が見える。 |
| flare_x04 | 細部（フェンダー上のルーバー） | detail_ratio、presence | 911 GT3 R MY26 | 一致 | — | ファイル名と説明のみ | [ポルシェ ニュースルーム（MY26 発表記事）](https://newsroom.porsche.com/en_PME/2025/motorsports/porsche-the-new-911-gt3-r-model-year-2026-customer-race-car-40262.html) | id 322129 | 記事の「前フェンダーのルーバー」の節の写真。ルーバーの枚数と比率に使う。 |
| flare_x05 | 角度未確認 | presence | 911 GT3 R MY26 の開発車（2025年、走行中） | ほぼ一致（違いあり） | 開発車。量産の MY26 と違う部品があるかもしれない。違いが確かめられない部位には使わない。 | ファイル名と説明のみ | [ポルシェ ニュースルーム（MY26 発表記事）](https://newsroom.porsche.com/en_PME/2025/motorsports/porsche-the-new-911-gt3-r-model-year-2026-customer-race-car-40262.html) | id 322139 / id 322140 | 2枚。 |
| flare_x06 | 角度未確認 | pose_holdout、seam_paint_3d | #77 AO Racing・#912 Manthey 1st Phorm の 911 GT3 R（2026年1月、デイトナのテスト） | 未確認 | — | ファイル名と説明のみ | [motorsport.com「2026 The Roar Before the 24 – Friday」写真ギャラリー（IMSA、2026年1月）](https://www.motorsport.com/imsa/galleries/2026-the-roar-before-the-24-friday/11218/) | 77-ao-racing-porsche-911-nick-.webp / 912-manthey-1st-phorm-porsche-.webp | 写真 1/41・7/41。前フェンダーのルーバーがあれば MY26 仕様。走行中なので姿勢が静止時と違う。チームのリバリーはモデルに入れない。 |

## Mercedes-AMG GT3 EVO（旧名 GT Crest）

| id | 種類 | 用途 | 車・撮影 | 一致 | 違い | 確認 | 出典 | ファイル | 注意 |
|---|---|---|---|---|---|---|---|---|---|
| crest_x01 | 角度未確認 | 使わない | AMG GT3（公式サイトの画像） | 未確認 | — | 目視確認 | [メルセデスAMG カスタマーレーシング「Mercedes-AMG GT3」](https://customerracing.mercedes-amg.com/en/mercedes-amg-gt3) | a6784c00da085869d9077429b89c52bc5c6457bd-1920x1080.jpg / b45047ebe824750aa7f066f69e8991cc1dc985b2-1440x810.jpg | 使わない。走行中のCG・合成で、車の形が実写と同じだと確かめられない。docs/gt3-surface.md はこの組を参照していた。 |
| crest_x02 | 斜め前 | 使わない | 2代目 AMG GT3（2019年の発表用画像） | 未確認 | — | 目視確認 | [ADAC 24h Nürburgring「World Premiere at the Nürburgring: the new Mercedes-AMG GT3」（2019年6月21日）](https://www.24h-rennen.de/en/world-premiere-at-the-nuerburgring-the-new-mercedes-amg-gt3/) | MercedesAMGCustomerRacing_NewMercedesAMGGT3_2019_06-scaled.jpg | 使わない。工場の背景に車を合成した発表用画像で、CGの可能性が高い。 |
| crest_x03 | 細部（ヘッドライト） | presence | AMG GT3（公式サイトのグリルとライトの画像） | 未確認 | — | ファイル名と説明のみ | [メルセデスAMG カスタマーレーシング「Mercedes-AMG GT3」](https://customerracing.mercedes-amg.com/en/mercedes-amg-gt3) | 13d76c8d3b5b51a2e5b82f6872486b7a297e27aa-1440x810.jpg / 486ff19791160a7bd6be920fdd8a1c77f110179b-1440x810.jpg | 同じ組の画像でCGの可能性が高い。開いて実写と確かめられたときだけ、部品の有無に使う。 |
| crest_x04 | 角度未確認 | pose_holdout、seam_paint_3d | #69 GetSpeed Mercedes-AMG GT3（2026年1月、デイトナのテスト） | 未確認 | — | ファイル名と説明のみ | [motorsport.com「2026 The Roar Before the 24 – Friday」写真ギャラリー（IMSA、2026年1月）](https://www.motorsport.com/imsa/galleries/2026-the-roar-before-the-24-friday/11218/) | 69-getspeed-mercedes-amg-gt3-a.webp | 写真 22/41。2026年に走っているのは2代目（EVO）のはずだが、写真で前の顔を確かめる。 |
| crest_x05 | 角度未確認 | pose_holdout、seam_paint_3d | Korthoff Preston の AMG GT3 EVO（2023年プチ・ル・マン） | 未確認 | — | ファイル名と説明のみ | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Korthoff_Preston_Motorsports's_Mercedes-AMG_GT3_Evo_during_the_2023_Petit_Le_Mans.jpg) | Korthoff Preston Motorsports's Mercedes-AMG GT3 Evo during the 2023 Petit Le Mans.jpg | 検索結果のファイル名だけ。角度は開いて確かめる。 |
| crest_x06 | 角度未確認 | pose_holdout、seam_paint_3d | AKKodis ASP #88 AMG GT3 EVO（2022年スパ） | 未確認 | — | ファイル名と説明のみ | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:AKKodisAMG88Spa2022.jpg) | AKKodisAMG88Spa2022.jpg | 検索結果のファイル名だけ。 |

## Ford Mustang GT3 EVO（旧名 GT Mesa）

| id | 種類 | 用途 | 車・撮影 | 一致 | 違い | 確認 | 出典 | ファイル | 注意 |
|---|---|---|---|---|---|---|---|---|---|
| mesa_x01 | 斜め前 | pose_holdout、seam_paint_3d | Mustang GT3 EVO の開発車（風洞、白い無塗装の車、5000×2816） | ほぼ一致（違いあり） | 開発中の車。量産の EVO とダイブプレーンの形が違う可能性がある。 | 目視確認 | [Ford「An Evolutionary Step for the Mustang GT3」](https://www.fromtheroad.ford.com/us/en/articles/2025/an-evolutionary-step-for-the-mustang-gt3) | mustang_gt3_evolution_4.jpg | 前バンパー、ボンネットの排気口、ドアの継ぎ目が無地で見える。車高は風洞の設定。 |
| mesa_x02 | 角度未確認 | presence | Mustang GT3 EVO（記事のブレーキの節の写真） | 未確認 | — | ファイル名と説明のみ | [Ford「An Evolutionary Step for the Mustang GT3」](https://www.fromtheroad.ford.com/us/en/articles/2025/an-evolutionary-step-for-the-mustang-gt3) | mustang_gt3_evolution_1.jpg | — |
| mesa_x03 | 斜め前 | pose_holdout、seam_paint_3d | Mustang GT3 の発表車（2023年6月、FP リバリー、3200×1800） | ほぼ一致（違いあり） | 初期型（EVO ではない）。前バンパー下のダイブプレーン、スプリッター、ディフューザーには使わない。2023年の発表車は2024年のレース車と細部が違う可能性もある。 | 目視確認 | [evo「Ford Mustang GT3 revealed – pictures」（2023年6月10日）](https://www.evo.co.uk/ford/mustang/205949/ford-mustang-gt3-revealed-pictures) | Ford Mustang GT3 June 23-2.jpg | 車体の継ぎ目、ライト、ボンネットの排気口、サイドシルの比率に使える。 |
| mesa_x04 | 角度未確認 | presence | Mustang GT3 の発表車（2023年6月） | ほぼ一致（違いあり） | 初期型。上と同じ。 | ファイル名と説明のみ | [evo「Ford Mustang GT3 revealed – pictures」](https://www.evo.co.uk/ford/mustang/205949/ford-mustang-gt3-revealed-pictures) | Ford Mustang GT3 June 23-3〜23-11.jpg（23-6 を除く）、live〜live-8.jpg（計16枚） | 角度は開いて確かめる。真横・真後ろに近いものがあれば、初期型と違わない部位の追加写真にする。 |
| mesa_x05 | 真横（追加） | seam_paint_3d、presence | #66 Gradient Racing の Mustang GT3 EVO（2026年1月、デイトナのテスト、走行中） | 一致 | — | 目視確認 | [motorsport.com「2026 The Roar Before the 24 – Friday」写真ギャラリー（IMSA、2026年1月）](https://www.motorsport.com/imsa/galleries/2026-the-roar-before-the-24-friday/11218/) | 66-gradient-racing-ford-mustan.webp | 写真 20/41。ほぼ真横の流し撮り（右向き）。走行中で車高が静止時と違うので、輪郭の基準にはしない。チームのリバリーはモデルに入れない。 |
| mesa_x06 | 斜め後ろ | pose_holdout、seam_paint_3d | #65 Ford Multimatic の Mustang GT3 EVO（2026年1月、デイトナのテスト、走行中、夕方の逆光） | 一致 | — | 目視確認 | [motorsport.com「2026 The Roar Before the 24 – Friday」写真ギャラリー（IMSA、2026年1月）](https://www.motorsport.com/imsa/galleries/2026-the-roar-before-the-24-friday/11218/) | 65-ford-multimatic-motorsports.webp | 写真 2/41。斜め後ろ（左側）。テールランプ、ウイング、ディフューザー。 |
| mesa_x07 | 斜め前 | seam_paint_3d、presence | 初期型 Mustang GT3 #55（2024年1月、デイトナ、静止、3200×1800） | ほぼ一致（違いあり） | 初期型。前バンパーのダイブプレーンがない。スプリッター・ディフューザーにも使わない。 | 目視確認 | [evo「Ford Mustang GT3 at Daytona – pictures」（2024年1月23日）](https://www.evo.co.uk/ford/mustang/206462/ford-mustang-gt3-at-daytona-pictures) | Ford Mustang GT3 at Daytona-3.jpg | 低い位置からの斜め前。濡れた路面の映り込みに注意。 |
| mesa_x08 | 斜め後ろ | seam_paint_3d、presence | Mustang GT3 の発表車（2023年6月、FP リバリー、走行中） | ほぼ一致（違いあり） | 初期型。ディフューザーには使わない。 | 目視確認 | [evo「Ford Mustang GT3 revealed – pictures」（2023年6月10日）](https://www.evo.co.uk/ford/mustang/205949/ford-mustang-gt3-revealed-pictures) | Ford Mustang GT3 June 23-6.jpg | 斜め後ろ（左側）。テールランプ、ウイングの支柱、サイドの排気。 |

## Lamborghini Huracán GT3 EVO2（旧名 GT Ion）

| id | 種類 | 用途 | 車・撮影 | 一致 | 違い | 確認 | 出典 | ファイル | 注意 |
|---|---|---|---|---|---|---|---|---|---|
| ion_x01 | 斜め前（高い位置から） | pose_holdout、seam_paint_3d、top_surface | Huracán GT3 EVO2（2022年の発表写真、スタジオ） | 一致 | — | 目視確認 | [evo（同じギャラリー）](https://www.evo.co.uk/lamborghini/huracan/204780/lamborghini-squadra-corse-huracan-gt3-evo2-racer-revealed-pictures) | Lamborghini-Hurac†n-GT3-EVO2---Studio-(11)_xm1hfg.jpg | 高い位置からの斜め前。ボンネットの排気口、屋根の吸気口、前開口が見える。検証用の第一候補。 |
| ion_x02 | 斜め後ろ | pose_holdout、seam_paint_3d | Huracán GT3 EVO2（スタジオ） | 一致 | — | 目視確認 | [evo（同じギャラリー）](https://www.evo.co.uk/lamborghini/huracan/204780/lamborghini-squadra-corse-huracan-gt3-evo2-racer-revealed-pictures) | Lamborghini-Hurac†n-GT3-EVO2---Studio-(10)_om2kam.jpg | 真後ろに近い斜め後ろ（左側、約25度）。後部の開口、排気、ディフューザー、ウイングの支柱。 |
| ion_x03 | 斜め前 | pose_holdout、seam_paint_3d | Huracán GT3 EVO2（スタジオ） | 一致 | — | ファイル名と説明のみ | [evo（同じギャラリー）](https://www.evo.co.uk/lamborghini/huracan/204780/lamborghini-squadra-corse-huracan-gt3-evo2-racer-revealed-pictures) | Lamborghini-Hurac†n-GT3-EVO2---Studio-(6)_bwk6zt.jpg | ギャラリーの「front quarter」。 |
| ion_x04 | 斜め後ろ | pose_holdout、seam_paint_3d | Huracán GT3 EVO2（スタジオ） | 一致 | — | ファイル名と説明のみ | [evo（同じギャラリー）](https://www.evo.co.uk/lamborghini/huracan/204780/lamborghini-squadra-corse-huracan-gt3-evo2-racer-revealed-pictures) | Lamborghini-Hurac†n-GT3-EVO2---Studio-(7)_leqze2.jpg | ギャラリーの「rear quarter」。 |
| ion_x05 | 真上 | top_surface、seam_paint_3d | Huracán GT3 EVO2（ヴァレルンガ、走行中） | 一致 | — | ファイル名と説明のみ | [evo（同じギャラリー）](https://www.evo.co.uk/lamborghini/huracan/204780/lamborghini-squadra-corse-huracan-gt3-evo2-racer-revealed-pictures) | Lamborghini-Hurac†n-GT3-EVO2---Track-(11)_volgzu.jpg | ギャラリーの「top」。真上かどうかは開いて確かめる。 |
| ion_x06 | 細部（後ろフェンダーの張り出し） | detail_ratio、presence | Huracán GT3 EVO2 | 一致 | — | ファイル名と説明のみ | [evo（同じギャラリー）](https://www.evo.co.uk/lamborghini/huracan/204780/lamborghini-squadra-corse-huracan-gt3-evo2-racer-revealed-pictures) | Lamborghini-Hurac†n-GT3-EVO2---Details-(18)_mr2z8k.jpg | ギャラリーの「rear haunch」。 |
| ion_x07 | 斜め前 | 使わない | Huracán GT3 EVO2（発表用画像） | 未確認 | — | 目視確認 | [evo（同じギャラリー）](https://www.evo.co.uk/lamborghini/huracan/204780/lamborghini-squadra-corse-huracan-gt3-evo2-racer-revealed-pictures) | Lamborghini-Hurac†n-GT3-EVO2_1_sow3fe.jpg | 使わない。走行中の画像だが背景と車の写り方がCGか合成に見える。docs/gt3-surface.md はこれを「前」として参照していた。 |

用途の記号：`pose_holdout`＝カメラ位置を解き、出来たモデルの検証（使わずに残す写真）にも使う、`seam_paint_3d`＝継ぎ目・材質の分かれ目の線の3D位置を、ほかの視点と組み合わせて求める、`top_surface`＝屋根・ボンネット・デッキの面と継ぎ目を上から確かめる、`detail_ratio`＝部品の中の比率（縦横比、本数、幅の割合）だけを測る、`presence`＝部品の有無・数・配置を確かめる。
