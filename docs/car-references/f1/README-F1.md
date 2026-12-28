# F1（Formula AX-26）の参照写真一覧

2026-12-21 作成。ロードカー13車種の [docs/car-references/](../README-ROAD.md) と同じやり方で、Formula クラスの車（AX-26）の3Dモデルを実車の写真に合わせて作り直すための参照写真と、その使い方の分類。機械可読版は [references-f1.json](references-f1.json)。

## ほかのファイル

- [MEASURE-F1.md](MEASURE-F1.md)：F1 用の測り方。共通の手順は [../MEASURE-ROAD.md](../MEASURE-ROAD.md) に従い、F1 で違うところ（縮尺の決め方、可動翼、タイヤのたわみ、部位の名前、塗り分けの扱い、許容誤差）だけを書いた。
- [REBUILD-PROMPT-F1.md](REBUILD-PROMPT-F1.md)：KJPC のコーディング用 AI（Claude Code、Codex など、どれでも同じ1本）に渡す作り直しのプロンプト。Design Contract を AI が書いて KJ の確認を取ってからコードを変える形。

## 実在のチームへの置き換え（2026-12-21 の KJ の指示）

24台を、2026 年の実在の11チームの車に置き換える。0〜21番を11チームに2台ずつ、22・23番は架空の AX-26 のまま残す案（KJ が決める）。全チームとも 2026年イギリスGP の仕様に合わせる。割り当て、イギリスGP で各チームが届け出た更新、写真の集め方、名前・配色・ロゴの決まりは [MEASURE-F1.md](MEASURE-F1.md) の11節、機械可読版は [references-f1.json](references-f1.json) の `teams`。

| 番号 | チーム | 車 |
|---|---|---|
| 0・1 | McLaren | MCL40 |
| 2・3 | Mercedes | F1 W17 |
| 4・5 | Red Bull Racing | RB22 |
| 6・7 | Ferrari | SF-26 |
| 8・9 | Williams | FW48 |
| 10・11 | Racing Bulls | VCARB 03 |
| 12・13 | Aston Martin | AMR26 |
| 14・15 | Haas | VF-26 |
| 16・17 | Audi | R26 |
| 18・19 | Alpine | A526 |
| 20・21 | Cadillac | MAC-26 |
| 22・23 | AX-26（架空のまま） | — |

- Mercedes の写真は下の「輪郭の基準」以降、ほかの10チームの写真は次の表。測った記録はチームごとに [measurements/](measurements/) にある。
- チーム名・車名・チームの基本の配色・チームのロゴを付ける。スポンサーのロゴと文字、実在のドライバー名は付けない。下の「写真の扱い」の「塗装はまねない」は、置き換え前の決まり。置き換え後は MEASURE-F1.md の11.3 に従う。

## Mercedes 以外の10チームの写真（2026-12-28）

すべて Wikimedia Commons。写真はリポジトリに入れない（手元の `target/car-references/f1/<チーム>/`）。横の写真は真横から side で5〜16度、s2 で17〜28度ずれているので、縮尺だけで比べず、カメラを解いてから輪郭の基準に使った。`h` は形と塗りを決めた後に初めて開いた検証用。

