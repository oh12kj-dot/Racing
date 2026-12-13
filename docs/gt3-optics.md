# GT3 ライトの造形と実車との差分

実車の写真は比較専用で、ゲームには含めない。下記は形状の観察結果。奥行き、ガイド断面、発光量はモデル上で調整した値で、実車の設計値・測光値ではない。

|車種|参照と見比べた部分|新しい主灯／尾灯|
|---|---|---|
|Crest|[AMG GT3](https://customerracing.mercedes-amg.com/en/mercedes-amg-gt3) の正面斜めと後側面|輪郭を回る細い導光帯と独立した横並びの投光部／反った細い帯と下側の分割素子|
|Flare|[911 GT3 R MY26](https://racing.porsche.com/en-US/cars/911-gt3-r-2026) の斜め前・真後ろ|暗い楕円の中に四つの光学部／中央から端まで連続する細い帯。以前は塗装とケースに一部隠れた|
|Ridge|[M4 GT3 EVO](https://www.bmw-m.com/en/fastlane/motorsport/race-cars/bmw-m4-gt3-evo.html) のレース仕様|斜めに立つ黄系ガイドとプロジェクター／外側に折り返す複数の線。黄色は比較した写真に合わせた色で、全仕様共通ではない|
|Mesa|[HRT #64](https://cdn-1.motorsport.com/static/img/news/hrtb12hr.jpg) と [Ford](https://www.fromtheroad.ford.com/us/en/articles/2025/an-evolutionary-step-for-the-mustang-gt3)。後部は[開発車の写真](https://www.fordmuscle.com/news/30-plus-images-of-the-all-new-mustang-gt3-on-the-track/)も参考|横長のマトリクスとグリル内の補助灯／3本の折れ線。開発車と現行の細部の一致は未確認|
|Ion|[Huracán GT3 EVO2](https://www.lamborghini.com/en-en/motorsport/motorsport-models/huracan-gt3-evo2) と発表写真の[前](https://images.evo.co.uk/evo/2022/04/Lamborghini-Hurac%E2%80%A0n-GT3-EVO2_1_sow3fe.jpg)・[後](https://images.evo.co.uk/evo/2022/04/Lamborghini-Hurac%E2%80%A0n-GT3-EVO2---Studio-%2810%29_om2kam.jpg)|くさび形に合わせて折れる光路／Y字状に枝分かれする帯|

## 実装・範囲

- 前：実ボディを開口し、成形ハウジング、反射器、凸レンズ、ガイド・縁、透明な外カバーを別の面で作った。光源は昼間の常時点灯表現。照射の切替や新しい操作項目は設けていない。
- 後：曲面マスクの縁を車体に戻した。スモークカバーの内側の立体導光帯だけを既存のブレーキ入力で変化させる。リアの外板自体を全面的に切ってはいない。
- GLBの既存パーツ名を維持。Unreal側ではカバー・金属・発光部で材質を分け、露出・物理・動的ライト数は変更しない。透明材のため描画負荷は三角形数だけでは評価できない。
- Blenderのワークベンチは接合確認用。発光・透過・反射・光量の判定はパッケージ版で行う。

## 検証の再現

対象5台のGLBを書き出し、ルートから以下を実行する。過去版を測るときだけ光学検査に --report-only を追加する。

    python tools/blender/check_gt3_optics.py build/vehicles
    python tools/blender/check_gt3_coachwork.py build/vehicles
    python tools/blender/check_gt3_greenhouse.py build/vehicles

前後で各512点を光軸方向の投影面積に従って決定的にサンプル。カバーまで最小1mm、中央値は主灯10mm・尾灯3.5mm以上、塗装と枠による遮蔽ゼロ、反射器の縁による重なりは2%以下を基準とする。グリルとダクトの補助灯は主灯のカバー外なので含めない。斜め視点および連続面全体の保証ではない。

初回候補では5,120点すべてにカバーがあり、車体・枠の遮蔽なし。反射器による端の重なりは前2,560点中20点。主灯の隙間の中央値は12.70～20.72mm、尾灯は4.06～4.80mm。旧Flareの尾灯では512点中67点がケース、21点が塗装で遮られた（重複し得る）。パッケージ版で5車種の前・後・制動中の計15枚を別に確認した。特に暗部の投光部はまだ白飛びしやすい。

## 実写に近づける残課題（優先順）

1. グリル、排熱の羽根、ドアの取っ手の支持。側面からの影が部品から離れる。ボディ肩や前輪アーチと灯体のつなぎ目に出る法線のうねり。
2. 面の広い後端とガラス周りの反射、黒つぶれするグリルの奥、実映像と同一露出・角度での点灯と制動時の明暗差。
3. 塗装・カーボン・ゴムの微細な粗さ、パネルの折り返しと留め具。現時点で実写同等とはみなさない。

Windows版では旧版と新版で同じ5つの制動フレーム・ペダル値に一致し、24台すべてで制動連動を確認。走行DLLは既存版と同一。
