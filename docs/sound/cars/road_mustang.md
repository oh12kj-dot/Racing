# Ford Mustang GT S650

対象は `road_mustang`（Road Sport family 2）。実車の基準は2024年型 Mustang GT Fastback・純正 Coyote Gen IV。spec の6段は米国の MT82-D4 に近い。変速過渡を評価する際は手動と10速 AT、排気は可変バルブ付きと標準仕様を記録して分ける。

| 項目 | 確認結果 |
|---|---|
| エンジン | Ford の2024年資料で 5,038 cc、自然吸気 V8、デュアルエアボックスとスロットル。Ford の同世代2026年資料に90° V8 と明記。Ford 欧州の2024年資料は鍛造鋼クランクと低回転で片側、高回転で両側のスロットルが動く制御を記載。クロスプレーンは Ford の点火表とバンクの並びに整合する推定。 |
| 気筒と点火 | Ford Performance の2024 Coyote 資料でバンクは 1–4 / 5–8、全体の順序は 1-5-4-8-6-3-7-2。機械的点火の間隔は `720° / 8 = 90°`。絶対位相は `[0, 90, 180, 270, 360, 450, 540, 630] / 720`。1–4 側を 1 から追う間隔は 180/270/180/90°、5–8 側を 5 から追う間隔は 180/90/180/270°。 |
| 排気 | Ford 注文ガイドで純正はデュアル排気、可変排気の装着車はクアッドチップ。Ford 欧州では Active Valve Exhaust を記載。第三者の部品カタログで左右の触媒と後部マフラーの部品を確認した。1–4番と5–8番は各バンクのコレクターへの独立経路を想定する。中間レゾネーター内部のクロスオーバーと、尾管ごとの音圧は推定段階。 |
| 過給・電動 | 純正 GT は自然吸気で、過給器・駆動モーター・回生は対象外。 |
| 回転数 | spec は idle 750、max 7,250、limiter 7,500 rpm。実車 7,500 rpm は MotorTrend の当該年式 GT 試乗記事で確認。Ford 豪州資料の 7,250 rpm は最高出力点。レッドラインに確認できた差はない。 |
| 車内音 | Ford 作成の2024米国注文ガイド（第三者サイト掲載）の GT 標準装備に Electronic Sound Enhancement。市場・装備ごとの合成量や設定別の違いは未確認。車内測定では純正の補強音を含める。 |
| 変速 | 米国注文ガイドに MT82-D4 の回転合わせと選択装備の10速 AT。Racing の spec は6速 3.24/2.10/1.42/1.00/0.81/0.62。実車の録音は使用車の変速機の比で回転推定を照合する。 |

## 現行音との比較

`RoadEngine` の `Pulses` は既に8。Init は等間隔の位相に `Delay` を加算する。現在の `Delay` は `[-.014, .005, .019, -.012, -.016, .010, .016, -.008]` 周期で、機械点火の角度とは差がある。片バンクの不等間隔は上の点火順序をバンク別に見ることで生じる。現行の位相ずれを実効的な伝搬として扱えるか、重みと共鳴を含めて録音で判断する。調整値は未決定。

## 出典

