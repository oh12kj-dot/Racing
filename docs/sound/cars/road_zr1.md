# Chevrolet Corvette ZR1 C8

LT7は5.5 LのフラットプレーンV8、ツインターボ。点火は720°に8回、90°等間隔。シミュレーションのリミッターは8,000 rpm。用いる参考は、量産車と開発車を区別する。

- [Chevrolet 2025 ZR1 発表資料](https://news.chevroleteurope.com/en/chevrolet/newsroom.detail.html/Pages/news/eur/en/chevrolet/2024/0725-zr1.html)
- [Car and Driver の LT7 と変速機の解説](https://www.caranddriver.com/news/a61690387/2025-chevrolet-corvette-zr1-lt7-engine-details/)

Car and Driver の Milford 走行で4速、89〜115 mphの全開区間を確認した。タイヤの公称寸法、ギア比と点火4次の近傍を照合し、アプリの4速・開度0.8以上の対応窓を抽出した。開発車の比較では、実車のスペクトル重心は約570 Hz、アプリは約1,799 Hz。実車側で点火4次より低い広帯域成分が強く、車内の吸排気成分と風・路面の寄与を分離できない。

暫定調整は同じ7窓で実車側が弱かった点火4次の倍音に絞る。中央値は8次が実車−16.5／基準−4.5 dB、12次が実車−23.2／基準−10.6 dB。Low 601→410 Hz、High 1470→900 Hz、Damping 0.82→0.38を候補とする。点火間隔や風の成分はこの録音から推定しない。目標値は開発車1本に基づく暫定値で、量産車との差は未確認。

Development の4速・約6,298 rpm・負荷0.91の同時刻27窓では、8次は−4.64→−8.79 dB、12次は−10.69→−18.69 dB。点火倍音は参考側へ移動した。重心は1,816→1,887 Hzで、開発車との差は拡大した。次に重心を調整する場合は、環境音と機関音を区別できる量産車側の区間を根拠にする。録音と比較窓は `target/sound/road/roster-candidate-06/captures/road/road_zr1/`。

- [Car and Driver の開発車同乗映像](https://www.caranddriver.com/news/a61675499/2025-chevy-corvette-zr1-ride-200-mph-video/)
