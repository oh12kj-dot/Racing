# GT3 の参照写真一覧（5車種と、形・名前・ロゴを合わせる実車）

2026-12-21 作成。Racing の観戦用 GT3 クラスの3Dモデルを実車に合わせて作り直すときの参照写真と、その使い方の分類。機械可読版は [references-gt3.json](references-gt3.json)。ロードカー13車種の一覧は [../README-ROAD.md](../README-ROAD.md)。

## ほかのファイル

- [EXTRA-VIEWS-GT3.md](EXTRA-VIEWS-GT3.md)：斜め・高い位置・真上・細部の追加写真。形の合否判定には使わない。
- [MEASURE-GT3.md](MEASURE-GT3.md)：GT3 向けの測り方。ロードカーの [../MEASURE-ROAD.md](../MEASURE-ROAD.md) を土台に、ウイング・ディフューザー・カナード・ワイドフェンダー・リバリーとゼッケンの扱い、BoP で変わる部品、公式寸法が少ないときの縮尺を足したもの。
- [REBUILD-PROMPT-GT3.md](REBUILD-PROMPT-GT3.md)：KJPC の Claude Code に渡す作り直しのプロンプト。
- [REBUILD-PROMPT-CODEX-GT3.md](REBUILD-PROMPT-CODEX-GT3.md)：同じプロンプトの Codex 版（Design Contract を Codex が書いて KJ の確認を取る形）。

## 前提

- ゲームの GT3 は5車種（`assets/vehicles/gt3_*.spec.json`、内部の id は crest・flare・ridge・mesa・ion）。いまは架空の名前（GT Crest など）で、グリッドは24台、車種の並びは Crest・Flare・Ridge・Mesa・Ion・Ridge の繰り返し（`crates/sim-core/src/variants.rs`）。
- 2026-12-21 の KJ の指示で、名前を実車名にし、メーカーのロゴ・エンブレムがある車は付ける。表示名はロードカー（`ue/Source/RaceSpectator/RoadSportRoster.h` の DisplayNames、例：Camaro ZL1 1LE）と同じ形にする。案は各車の「表示名」。内部の id は変えない。
- Mesa は Mustang GT3 EVO（2026年から）に合わせる（2026-12-21 に KJ が決定）。初期型の写真は、EVO と違う部位（前バンパー下・ダイブプレーン・スプリッター・ディフューザー）に使わない。
- リバリーとゼッケンは今のゲームのまま。実在チームの名前・リバリー配色・スポンサーロゴは入れない（DECISIONS.md の IP Policy のうち、ここは変えない）。実車の名称やロゴは、配布するときにメーカーの許諾が要る場合がある。
- 車体は Blender のパイプライン（`tools/blender/generate.py --variant <車種>`、`gt3_*.py`）で作り、`tools/blender/check_gt3_*.py` で検査している。ロードカー（UE の C++）とは作り方が違う。
- spec の全長・全幅・全高は物理用の推定値で、公式値と違うことがある（Crest は 4,514 mm に対して公式 4,746 mm など）。spec_file は変えない。

## 分類

- **輪郭の基準に使える**（outline）：正対・真横・真後ろでゆがみが少なく、車の端が切れておらず、望遠〜標準レンズ相当、目標の仕様（世代・Evo・年）と同じ実写。形（シルエット）合わせに使ってよい。
- **細部確認だけ**（detail）：角度・レンズ・仕様の違いなどで輪郭の基準にはならない。部品の有無・配置の確認にだけ使う。形の合否判定には使わない。
- **使えない**（unusable）：CG・合成・レンダリング、ゆがみが強い、別の仕様など。形にも細部にも使わない。
- **未確保**（missing）：この視点の輪郭の基準になる写真を見つけられていない。作業する側が MEASURE-GT3.md の2節「写真を足すとき」で探して足す。見つからなければ、その視点のシルエットは今の形を残す。