| チーム | id | 向き | 写真 | 撮影 | 焦点距離 mm | 使い方 | 翼（前／後ろ） |
|---|---|---|---|---|---|---|---|
| McLaren | side | 真横に近い | [FIA F1 Austria 2026 Nr. 1 Norris (3).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._1_Norris_(3).jpg>) | 2026-06-26 オーストリアGP | 236 | 測定 | 分からない／開いている |
| McLaren | s2 | 横（確かめ用） | [FIA F1 Austria 2026 Nr. 81 Piastri (1).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._81_Piastri_(1).jpg>) | 2026-06-26 オーストリアGP | 335 | 測定 | 分からない／開いている |
| McLaren | f2 | 斜め前 | [FIA F1 Austria 2026 Nr. 1 Norris (2).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._1_Norris_(2).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 閉じている／開いている |
| McLaren | f4 | 斜め前（正面寄り） | [FIA F1 Austria 2026 Nr. 1 Norris (4).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._1_Norris_(4).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 閉じている／分からない |
| McLaren | h | 検証用 | [FIA F1 Austria 2026 Nr. 81 Piastri (2).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._81_Piastri_(2).jpg>) | 2026-06-26 オーストリアGP | 400 | 検証だけ | —／— |
| McLaren | b1 | イギリスGP の写真 | [Oscar Pastry Mclaren F1 Car (55383927484).jpg](<https://commons.wikimedia.org/wiki/File:Oscar_Pastry_Mclaren_F1_Car_(55383927484).jpg>) | 2026-07-04 イギリスGP | 210 | 測定 | 分からない／閉じている |
| McLaren | b2 | イギリスGP の写真 | [Lando Norris Mclaren F1 (55383927449).jpg](<https://commons.wikimedia.org/wiki/File:Lando_Norris_Mclaren_F1_(55383927449).jpg>) | 2026-07-04 イギリスGP | 165 | 見ただけ | —／— |
| McLaren | s3 |  | [FIA F1 Austria 2026 Nr. 81 Piastri (3).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._81_Piastri_(3).jpg>) | 2026-06-26 オーストリアGP | 248 | 見ただけ | —／— |
| Red Bull Racing | side | 真横に近い | [FIA F1 Austria 2026 Nr. 3 Verstappen (3).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._3_Verstappen_(3).jpg>) | 2026-06-26 オーストリアGP | 236 | 測定 | 分からない／開いている |
| Red Bull Racing | s2 | 横（確かめ用） | [FIA F1 Austria 2026 Nr. 6 Hadjar (1).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._6_Hadjar_(1).jpg>) | 2026-06-26 オーストリアGP | 335 | 測定 | 分からない／開いている |
| Red Bull Racing | f2 | 斜め前 | [FIA F1 Austria 2026 Nr. 3 Verstappen (2).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._3_Verstappen_(2).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 閉じている／開いている |
| Red Bull Racing | f4 | 斜め前（正面寄り） | [FIA F1 Austria 2026 Nr. 3 Verstappen (4).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._3_Verstappen_(4).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 閉じている／分からない |
| Red Bull Racing | h | 検証用 | [FIA F1 Austria 2026 Nr. 6 Hadjar (2).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._6_Hadjar_(2).jpg>) | 2026-06-26 オーストリアGP | 400 | 検証だけ | —／— |
| Red Bull Racing | b1 | イギリスGP の写真 | [Red Bull F1 Car (55383927464).jpg](<https://commons.wikimedia.org/wiki/File:Red_Bull_F1_Car_(55383927464).jpg>) | 2026-07-04 イギリスGP | 180 | 測定 | 分からない／閉じている |
| Ferrari | side | 真横に近い | [FIA F1 Austria 2026 Nr. 44 Hamilton (3).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._44_Hamilton_(3).jpg>) | 2026-06-26 オーストリアGP | 259 | 測定 | 分からない／開いている |
| Ferrari | s2 | 横（確かめ用） | [FIA F1 Austria 2026 Nr. 44 Hamilton (1).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._44_Hamilton_(1).jpg>) | 2026-06-26 オーストリアGP | 335 | 測定 | 分からない／開いている |
| Ferrari | f2 | 斜め前 | [FIA F1 Austria 2026 Nr. 44 Hamilton (2).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._44_Hamilton_(2).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 閉じている／分からない |
| Ferrari | f4 | 斜め前（正面寄り） | [FIA F1 Austria 2026 Nr. 16 Leclerc (4).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._16_Leclerc_(4).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 閉じている／分からない |
| Ferrari | h | 検証用 | [FIA F1 Austria 2026 Nr. 38 Beganovic (2).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._38_Beganovic_(2).jpg>) | 2026-06-26 オーストリアGP | 400 | 検証だけ | —／— |
| Ferrari | b1 | イギリスGP の写真 | [Charles Leclerc Ferrari (55383927244).jpg](<https://commons.wikimedia.org/wiki/File:Charles_Leclerc_Ferrari_(55383927244).jpg>) | 2026-07-03 イギリスGP | 200 | 測定 | 分からない／閉じている |
| Williams | side | 真横に近い | [FIA F1 Austria 2026 Nr. 55 Sainz (3).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._55_Sainz_(3).jpg>) | 2026-06-26 オーストリアGP | 225 | 測定 | 分からない／開いている |
| Williams | s2 | 横（確かめ用） | [FIA F1 Austria 2026 Nr. 23 Albon (1).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._23_Albon_(1).jpg>) | 2026-06-26 オーストリアGP | 335 | 測定 | 分からない／開いている |
| Williams | f2 | 斜め前 | [FIA F1 Austria 2026 Nr. 23 Albon (2).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._23_Albon_(2).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 閉じている／分からない |
| Williams | f4 | 斜め前（正面寄り） | [FIA F1 Austria 2026 Nr. 55 Sainz (4).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._55_Sainz_(4).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 閉じている／分からない |
| Williams | h | 検証用 | [FIA F1 Austria 2026 Nr. 46 Browning (2).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._46_Browning_(2).jpg>) | 2026-06-26 オーストリアGP | 400 | 検証だけ | —／— |
| Williams | b1 | イギリスGP の写真 | [British Grand Prix 2026 Silverstone (55382810422).jpg](<https://commons.wikimedia.org/wiki/File:British_Grand_Prix_2026_Silverstone_(55382810422).jpg>) | 2026-07-03 イギリスGP | 240 | 見ただけ | 分からない／分からない |
| Racing Bulls | side | 真横に近い | [FIA F1 Austria 2026 Nr. 30 Lawson (3).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._30_Lawson_(3).jpg>) | 2026-06-26 オーストリアGP | 236 | 測定 | 分からない／開いている |
| Racing Bulls | s2 | 横（確かめ用） | [FIA F1 Austria 2026 Nr. 41 Lindblad (1).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._41_Lindblad_(1).jpg>) | 2026-06-26 オーストリアGP | 335 | 測定 | 分からない／開いている |
| Racing Bulls | f2 | 斜め前 | [FIA F1 Austria 2026 Nr. 41 Lindblad (2).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._41_Lindblad_(2).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 閉じている／分からない |
| Racing Bulls | f4 | 斜め前（正面寄り） | [FIA F1 Austria 2026 Nr. 30 Lawson (4).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._30_Lawson_(4).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 閉じている／分からない |
| Racing Bulls | h | 検証用 | [FIA F1 Austria 2026 Nr. 90 Iwasa (2).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._90_Iwasa_(2).jpg>) | 2026-06-26 オーストリアGP | 400 | 検証だけ | —／— |
| Aston Martin | side | 真横に近い | [FIA F1 Austria 2026 Nr. 14 Alonso (3).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._14_Alonso_(3).jpg>) | 2026-06-26 オーストリアGP | 225 | 測定 | 分からない／開いている |
| Aston Martin | s2 | 横（確かめ用） | [FIA F1 Austria 2026 Nr. 34 Crawford (1).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._34_Crawford_(1).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 分からない／開いている |
| Aston Martin | f2 | 斜め前 | [FIA F1 Austria 2026 Nr. 34 Crawford (2).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._34_Crawford_(2).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 閉じている／閉じている |
| Aston Martin | f4 | 斜め前（正面寄り） | [FIA F1 Austria 2026 Nr. 18 Stroll (4).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._18_Stroll_(4).jpg>) | 2026-06-26 オーストリアGP | 359 | 測定 | 閉じている／閉じている |
| Aston Martin | h | 検証用 | [FIA F1 Austria 2026 Nr. 14 Alonso (2).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._14_Alonso_(2).jpg>) | 2026-06-26 オーストリアGP | 400 | 検証だけ | —／— |
| Aston Martin | b1 | イギリスGP の写真 | [Aston Martin F1 Car (55382810627).jpg](<https://commons.wikimedia.org/wiki/File:Aston_Martin_F1_Car_(55382810627).jpg>) | 2026-07-04 イギリスGP | 135 | 測定 | 分からない／閉じている |
| Haas | side | 真横に近い | [FIA F1 Austria 2026 Nr. 31 Ocon (3).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._31_Ocon_(3).jpg>) | 2026-06-26 オーストリアGP | 259 | 測定 | 分からない／開いている |
| Haas | s2 | 横（確かめ用） | [FIA F1 Austria 2026 Nr. 87 Bearman (1).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._87_Bearman_(1).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 分からない／開いている |
| Haas | f2 | 斜め前 | [FIA F1 Austria 2026 Nr. 87 Bearman (2).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._87_Bearman_(2).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 閉じている／閉じている |
| Haas | f4 | 斜め前（正面寄り） | [FIA F1 Austria 2026 Nr. 31 Ocon (4).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._31_Ocon_(4).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 閉じている／閉じている |
| Haas | h | 検証用 | [FIA F1 Austria 2026 Nr. 50 Hirakawa (2).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._50_Hirakawa_(2).jpg>) | 2026-06-26 オーストリアGP | 400 | 検証だけ | —／— |
| Haas | b1 | イギリスGP の写真 | [Ollie Bearman HAAS F1 (55382810617).jpg](<https://commons.wikimedia.org/wiki/File:Ollie_Bearman_HAAS_F1_(55382810617).jpg>) | 2026-07-04 イギリスGP | 140 | 測定 | 分からない／閉じている |
| Audi | side | 真横に近い | [FIA F1 Austria 2026 Nr. 5 Bortoleto (3).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._5_Bortoleto_(3).jpg>) | 2026-06-26 オーストリアGP | 236 | 測定 | 分からない／開いている |
| Audi | s2 | 横（確かめ用） | [FIA F1 Austria 2026 Nr. 97 Aron (1).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._97_Aron_(1).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 分からない／開いている |
| Audi | f2 | 斜め前 | [FIA F1 Austria 2026 Nr. 97 Aron (2).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._97_Aron_(2).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 閉じている／閉じている |
| Audi | f4 | 斜め前（正面寄り） | [FIA F1 Austria 2026 Nr. 27 Hülkenberg (4).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._27_Hülkenberg_(4).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 閉じている／閉じている |
| Audi | h | 検証用 | [FIA F1 Austria 2026 Nr. 27 Hülkenberg (2).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._27_Hülkenberg_(2).jpg>) | 2026-06-26 オーストリアGP | 400 | 検証だけ | —／— |
| Audi | b1 | イギリスGP の写真 | [Gabriel Bortoleto British Grand Prix 2026.jpg](<https://commons.wikimedia.org/wiki/File:Gabriel_Bortoleto_British_Grand_Prix_2026.jpg>) |  ? | 0 | 見ただけ | —／— |
| Alpine | side | 真横に近い | [FIA F1 Austria 2026 Nr. 43 Colapinto (3).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._43_Colapinto_(3).jpg>) | 2026-06-26 オーストリアGP | 248 | 測定 | 分からない／開いている |
| Alpine | s2 | 横（確かめ用） | [FIA F1 Austria 2026 Nr. 10 Gasly (1).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._10_Gasly_(1).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 分からない／開いている |
| Alpine | f2 | 斜め前 | [FIA F1 Austria 2026 Nr. 43 Colapinto (2).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._43_Colapinto_(2).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 閉じている／閉じている |
| Alpine | f4 | 斜め前（正面寄り） | [FIA F1 Austria 2026 Nr. 10 Gasly (4).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._10_Gasly_(4).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 閉じている／閉じている |
| Alpine | h | 検証用 | [FIA F1 Austria 2026 Nr. 10 Gasly (2).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._10_Gasly_(2).jpg>) | 2026-06-26 オーストリアGP | 400 | 検証だけ | —／— |
| Cadillac | side | 真横に近い | [FIA F1 Austria 2026 Nr. 11 Perez (3).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._11_Perez_(3).jpg>) | 2026-06-26 オーストリアGP | 270 | 測定 | 分からない／開いている |
| Cadillac | s2 | 横（確かめ用） | [FIA F1 Austria 2026 Nr. 11 Perez (1).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._11_Perez_(1).jpg>) | 2026-06-26 オーストリアGP | 335 | 測定 | 分からない／開いている |
| Cadillac | f2 | 斜め前 | [FIA F1 Austria 2026 Nr. 77 Bottas (2).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._77_Bottas_(2).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 閉じている／閉じている |
| Cadillac | f4 | 斜め前（正面寄り） | [FIA F1 Austria 2026 Nr. 11 Perez (4).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._11_Perez_(4).jpg>) | 2026-06-26 オーストリアGP | 400 | 測定 | 閉じている／閉じている |
| Cadillac | h | 検証用 | [FIA F1 Austria 2026 Nr. 77 Bottas (1).jpg](<https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._77_Bottas_(1).jpg>) | 2026-06-26 オーストリアGP | 335 | 検証だけ | 分からない／開いている |
| Cadillac | b1 | イギリスGP の写真 | [British Grand Prix 2026 Silverstone (55383877853).jpg](<https://commons.wikimedia.org/wiki/File:British_Grand_Prix_2026_Silverstone_(55383877853).jpg>) | 2026-07-03 イギリスGP | 210 | 見ただけ | —／— |

## チームのロゴ（2026-12-29）

KJ の指示（2026-12-28「ロゴはあなたが準備してください」）で、公開されている画像を集め、輪郭を車体の塗りとして入れた。輪郭は `ue/Source/RaceSpectator/FormulaMarks.h`、元の画像と出典の控えはリポジトリの外（`target/car-references/f1/logos/`）にある。`FormulaTeamBody.h` の `TeamMarks` を false にすると、全部外れる。

| チーム | マーク | 付けた場所 | 元の画像 | 掲載元の表示 |
|---|---|---|---|---|
| McLaren | スピードマーク | ノーズの先の上 | [McLaren_Speedmark.svg](<https://commons.wikimedia.org/wiki/File:McLaren_Speedmark.svg>) | Public domain |
| Mercedes | 星 | ノーズの先の上、ハローの中央 | [Mercedes-AMG_Petronas_F1_Team_logo_(2026).svg](<https://commons.wikimedia.org/wiki/File:Mercedes-AMG_Petronas_F1_Team_logo_(2026).svg>) | Public domain |
| Mercedes | AMG の文字 | 車体の横（左右） | [AMG_logo.svg](<https://commons.wikimedia.org/wiki/File:AMG_logo.svg>) | Public domain |
| Red Bull Racing | 牛 | ノーズの左右、エンジンカバーの左右 | [Red_Bull_Racing_Logo_2026.svg](<https://en.wikipedia.org/wiki/File:Red_Bull_Racing_Logo_2026.svg>) | **Fair use** |
| Racing Bulls | 牛（上と同じ画像） | ノーズの左右、エンジンカバーの左右 | [Red_Bull_Racing_Logo_2026.svg](<https://en.wikipedia.org/wiki/File:Red_Bull_Racing_Logo_2026.svg>) | **Fair use** |
| Ferrari | 盾と馬 | ノーズの左右、ノーズの先の上（黄色い札と馬） | [Scuderia_Ferrari_HP_logo_24.svg](<https://en.wikipedia.org/wiki/File:Scuderia_Ferrari_HP_logo_24.svg>) | **Fair use** |
| Williams | W | ノーズの先の上 | [Atlassian_Williams_F1_Team_logo.svg](<https://commons.wikimedia.org/wiki/File:Atlassian_Williams_F1_Team_logo.svg>) | Public domain |
| Aston Martin | ウイング | 車体の横（左右）、ノーズの先の上 | [Aston_Martin_Lagonda_brand_logo.svg](<https://en.wikipedia.org/wiki/File:Aston_Martin_Lagonda_brand_logo.svg>) | **Fair use** |
| Haas | HAAS の文字 | ポッドの左右 | [Haas_Automation_Logo.png](<https://en.wikipedia.org/wiki/File:Haas_Automation_Logo.png>) | PD |
| Haas | 丸い H | ノーズの先の上 | [TGR_Haas_F1_Team_Logo_(2026).svg](<https://commons.wikimedia.org/wiki/File:TGR_Haas_F1_Team_Logo_(2026).svg>) | Public domain |
| Audi | 4つの輪 | エンジンカバーの左右、ノーズの先の上、リアのフラップ | [Audi-Logo_2016.svg](<https://commons.wikimedia.org/wiki/File:Audi-Logo_2016.svg>) | Public domain |
| Alpine | A | エンジンカバーの後ろ（左右）、エアボックスの左右、ノーズの先の上 | [Alpine_F1_Team_Logo.svg](<https://commons.wikimedia.org/wiki/File:Alpine_F1_Team_Logo.svg>) | Public domain |
| Cadillac | クレスト | エンジンカバーの左右、ノーズの先の上 | [Cadillac_logo_BW.svg](<https://en.wikipedia.org/wiki/File:Cadillac_logo_BW.svg>) | **Fair use** |
| Cadillac | 筆記体 | ノーズの後ろの左右 | [Cadillac_Formula_1_Team_Logo_(2025).svg](<https://en.wikipedia.org/wiki/File:Cadillac_Formula_1_Team_Logo_(2025).svg>) | **Fair use** |

- 「Public domain」は著作権についての掲載元の表示で、**商標はどれも各社のもの**。「Fair use」は英語版 Wikipedia が記事のために載せているだけで、使ってよいという意味ではない。配布するときは、どのチームも許諾を確かめる（11.3 節）。
- 右側のマークは、左側の写真で測った位置からの推定。右側の写真は Williams の1枚しかない。
- スポンサーのロゴと文字は付けていない。チーム名を兼ねる「Red Bull」「VISA」「GR」などの文字も付けていない。

## ゲーム内の F1 の車

- Formula クラスは 24 台で、全車が同じ車体（AX-26、架空の単座車）。違うのは塗装の色（`FFormulaGrid::Bind` に渡す Paint）と、ノーズのゼッケンだけ。
- 諸元：`assets/vehicles/formula_x.spec.json`（全長 5.40 m、全幅 1.90 m、全高 0.97 m、ホイールベース 3.40 m、トレッド 1.62／1.525 m、タイヤ前 半径 0.3525 m・幅 0.280 m、後 半径 0.355 m・幅 0.375 m、18インチ）。
- 車体は Blender ではなく、`ue/Source/RaceSpectator/FormulaGrid.cpp` の C++ で、手続き的にメッシュを組み立てている（`Chassis`、`Wing`、`Suspension`、`Cockpit`、`MakeWheel`、`Controls`）。
- 設計の経緯：[docs/formula-sprint.md](../../formula-sprint.md) と [docs/formula-art.md](../../formula-art.md)。FIA の 2026 年規則（全幅 1.90 m、ホイールベース 3.40 m、18 インチ）に合わせた架空車で、形はメルセデス W17 の写真（2026年イギリスGP）を見て作られた。公式車・チーム・ロゴの複製ではない、という方針。

## Mercedes（F1 W17）の仕様の範囲（置き換え前は、AX-26 全車の形の基準だった）

**Mercedes-AMG F1 W17 E Performance（2026年）、オーストリアGP〜イギリスGP の仕様**に合わせることを提案する。

根拠：

- AX-26 の諸元は 2026 年規則の値で決めてあり、W17 の公式値（全幅 1900 mm、全高 970 mm、全長 5505 mm 未満）と合う。タイヤも 2026 年の寸法（前は直径 705 mm・幅 280 mm、後ろは直径 710 mm・幅 375 mm。Pirelli の発表では 2025 年より前の直径が 15 mm、後ろの直径が 10 mm、前の幅が 25 mm、後ろの幅が 30 mm 小さい）と合う。
- 今のモデルも W17 の 2026 年イギリスGP の写真を見て作られている（formula-art.md）。同じ車に寄せれば、これまでの方針と食い違わない。
- 年式・仕様の範囲を、FIA の公式資料（各レースの Car Presentation Submissions。チームが持ち込んだ新しい部品の一覧）で決められる。

仕様の範囲（どのレースの写真を使ってよいか）：

| レース | 日程 | メルセデスが届け出た新しい部品 | この一覧での扱い |
|---|---|---|---|
| カナダGP | 2026-05-22〜24 | フロントウイング、エンドプレート、フロントコーナー（2件）、フロアボード、フロアコーナー、フロア本体（ディフューザー）、リアコーナーのウイングレット | ここで大きく変わったので、これより前の写真は使わない |
| オーストリアGP | 2026-06-26〜28 | フロントサスペンションのカバー（迎え角）、エンジンカバー（後ろの出口を狭く） | **使う**（ここからが対象の仕様） |
| イギリスGP | 2026-07-03〜05 | なし（"No updates submitted for this event."） | **使う**（オーストリアと同じ仕様） |
| ベルギーGP | 2026-07-17〜19 | リアウイング（上の翼の反りを小さく）、リアコーナーのウイングレット、フロントウイングのエンドプレート | ここで変わったので、これより後の写真は使わない |

- 出典：FIA の [2026 Canadian GP](https://www.fia.com/system/files/decision-document/2026_canadian_grand_prix_-_car_presentation_submissions.pdf)、[2026 Austrian GP](https://www.fia.com/system/files/decision-document/2026_austrian_grand_prix_-_car_presentation_submissions.pdf)、[2026 British GP](https://www.fia.com/system/files/decision-document/2026_british_grand_prix_-_car_presentation_submissions.pdf)、[2026 Belgian GP](https://www.fia.com/system/files/decision-document/2026_belgian_grand_prix_-_car_presentation_submissions.pdf) の Car Presentation Submissions（メルセデスの節）。モナコGP・バルセロナGP の届け出は確かめていない（その2戦の写真は使わないので）。
- 注意：リアウイングとビームウイングは、サーキットごとに違う段階のものを付けることがある。オーストリアとイギリスの写真で翼の形が違って見えたら、リアウイングはイギリスGP の写真だけで測る。
- 注意：2026 年の車は前後の翼が動く（直線では翼のフラップが開く）。写真ごとに翼が開いているか閉じているかを確かめ、MEASURE-F1.md の決まりに従う。

ほかの選択肢（KJ が選ぶこと）：

1. **W17 のオーストリア〜イギリスGP 仕様（この一覧）**：写真が集まり、仕様の範囲を公式資料で決められる。
2. **別のチームの 2026 年の車**：形の好みで選べる。写真と仕様の範囲を一から集め直す。
3. **W17 の別のレースの仕様**：たとえば日本GP（Flickr に写真がある）。カナダGP の更新より前なので、フロア・フロントウイングの形が違う。

## 写真の扱い

- 写真は著作権があるのでリポジトリに入れない。手元では `local_file`（`target/car-references/f1/` 以下、git 管理外）に保存して使う。Wikimedia Commons の写真は CC BY-SA 4.0 だが、扱いはほかの写真と同じにする（コミットしない、テクスチャに使わない）。
- 塗装（リバリー）とスポンサーの文字は写さない。AX-26 は24台それぞれの架空の配色のまま。写真から測る「塗装の分かれ目」は、塗装した面と、塗っていない黒いカーボンの部品の境目、部品の継ぎ目に沿った色の切れ目だけ（MEASURE-F1.md の6節）。メルセデスの模様（ターコイズの線、星の柄、銀のノーズ）はまねない。
- 視点の定義はロードカーと同じ（正面・真横・真後ろ）。横の写真は左右どちらの側面かを確かめ、必要なら左右反転して使う（車体は左右対称とみなす。ミラーの支柱やアンテナなど左右で違う部品は反転しない）。

## 分類

- **輪郭の基準に使える**（outline）：真横・正面・真後ろからでゆがみが少なく、車の端が切れておらず、望遠で撮っていて、年式・仕様（レース）が対象と同じ。形（シルエット）合わせに使ってよい。
- **細部確認だけ**（detail）：角度・レンズで輪郭の基準にはならない。部品の配置や有無の確認にだけ使う。
- **使えない**（unusable）：仕様が違う、CG、レースが分からない、など。

集計：輪郭の基準 1（真横のみ）／追加の写真 12（真横の確かめ用 2、斜め前 6、細部 3、斜め前の候補 1）／使えない 4 群。

## 輪郭の基準（正面・真横・真後ろ）

| 視点 | 分類 | 写真 | 撮影 | 理由・注意 |
|---|---|---|---|---|
| 真横 | **輪郭の基準に使える** | [Wikimedia Commons「FIA F1 Austria 2026 Nr. 63 Russell (3).jpg」](https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._63_Russell_(3).jpg)（撮影 Lukas Raich、CC BY-SA 4.0） | 2026-06-26 17:17（オーストリアGP の金曜）、Canon EOS R5、300 mm、7567×3784 px | 走行中を真横から超望遠で撮っていて、車全体が切れずに写っている。車は左向き（左側面）。少し高い位置からで、フロアの上面がわずかに見える。ブレはない。翼の開閉は使う前に確かめる。 |
| 正面 | 見つからなかった | — | — | オーストリア・イギリスGP の W17 を正面から撮った写真は見つからなかった。いちばん近いのは斜め前の f1_x06（正面から30度ほど）。 |
| 真後ろ | 見つからなかった | — | — | 同じく見つからなかった。 |

正面と真後ろがないので、全幅（1900 mm）・全高（970 mm）と、前後の幅の比率は、諸元と、斜めの写真でカメラを解いた3D の点で決める（MEASURE-F1.md の4節）。作業する側が条件に合う正面・真後ろの写真を web 上で見つけたら、MEASURE-F1.md の「写真を足すとき」に従って足してよい。

## 追加の写真（斜め・真横の確かめ用・細部）

形の合否判定には使わない。使い方は `use` に書いた範囲だけ（意味は [../MEASURE-ROAD.md](../MEASURE-ROAD.md) と references-f1.json の `extra_view_uses`）。

| id | 種類 | 写真 | 撮影・車 | 使い方 | 確かめた範囲 | 注意 |
|---|---|---|---|---|---|---|
| f1_x01 | 真横（確かめ用） | [Commons「Kimi Antonelli Mercedes F1 Car (55383927539).jpg」](https://commons.wikimedia.org/wiki/File:Kimi_Antonelli_Mercedes_F1_Car_(55383927539).jpg)（Jason Puddephatt、Flickr から転載、CC BY-SA 4.0） | 2026-07-04 16:04（イギリスGP の予選）、Nikon D3300、130 mm、6000×4000 px。12号車 | outline_check | 開いて目視 | 真横からの流し撮り。車は画面の約4割の大きさ。少し高い位置から。縮尺と外形の確かめにだけ使う。 |
| f1_x02 | 真横（確かめ用） | [Commons「George Russell Mercedes F1 Car (55383878398).jpg」](https://commons.wikimedia.org/wiki/File:George_Russell_Mercedes_F1_Car_(55383878398).jpg)（同上） | 2026-07-05 14:14（イギリスGP の決勝日）、90 mm、6000×4000 px。63号車 | outline_check | 開いて目視 | 車が小さい（画面の約3分の1）。流し撮りで車体がわずかにぶれている。 |
| f1_x03 | 斜め前 | [Commons「FIA F1 Austria 2026 Nr. 12 Antonelli (3).jpg」](https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._12_Antonelli_(3).jpg)（Lukas Raich） | オーストリアGP、12号車 | pose_holdout | サムネイルで向きを確認 | 検証用に残す候補。日付・解像度は使う前にファイルページで確かめる。 |
| f1_x04 | 斜め前 | [Commons「FIA F1 Austria 2026 Nr. 12 Antonelli (1).jpg」](https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._12_Antonelli_(1).jpg) | オーストリアGP、12号車 | seam_paint_3d | サムネイルで向きを確認 | 同上。 |
| f1_x05 | 斜め前（低い位置から） | [Commons「FIA F1 Austria 2026 Nr. 63 Russell (1).jpg」](https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._63_Russell_(1).jpg) | オーストリアGP、63号車 | seam_paint_3d | サムネイルで向きを確認 | 縁石越しの低い位置から。 |
| f1_x06 | 斜め前（正面寄り） | [Commons「FIA F1 Austria 2026 Nr. 63 Russell (2).jpg」](https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._63_Russell_(2).jpg) | オーストリアGP、63号車 | seam_paint_3d, presence | サムネイルで向きを確認 | コーナー出口でこちらへ向かってくる。正面から30度ほど。前輪は切れている。「(2) (cropped)」は同じ写真の切り抜きなので使わない。 |
| f1_x07 | 斜め前（遠い） | [Commons「FIA F1 Austria 2026 Nr. 12 Antonelli (4).jpg」](https://commons.wikimedia.org/wiki/File:FIA_F1_Austria_2026_Nr._12_Antonelli_(4).jpg) | オーストリアGP、12号車 | presence | サムネイルで向きを確認 | 車が小さい。部品の有無と配置の確認だけ。 |
| f1_x08 | 細部（斜め前、広角） | [メルセデス公式「In Pictures: The Best Images from Silverstone 2026」](https://www.mercedesamgf1.com/news/in-pictures-the-best-images-from-silverstone-2026) の M611988 | イギリスGP 決勝前のグリッド | presence | 開いて目視 | 広角で近くから撮っていてゆがむ。比率も測らない。部品の有無と配置だけ。ノーズの塗装が銀で、走行中の写真と違う（塗装はまねないので形には関係しない）。 |
| f1_x09 | 細部（コクピット周り、高い位置から） | 同じページの M613295 | イギリスGP 決勝のピットストップ | detail_ratio, presence | 開いて目視 | サイドポッドの吸気口、ハロー、ミラー、エアボックス。比率は写真の中央付近の部品だけ。 |
| f1_x10 | 細部（ハローとミラー、正面寄り） | 同じページの M611895 | イギリスGP（スプリント後のパルクフェルメ） | detail_ratio, presence | 開いて目視 | ハローの中央の支柱、ミラーの形と支え、エアボックスの開口。 |
| f1_x11 | 真横（候補） | [Commons「George Russel Mercedes F1 (55383745976).jpg」](https://commons.wikimedia.org/wiki/File:George_Russel_Mercedes_F1_(55383745976).jpg) | イギリスGP（Jason Puddephatt） | outline_check | ファイル名と説明のみ | 同じ撮影者の流し撮りの1枚と思われる。使う前に開いて、真横か確かめる。 |
| f1_x12 | 真横（候補） | [Commons「George Russell Mercedes (55383877873).jpg」](https://commons.wikimedia.org/wiki/File:George_Russell_Mercedes_(55383877873).jpg) | イギリスGP（Jason Puddephatt） | outline_check | ファイル名と説明のみ | 同上。 |

- 写真の一覧ページ：[Commons のカテゴリ「2026 British Grand Prix」](https://commons.wikimedia.org/wiki/Category:2026_British_Grand_Prix)、Commons の検索「FIA F1 Austria 2026」（Lukas Raich の写真。ほかのチームの車も多い）。
- 真上・真後ろ寄りの斜め（斜め後ろ）は、条件に合うものが見つからなかった。

## 使えない写真

| 写真 | 理由 |
|---|---|
| W17 の発表時の画像（2026年1月、mercedesamgf1.com の「W17 revealed」など） | CG の可能性があり、仕様もカナダGP の更新より前。 |
| 「W17 On Track Desktop Wallpaper 2」（formula-art.md で使った斜め後ろ） | どのレースの写真か分からない。 |
| Commons の 2026 年の中国GP・日本GP・バーレーンGP（カナダGP より前）、オランダGP・イタリアGP・ラスベガスGP（ベルギーGP より後）の W17 | 仕様が違う。 |
| メルセデス公式のイギリスGP ギャラリーのうち、人だけの写真 | 車が写っていない（M612773、M613244、M613187、M613178、M612291、M612269、M612268、M612271、M612015、M611894、M611884、M609677、M610736 を確認）。ほかの番号は見ていない。 |

## 三面図

W17 の三面図（年式・仕様が合うもの）は探していない。F1 の三面図は多くが CG か推定の図なので、見つけても形の基準には使わない。