- [Ford 米国 2024 Mustang 技術仕様](https://media.ford.com/content/dam/fordmedia/North%20America/US/2022/09/14/2024-mustang-technical-specifications.pdf)
- [Ford Performance 2024 Gen 4 Coyote 点火順序・気筒配置](https://www.trackey.ford.com/download/instructionsheets/IS_M-6017-M50DAUTO_041124.PDF#page=7)
- [Ford 欧州 2024 Mustang 発表資料](https://www.fromtheroad.ford.com/eur/en/articles/2024/new-ford-mustang-is-an-icon-reborn)
- [Ford 米国 2024年注文ガイドの転載、p.12–13](https://www.mustang7g.com/forums/attachments/5-2-23-2024-mustang-order-guide-pdf.562064/)
- [Ford 米国 2026 Mustang 技術仕様、同世代のバンク角](https://www.fromtheroad.ford.com/content/dam/fordmediasite/us/en/library/2026/specs/2026_Mustang_Technical_Specs.pdf#page=2)
- [Ford 豪州 2024 Mustang カタログ](https://media.ford.com/content/dam/fordmedia/img/Australia-NewZealand/10-2023/Ford-Australia-Confirms-Pricing-and-Specifications-for-Seventh-Generation-Mustang/All-New%20Mustang_AUS_Brochure.pdf#page=17)
- [MotorTrend 2024 Mustang GT 試乗、レッドライン](https://www.motortrend.com/features/2024-ford-mustang-gt-first-drive-review)
- [Ford Mustang 2024の部品販売カタログ、5.0 L 排気系の図と部品番号](https://www.fordpartsdeal.com/parts-list/2024-ford-mustang/emission-control-exhaust/exhaust-system)（第三者掲載）
- [CORSA 2024+ Mustang GT 取付資料 p.4、純正排気アセンブリーの写真](https://www.phastekperformance.com/content/inst/21250.pdf#page=4)（第三者掲載）

## 参考録音の採否

較正に採用できた録音は0本。車外の候補2本は波形を取得済みで、車内の候補は公開動画を確認した。[sources.csv](road_mustang/sources.csv) に候補と用途を記録した。Freesound の公開検索で `mustang 2024` と `mustang gen 4` は0件、`mustang s650` の3件は航空無線と旧い映画効果音、`ford mustang` の車内録音には2019年以前のものがあった。Wikimedia Commons の [S650 GT 専用カテゴリ](https://commons.wikimedia.org/wiki/Category:Ford_Mustang_VII_GT) で見つかった車両音は S550。

[Ford 公式欧州プレスキット](https://mustang.fordpresskits.com/) の公開 B-roll 低解像度版から、Coupe と Convertible の原本と車外通過4区間を計測用に `target/sound/refs/road_mustang/` に保存した。いずれも Ford の報道素材 LIC03。原本の音声は48 kHzモノラル AAC。走行中の車内音に使える区間は確認できなかった。Ford が公開した着信音は2018年型。2024年型の Remote Rev は停車中の動画。

| 車外候補 | 原本上の区間（秒） | 確認できたこと |
|---|---|---|
| Coupe 通過1 | 644.40–651.85 | 通過が映る。点火周波数の候補は約1,430〜1,596 rpm。16ビット変換後にフルスケール1サンプル |
| Coupe 通過2 | 665.00–671.40 | 通過付近の候補は主に約1,600〜1,825 rpm。フルスケール5サンプル |
| Convertible 通過1 | 452.95–462.35 | 約4,746〜5,230 rpm の候補が一部で連続。フルスケール0サンプル |
| Convertible 通過2 | 483.85–494.05 | フルスケール29サンプル。ピークと音色の較正から除外 |

周波数の候補は倍音の整列から推定した値。低回転候補は次数の取り違えを除外できず、どの区間も変速前後の比・負荷・車速・マイク位置による照合に必要な情報が不足している。Convertible は Fastback と車体が異なる。通過の包絡と追加調査に使い、受入判定の参考幅には含めない。

LMR の純正車の通過録音は YouTube 埋め込み。車内の候補は Mustang7G の純正車 POV 投稿を確認したが、単独音声ファイルと使用条件を確保できなかった。SoundCloud 掲載の Sweet SFX のデモは2017年型・社外排気。独仏日英の車名・型式と単独ファイル形式で検索したが、条件を満たす配布元は確認できなかった。これらの候補は保存していない。

個人・第三者を対象に追加調査。Daily Motor 撮影の6速MT・車内バイノーラル候補は [昼](https://www.youtube.com/watch?v=fEwJcOBesMA) と [夜](https://www.youtube.com/watch?v=H09A6zhUy3Y) の2本。昼の動画は通常の再生ページでコックピット映像を確認した。両方の録音元が共通で車両の独立性は未確認。CORSA の純正比較は同じ動画に社外排気も含む。Pixabay の検索では GT500 等が該当した。Zenodo のガソリン車データは CC BY 4.0 の WAV だが、公開プレビューの137件は車種名のない録音番号のみで、純正 S650 GT を特定できなかった。KJ の追記に従い公開動画を参考にし、提供元への問い合わせは行わない。

Mustang7G は動画ファイルを直接取得できる投稿も確認した。Interstellar の [純正可変排気の比較](https://www.mustang7g.com/forums/threads/steeda-h-pipe-installed-on-2024-mustang-gt-before-after-sound-clips.160396/) から、純正時の車外録音（7.71秒）を保存した。GT Premium 10速AT の停車中の撮影であり、変速や通過の較正から除外する。[ブレーキペダルの異音の投稿](https://www.mustang7g.com/forums/threads/squeaky-brake-pedals-is-this-normal.160051/) は6速MTの Fastback だが、動画はペダル機構の近接撮影。通常の車内音の較正には採用しない。どちらも使用条件が不明のため、ローカルでの候補確認に用途を限る。

Atan の [2024 GT Premium の走行中の異音](https://www.mustang7g.com/forums/threads/new-2024-mustang-premium-weird-interior-background-noise-while-driving.167391/) から車内の24.85秒を確保した。最初の加速と思われる3〜6秒では約1,300〜2,100 rpmの候補がある。投稿の目的が異音の記録で、ギア位置・速度比・負荷と純正部品の状態を検証できないため定量基準から除外した。同じスレッドの別の録音は停車して調べる異音、[別の投稿](https://www.mustang7g.com/forums/threads/gt-noise-on-startup-and-acceleration.158211/) の2本は停車中の始動・車体下の近接音だった。

### CarExpert の6速MT車内走行

[CarExpert の豪州向け GT レビュー](https://www.carexpert.com.au/car-videos/watch/ford-mustang-v8-video-review-QSJ9p6Mu) の「Pure Sound」18:01–20:55を、ページが公開する AAC トラックから48 kHzステレオ WAVにした。保存先は `target/sound/refs/road_mustang/carexpert-pure-sound-1081-1255.wav`。走行中の車内画角が続く18:42–19:59と、19:01前後・19:06前後で運転者がシフトレバーへ手を伸ばす場面を映像で確認した。章全体にはテールパイプの近接画角や編集点があり、音声マイクの位置・可変排気モードも未確認。

車内画角の19:04.5–19:05.75では点火ベースの候補が約2,870〜2,950 rpm。前後には候補の飛びがあり、ハンドル上の機材と露出でメーターの速度・ギアを確実に読めないため、変速比による照合は未成立。章全体では −0.47 dBTP、フルスケールのPCMサンプル0個。低速走行と変速候補の資料には使えるが、負荷別の数値基準には入れていない。出典・ハッシュ・用途は [sources.csv](road_mustang/sources.csv)。

適格音源を2本以上確保してから較正を再開する。純正 S650 GT の車内・外それぞれで、加速・アクセルオフ・変速が識別できるものを優先する。後から KJ 提供ファイルを使う場合は `target/sound/refs/inbox/` に置き、出典・使用条件・録音位置と、分かる範囲で変速機・排気モードを記録する。
