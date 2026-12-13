# GT3：車種別の再設計計画（形状着手前、2026-12-13／起点 3e88bc22）

## 写真と現状の差

実車は、メーカー・競技車広報の前後、側面、斜め上、車室写真と実走写真を照合。現在版は同じレースの1～5号車の前、横、後、計器視点。写真どうしのレンズ・角度・世代は完全一致しない。画像をゲームに貼らず、見えた特徴と推定した形状を分ける。単位は mm。公称最大寸法と現車の静止時寸法は別であり、本作の車両衝突判定・軸距・タイヤ運動は維持する。

|順|実車で確認できる部分|本作で再設計する部分、資料の限界|
|---|---|---|
|1 Crest|[AMG GT3、2020年版寸法表](https://customerracing.mercedes-amg.com/dam/acr/dokumente/2020_Mercedes-AMG_GT3-GT4_EN_neu.pdf/_jcr_content/renditions/original.1583924700165./2020_Mercedes-AMG_GT3-GT4_EN_neu.pdf#page=11)は最大4746×2049×1238。前置6.2 L V8。[前端](https://customerracing.mercedes-amg.com/media/images/13d76c8d3b5b51a2e5b82f6872486b7a297e27aa-1440x810.jpg?w=680)・[全景、後部、室内、機関](https://customerracing.mercedes-amg.com/en/mercedes-amg-gt3)では逆台形の開口、縦桟、低い左右の冷却口、ボンネット中央を挟む排熱部、側方排気、ドアの大きな凹面、後寄りのキャビン、横長の後灯が特徴。|現行はボンネット、前端、側面が丸い筒状で、側面の抜けが不足。大型開口、肩と脇、リアの絞りを新しい線で起こす。[室内正面](https://customerracing.mercedes-amg.com/media/images/0d46fb2f8606a98728ace37e4f769ff841e8407e-1440x810.jpg?w=680)・[斜め](https://customerracing.mercedes-amg.com/media/images/452ef1f4e82d183fc142c6947cecb3ad5ea72f3c-1352x1014.jpg?w=680)では庇の中の固定計器、中央の横一列のスイッチ、丸ダクト、後ろに向かって下る細いコンソール、保護パッドとドアストラップ。後壁内の配管経路は推定。特別仕様車は根拠に含めない。|
|2 Flare|[911 GT3 R MY26 諸元](https://newsroom.porsche.com/dam/jcr%3A3b5e8287-01fb-481f-9d5c-2add88364f30/250808e_Technical%20Data%20911%20GT3%20R26.pdf)は長4619、前幅2039、後幅2050、軸距2507。後方の水平対向6気筒。[現行](https://racing.porsche.com/en-US/cars/911-gt3-r-2026)と[992室内](https://racing.porsche.com/cars/911-gt3-r-992)で前輪上の独立した丸型灯、屋根から続く背、後部の幅、中央排気、ドア側ネット、スイッチ群を確認。|ノーズ中央の落ち込み、前輪上の頂点、リアショルダー、立ち上がった後端と下部拡散器を分ける。旧992の内装写真をMY26のステアリングと送風経路の確定資料にはしない。|
|3 Ridge|[M4 GT3 EVO](https://www.bmw-m.com/en/fastlane/motorsport/race-cars/bmw-m4-gt3-evo.html)は5020×2040×1308（可変）、軸距2917。長い前置直6の車体。縦長の左右グリル、4つの灯体、張った前後フェンダーと切り立ったトランク、片側排気。[M4 GT3室内](https://www.bmwusa.com/motorsport/bmw-m4-gt3.html)と車載写真には立った操作パネル、風管、角張ったリム。|現状はルーフが低く、後端がくさび状で丸い。ボディとキャビンを縦に取り直す。EVO以前のコックピットは配置の参考で、最新の配線は未確定。|
|4 Mesa|[Mustang GT3](https://www.ford.com/performance/mustang-gt3/)の5.4 L V8、[正面](https://cdn-1.motorsport.com/static/img/news/hrtb12hr.jpg)と[側面上方](https://speednik.imgix.net/2023/03/2023-03-24_09-14-27_831633.jpeg?w=688&auto=format,compress)で左右の排熱隆起、広い顎、短い横長灯火、強い折れ線、3分割後灯を確認。室内には深いシェルシート、太いドア保護部、ロールケージ。|フードの隆起と肩を分け、後方の黒い帯の奥に灯体を収める。GT3専用公称寸法とEVOのスイッチ詳細は未確認。Dark Horse市販車の寸法は流用しない。|
|5 Ion|[Huracán GT3 EVO2](https://www.lamborghini.com/en-en/motorsport/motorsport-models/huracan-gt3-evo2)は後部V10、屋根吸気。前後の写真で中央の稜線、左右の折れた抜け、低いウインドウ、高い位置の2本出し排気、縦フィン。[広報室内写真](https://www.thenewsmarket.com/lamborghini-hurac-n-gt3-evo2---cockpit/a/87aaf203-f575-4469-ba27-84f9475b136a)と[操作部正面](https://www.lamborghini.com/sites/it-en/files/DAM/lamborghini/0_facelift_2025/motorsport/cars/gt3_evo2/volante_gt3_evo2_m.jpg)で上開きリム、左右のボタン、黄色い縁、固定表示器、巻線、右手操作盤を確認。|共通クーペの曲面を使わず前端からルーフに向けた直線と後部の切り口を作る。Super Trofeo EVO2 や市販STOと混同せず、GT3専用寸法と座席背面は未測定扱い。|

## 作業順と合格条件

1. Crestを先行。旧ボディ断面や頂点の変形ではなく、軸からの位置ごとに中央、折れ線、車幅、肩、ドア、裾を独立して設計した新しい面を作る。厚みのある開口をその表面へ投影。ボディとは別のキャビン基準と、着座位置に合わせた内装を設計する。タイヤ運動の拘束、基本的な穴加工・メッシュ生成関数、信号、ドライバーの骨格と装備の取付規約は再利用する。
2. 室内はゲームで実際に表示するUE部品に組み込む。静的な代用品と可動部を二重に表示しない。計器と手の重なり、助手席から見たコンソール・足元の空間、ケージ、前後の窓、運転中の頭部・腕・パドルを検査する。
3. フロント、側面、後方、斜め、運転席、助手席を実車と照合。輪郭、前後輪中心、ピラー、開口の縁、レンズ、排気、翼と取付部、シート・人体干渉を確認する。鏡面に見えすぎない塗装、繊維、樹脂、ガラス、金属を実光源下で区別。写真の陰影は焼き付けない。
4. 1車種60k～250k三角形。左右の対応、全開口への射線、灯火の前後関係、操舵・ストロークを振ったタイヤ、乗員の上方余裕、UEで24台生成・非有限値ゼロを検証。基準と同一カメラと条件でフレーム時間の悪化を確認。ビルドや変形の破綻を残さず、既存ショートカット版を最終判定に使う。
5. 先行車の取付規約と検証方法を確立してから残る4種を個別作成。単なる寸法差や色替えを新車と数えない。合格しない車種は既存版を残す。実測図、全周の写真、配線、室内裏面の不足は未検証として記載する。