集計（正面・真横・真後ろ）：輪郭の基準 6／細部確認だけ 0／使えない 0／未確保 9（5車種×3視点＝15）。追加写真 35 件（うち目視確認 14、使えないと判断した記録 3）。

GT3 の実車は、正対・真横・真後ろから撮った実写が少ない。メーカーの発表用画像にはCGや合成が多く、見た範囲で写真でないものは使わないことにした。未確保の視点は、作り直しの前に作業する側（KJPC）が [MEASURE-GT3.md](MEASURE-GT3.md) の2節に従って探す。

## 一覧

| 車種 | 目標の仕様 | 視点 | 分類 | 理由・注意 | 出典 | 写真 |
|---|---|---|---|---|---|---|
| BMW M4 GT3 EVO（旧名 GT Ridge） | BMW M4 GT3 EVO（2024年発表、2025年から） | 正面 | **輪郭の基準に使える** | BMW 公式のスタジオ写真。真正面・やや低い位置から撮っていて、スプリッターの下端まで写っている。タイヤの接地点は暗くて見えにくいので、縮尺は車体の外幅（2,040 mm）で決める。右半分はカーボンの地が見えるリバリー。 | [BMW M 公式サイト「BMW M4 GT3 EVO」](https://www.bmw-m.com/en/fastlane/motorsport/race-cars/bmw-m4-gt3-evo.html) | bmw-m4-gt3-evo-hd-03-2.jpg（1920×1080） |
| BMW M4 GT3 EVO（旧名 GT Ridge） | BMW M4 GT3 EVO（2024年発表、2025年から） | 真横 | **輪郭の基準に使える** | BMW 公式のスタジオ写真。真横・中ほどの高さから撮っていて、車全体が写っている。車は左向き。 | [BMW M 公式サイト「BMW M4 GT3 EVO」](https://www.bmw-m.com/en/fastlane/motorsport/race-cars/bmw-m4-gt3-evo.html) | bmw-m4-gt3-evo-hd-05-2.jpg（1920×1080） |
| BMW M4 GT3 EVO（旧名 GT Ridge） | BMW M4 GT3 EVO（2024年発表、2025年から） | 真後ろ | **未確保** | 公式サイトの後ろの写真（hd-08-2）は低い位置からの斜め後ろで広角なので、輪郭の基準にならない。 探す先：BMW Group PressClub「Munich (GER) 29th May 2024. BMW M4 GT3 EVO, photoshoot, studio, update, livery」（P90552056〜P90552071 のうち M4 GT3 EVO）を開いて真後ろがあるか確かめる。なければ 2025〜2026年のレースのピットやグリッドで真後ろから撮った EVO の写真（前後のライトが LCI 意匠であることを確かめる）。 | — | — |
| Porsche 911 GT3 R（992、2026年モデル。旧名 GT Flare） | Porsche 911 GT3 R（992）MY2026 | 正面 | **輪郭の基準に使える** | ポルシェ公式のスタジオ写真。真正面・やや高い位置から撮っていて、ボンネットとウイングが見える。前ライトが点いている。タイヤの接地点は見えにくいので、縮尺は前軸の車体幅 2,039 mm で決める。 | [ポルシェ ニュースルーム「Porsche customer teams can rely on optimized 911 GT3 R from 2026」](https://newsroom.porsche.com/en_PME/2025/motorsports/porsche-the-new-911-gt3-r-model-year-2026-customer-race-car-40262.html) | 画像 id 322133（記事の2枚目） |
| Porsche 911 GT3 R（992、2026年モデル。旧名 GT Flare） | Porsche 911 GT3 R（992）MY2026 | 真横 | **輪郭の基準に使える** | ポルシェ公式のスタジオ写真。真横・低めの位置から撮っていて、車全体が写っている。車は左向き。わずかに前寄りから撮っているので、前の端が少し見える。 | [ポルシェ ニュースルーム（同じ記事）](https://newsroom.porsche.com/en_PME/2025/motorsports/porsche-the-new-911-gt3-r-model-year-2026-customer-race-car-40262.html) | 画像 id 322135（記事の先頭） |
| Porsche 911 GT3 R（992、2026年モデル。旧名 GT Flare） | Porsche 911 GT3 R（992）MY2026 | 真後ろ | **未確保** | 記事の後ろの写真（id 322130・322132）は斜め後ろ。 探す先：ポルシェ ニュースルームの 2026年の IMSA・WEC・DTM の記事や、2026年のデイトナ24時間のピット・グリッドの写真で、真後ろから撮った MY26（ガーニー付きウイング）。後部は 2023〜2025年の 992 GT3 R とほぼ同じなので、2022年の 992 GT3 R の発表写真の真後ろも「ほぼ一致（違いあり）」として足してよい（違い：ウイングのガーニー。ほかに違いがないか写真で確かめる）。 | — | — |
| Mercedes-AMG GT3 EVO（旧名 GT Crest） | Mercedes-AMG GT3 EVO（2019年発表、2020年から） | 正面 | **未確保** | 公式サイトの前の画像はCGの可能性が高い。 探す先：Wikimedia Commons の「Category:Mercedes-AMG GT3 Evo」（イベント名と年が付いた実写）、motorsport.com の 2026年のデイトナ（Roar・Rolex 24）のギャラリー、ニュルブルクリンク24時間のピット・グリッドの写真。真正面から撮った GT3 EVO（2020年以降）で、初代（2016年）の顔と違うことを確かめる。 | — | — |
| Mercedes-AMG GT3 EVO（旧名 GT Crest） | Mercedes-AMG GT3 EVO（2019年発表、2020年から） | 真横 | **未確保** | 公式サイトの横の画像（a6784c00…）はCGの走行画像で、使えない。 探す先：Wikimedia Commons の同じカテゴリ、ピットレーンやパドックで真横から撮った写真。 | — | — |
| Mercedes-AMG GT3 EVO（旧名 GT Crest） | Mercedes-AMG GT3 EVO（2019年発表、2020年から） | 真後ろ | **未確保** | 公式サイトの後ろの画像（b45047eb…）はCGで、斜め後ろ。 探す先：同上。真後ろから撮った GT3 EVO。 | — | — |
| Ford Mustang GT3 EVO（旧名 GT Mesa） | Ford Mustang GT3 EVO（2026年から） | 正面 | **未確保** | EVO を真正面から撮った写真を見つけていない。 探す先：motorsport.com の 2026年のデイトナ（Roar・Rolex 24）のギャラリーの #64・#65 Ford Multimatic、#66 Gradient の Mustang GT3、フォード・レーシング（fordracing.com）の2026年の記事。前バンパーの2段のダイブプレーンで EVO だと確かめる。 | — | — |
| Ford Mustang GT3 EVO（旧名 GT Mesa） | Ford Mustang GT3 EVO（2026年から） | 真横 | **輪郭の基準に使える** | フォード公式の風洞の写真（5000×3334）。真横・中ほどの高さから、車全体のシルエットが逆光で写っている。継ぎ目や塗り分けは見えないので、外形線（屋根、前後の端、ウイング）だけに使う。風洞の台に載っていて、車高とタイヤの下端は試験の設定かもしれないので使わない。 | [Ford「An Evolutionary Step for the Mustang GT3」（2025年12月17日）](https://www.fromtheroad.ford.com/us/en/articles/2025/an-evolutionary-step-for-the-mustang-gt3) | mustang_gt3_evolution_2.jpg（記事の先頭） |
| Ford Mustang GT3 EVO（旧名 GT Mesa） | Ford Mustang GT3 EVO（2026年から） | 真後ろ | **未確保** | EVO を真後ろから撮った写真を見つけていない。 探す先：前と同じ。後部はディフューザー以外は初期型と同じとみられるので、初期型の真後ろの写真を「ほぼ一致（違いあり）」で足し、ディフューザーには使わない。 | — | — |
| Lamborghini Huracán GT3 EVO2（旧名 GT Ion） | Lamborghini Huracán GT3 EVO2（2022年発表、2023年から） | 正面 | **未確保** | 真正面の実写を見つけていない。「front」の画像はCGか合成の可能性が高い。 探す先：ランボルギーニのメディアサイト（media.lamborghini.com）の EVO2 の発表写真、2023〜2026年のレース（IMSA、GTWC、ニュルブルクリンク24時間）のピット・グリッドで真正面から撮った EVO2。 | — | — |
| Lamborghini Huracán GT3 EVO2（旧名 GT Ion） | Lamborghini Huracán GT3 EVO2（2022年発表、2023年から） | 真横 | **輪郭の基準に使える** | ランボルギーニの発表写真（evo に掲載、ピットレーン）。真横・中ほどの高さから撮っていて、車全体が写っている。車は右向き。 | [evo「Lamborghini Squadra Corse Huracán GT3 EVO2 racer revealed – pictures」（2022年4月）](https://www.evo.co.uk/lamborghini/huracan/204780/lamborghini-squadra-corse-huracan-gt3-evo2-racer-revealed-pictures) | ギャラリーの「side」（Track (7)） |
| Lamborghini Huracán GT3 EVO2（旧名 GT Ion） | Lamborghini Huracán GT3 EVO2（2022年発表、2023年から） | 真後ろ | **未確保** | 発表写真の「rear」（Studio (10)）は斜め後ろ。 探す先：前と同じ。 | — | — |

## 車種ごとの注意

### BMW M4 GT3 EVO（旧名 GT Ridge）（`assets/vehicles/gt3_ridge.spec.json`）

- 表示名（案）：BMW M4 GT3 EVO
- 目標の仕様：BMW M4 GT3 EVO（G82 ベース。2024年5月29日発表、2025年シーズンからの仕様）。旧 M4 GT3（2021年発表）と混ぜない。
- ロゴ・エンブレム（モデルに付けるもの。位置と大きさは写真から測る）：前のBMWの丸いエンブレム（ボンネット先端）（確認：公式の正面写真 hd-03-2）／後ろのBMWのエンブレムと「M4 GT3」の文字（トランク）（確認：公式のテールランプの写真 hd-04-2）
- 公式の寸法：全長 5,020 mm（スプリッターとリアウイングを含む）、全幅 2,040 mm、全高 1,308 mm（可変（車高による）。発表資料では 1,310 mm）、ホイールベース 2,917 mm。ホイール：前 12.5×18、後 13×18。
  - 出典：<https://www.bmw-m.com/en/fastlane/motorsport/race-cars/bmw-m4-gt3-evo.html>、<https://newsroom.bmwgroup.com/global/presentation-of-the-bmw-m4-gt3-evo-at-the-nurburgring-bmw-m-motorsport-makes-the-successful-model-even-better>
- 特定の根拠：
  - リポジトリの資料（docs/spectator-gt3-exterior-reference.md、docs/gt3-groundup-plan.md、docs/gt3-surface.md）が Ridge を BMW M4 GT3 EVO として作っている。
  - spec のホイールベース 2.917 m が BMW 公式の 2,917 mm と一致。
  - BMW の発表資料（2024年5月29日）による EVO の外から見える違い：LCI 意匠の前後ライト、小さい空力ミラー、前輪アーチの大きい排気口、リアウイングの調整範囲。
- 特定の不確かな点：spec の全長 5.007 m・全幅 2.05 m・全高 1.18 m は物理用の推定値で、公式（5,020／2,040／1,308 mm）と違う。spec_file は変えない。公式の全長はスプリッターとウイングを含む。車体は塗装ではなく電着塗装の上にフィルムのリバリーで、暗い部分ではカーボンの地がそのまま見える。
- 写真について：BMW M の公式サイトの写真（2024年のスタジオ撮影、Inception リバリー）。正面と真横はスタジオで正対して撮っている。真後ろの正対写真は未確保。BMW Group PressClub の同じ撮影の写真（P90552056〜P90552071 のうち M4 GT3 EVO のもの）に真後ろがあるかもしれないが、中身を見ていない。
- シリーズや BoP で変わる部品：リアウイングの角度とガーニー、ダイブプレーン、車高はシリーズと BoP で変わる。写真ごとにどの状態かを notes.md に書き、1つの状態（スタジオ写真の状態）に合わせる。

### Porsche 911 GT3 R（992、2026年モデル。旧名 GT Flare）（`assets/vehicles/gt3_flare.spec.json`）

- 表示名（案）：Porsche 911 GT3 R
- 目標の仕様：Porsche 911 GT3 R（992 世代）モデルイヤー 2026（2025年8月8日発表、2026年シーズンから）。2023〜2025年の 992 GT3 R とは前フェンダー上のルーバーなどが違う。
- ロゴ・エンブレム（モデルに付けるもの。位置と大きさは写真から測る）：前のポルシェのクレスト（ボンネット先端の中央）（確認：公式の正面写真 id 322133）／後ろの「GT3 R」の文字（後ろのパネル）（確認：公式の斜め後ろの写真 id 322130）
- 公式の寸法：全長 4,619 mm、全幅 2,039 mm（前軸で 2,039 mm、後軸で 2,050 mm）、全高 未確認、ホイールベース 2,507 mm。ホイール：前 12.5J×18・タイヤ 30/68-18、後 13.5J×18・タイヤ 31/71-18。
  - 出典：<https://newsroom.porsche.com/dam/jcr:3b5e8287-01fb-481f-9d5c-2add88364f30/250808e_Technical%20Data%20911%20GT3%20R26.pdf>
- 特定の根拠：
  - リポジトリの資料が Flare を 911 GT3 R 992 MY26 として作っている（docs/spectator-gt3-exterior-reference.md、docs/gt3-groundup-plan.md）。
  - spec のホイールベース 2.507 m がポルシェの技術資料の 2,507 mm と一致。
  - MY26 の外から見える違い（技術資料と発表記事）：前フェンダー上面のルーバー、スポイラーリップ付きの広げた前バンパー、ウイングの 4 mm ガーニー、サイドスカートの NACA 吸気口。
- 特定の不確かな点：spec の全長 4.303 m は公式の 4,619 mm より短い（物理用の推定値）。spec_file は変えない。全高は技術資料にない。2023〜2025年の車に後付けのアップデートキット（約60台）があるので、2026年以降のレース写真は、前フェンダーのルーバーがあることで MY26 仕様だと確かめる。
- 写真について：ポルシェのニュースルームの MY26 発表記事（2025年8月8日）のスタジオ写真。銀と黒の発表用リバリー。正面と真横は輪郭の基準に使える。真後ろは斜め後ろしかない。
- シリーズや BoP で変わる部品：ウイングの角度（スワンネックの支柱はシリーズ別の調整範囲がある）、車高、ライトの点灯状態。スタジオ写真の状態に合わせる。

### Mercedes-AMG GT3 EVO（旧名 GT Crest）（`assets/vehicles/gt3_crest.spec.json`）

- 表示名（案）：Mercedes-AMG GT3 EVO
- 目標の仕様：Mercedes-AMG GT3（2019年6月発表・2020年シーズンからの2代目、通称 GT3 EVO。シャシー番号 190 19 xxx 以降）。2016年の初代 GT3 と、2026年3月に発表された次の GT3（GT Black Series ベース、2027年はまだホモロゲーションされない）とは混ぜない。
- ロゴ・エンブレム（モデルに付けるもの。位置と大きさは写真から測る）：グリル中央のメルセデスのスリーポインテッドスター（確認：未確認（実写がまだない。位置は実写で確かめる））／後ろの「AMG」の文字（確認：未確認）
- 公式の寸法：全長 4,746 mm（最大値）、全幅 2,049 mm、全高 1,238 mm（最大値）、ホイールベース 未確認（メーカーの資料に見つからない。spec の 2.630 m は市販の AMG GT と同じ値）。ホイール：18インチ鍛造、タイヤ 前 325/680-18・後 325/705-18。
  - 出典：<https://customerracing.mercedes-amg.com/en/news/allnews/the-new-mercedes-amg-gt3--natural-born-leader-.html>、<https://customerracing.mercedes-amg.com/dam/acr/dokumente/2020_Mercedes-AMG_GT3-GT4_EN_neu.pdf/_jcr_content/renditions/original.1583924700165./2020_Mercedes-AMG_GT3-GT4_EN_neu.pdf#page=11>
- 特定の根拠：
  - リポジトリの資料が Crest を Mercedes-AMG GT3 EVO として作っている（docs/spectator-gt3-exterior-reference.md、docs/gt3-groundup-plan.md）。
  - docs/gt3-groundup-plan.md が引く 2020年版の寸法表が、最大 4,746×2,049×1,238 mm。メルセデスAMG カスタマーレーシングの発表記事（2019年）の値と同じ。
  - spec のエンジン（7,500 rpm、自然吸気 V8 の形のトルク）が 6.2 L V8 と合う。
- 特定の不確かな点：spec の全長 4.514 m は公式の 4,746 mm より短い（物理用の推定値）。spec_file は変えない。ホイールベースの公式値は見つけていないので、縮尺の基準に使う前に、メルセデスAMG の資料かホモロゲーションの資料で確かめる。確かめられなければ spec の 2.630 m を使い、notes.md に書く。
- 写真について：メルセデスAMG カスタマーレーシングのサイトの GT3 の画像（オレンジの車）は、見た範囲ではCGか合成で、使えない。年式と仕様が合う実写は、今回は見つけられなかった。3視点とも作業する側が足す必要がある。
- シリーズや BoP で変わる部品：リアウイングの角度・ガーニー、ダイブプレーン、車高、耐久用のライト。1つの状態に合わせて notes.md に書く。

### Ford Mustang GT3 EVO（旧名 GT Mesa）（`assets/vehicles/gt3_mesa.spec.json`）

- 表示名（案）：Ford Mustang GT3 EVO
- 目標の仕様：Ford Mustang GT3 EVO（S650 ベース。2025年11月のデイトナの IMSA 公式テストで初登場、2026年1月のデイトナ24時間でレースデビュー）。2024〜2025年の初期型とは、前バンパーの2段のダイブプレーン、スプリッター、ディフューザーが違う。
- ロゴ・エンブレム（モデルに付けるもの。位置と大きさは写真から測る）：グリルのランニングホース（ポニー）のエンブレムと「GT3」の文字（確認：2023年の発表車の写真（evo の June 23-2））
- 公式の寸法：全長 未確認、全幅 未確認、全高 未確認、ホイールベース 未確認（フォード・マルチマティックの公開資料に寸法がない。spec の 2.719 m は市販 Mustang（S650）と同じ値（docs/car-references/references-road.json の road の Mustang の根拠を参照））。ホイール：18インチ。
  - 出典：<https://www.fromtheroad.ford.com/us/en/articles/2025/an-evolutionary-step-for-the-mustang-gt3>、<https://racer.com/2025/12/17/ford-reveals-more-details-of-ford-mustang-gt3-evo>、<https://www.24h-lemans.com/en/news/ford-mustang-gt3-a-major-evolution-introduced-for-2026-60189>
- 特定の根拠：
  - リポジトリの資料（docs/spectator-gt3-grid-expansion.md）が Mesa を「Ford Mustang GT3 EVO に着想」としている。物理の値は IMSA の2026年ラグナ・セカの BoP（1,315 kg／8,250 rpm）。
  - フォードの記事（2025年12月17日）と RACER・ル・マン24時間の記事：EVO の外から見える違いは2段のダイブプレーン、スプリッターとディフューザーの改良。
- 特定の不確かな点：GT3 の公式の寸法は見つけていない。縮尺は spec のホイールベース 2.719 m で決め、全長・全幅・全高の確かめは、2枚以上の写真どうしの一致で代える（notes.md に書く）。以前の資料（docs/gt3-surface.md）は2023年の開発車と HRT #64 の写真を混ぜていたので、それは使わない。2026-12-21 に KJ が EVO（2026年）に合わせると決めた。初期型の写真は「ほぼ一致（違いあり）」で、前バンパー下・ダイブプレーン・スプリッター・ディフューザーには使わない。
- 写真について：EVO の写真は少ない。フォードの記事の風洞の写真（開発中の EVO、白い車）が真横のシルエットと斜め前に使える。2023年6月の発表写真（evo.co.uk）は初期型なので「ほぼ一致（違いあり）」。
- シリーズや BoP で変わる部品：ダイブプレーン（EVO で2段）、ウイングの角度、車高。

### Lamborghini Huracán GT3 EVO2（旧名 GT Ion）（`assets/vehicles/gt3_ion.spec.json`）

- 表示名（案）：Lamborghini Huracán GT3 EVO2
- 目標の仕様：Lamborghini Huracán GT3 EVO2（2022年4月発表、2023年シーズンから。市販の Huracán STO 由来の外形）。Huracán GT3 EVO（2019年）と、後継の Temerario GT3 とは混ぜない。
- ロゴ・エンブレム（モデルに付けるもの。位置と大きさは写真から測る）：前のランボルギーニの盾形エンブレム（ボンネット先端）（確認：高い位置からの斜め前の写真 Studio (11)）／後ろの「Lamborghini」の文字（確認：斜め後ろの写真 Studio (10)）
- 公式の寸法：全長 未確認、全幅 未確認、全高 未確認、ホイールベース 未確認（ランボルギーニの公式ページに寸法が見つからない。spec の 2.620 m は市販の Huracán と同じ値。conceptcarz の値（全長 4,567、全幅 1,933、WB 2,620、トレッド 1,668/1,624 mm）は市販車の幅が混ざっていて使えない。Wayne Taylor Racing のページの値（4,990／2,045／WB 2,700）は Temerario GT3 のものとみられ、使えない。）。ホイール：18インチ。
  - 出典：<https://www.lamborghini.com/en-en/motorsport/motorsport-models/huracan-gt3-evo2>
- 特定の根拠：
  - リポジトリの資料（docs/spectator-gt3-grid-expansion.md、docs/gt3-surface.md）が Ion を Huracán GT3 EVO2 として作っている。物理の値は IMSA の2026年ラグナ・セカの BoP（1,342 kg／8,300 rpm、自然吸気 V10）。
  - EVO2 の見分け方：屋根の吸気口から後ろへ伸びるフィン、中央の一体の前開口、上向きの2本出しの排気、STO 由来の前後フード。
- 特定の不確かな点：公式の寸法は見つけていない。縮尺は spec のホイールベース 2.620 m で決め、ほかの寸法の確かめは2枚以上の写真どうしの一致で代える（notes.md に書く）。
- 写真について：evo（2022年4月）に載ったランボルギーニの発表写真。スタジオ（Studio）とヴァレルンガのピット（Track）。緑の発表用リバリー。「front」の画像（…_1_sow3fe.jpg）はCGか合成に見えるので使わない。
- シリーズや BoP で変わる部品：リアウイングの角度、ダイブプレーン、車高、耐久用のライト。

