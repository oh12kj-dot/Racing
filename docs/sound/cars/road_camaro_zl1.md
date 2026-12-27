# Chevrolet Camaro ZL1 1LE

LT4 は 6.2 L のクロスプレーン V8。全体では720°に8回、90°ごとに点火する。吸気の過給は容積1.7 Lの Eaton R1740 TVS。GM公称の過給機の最高回転数は20,000 rpm。4ローブの通過音では、実車の上限付近で 20,000 × 4 ÷ 60 ≒ 1.33 kHz が比較の目安。

- [GM LT4 仕様](https://poweredsolutions.gm.com/products/engines/lt4-engine)
- [GM の4ローブ仕様資料](https://www.corvettesofcentralindiana.com/uploads/5/4/5/2/5452906/lt4_-_z06_engine_specs.pdf#page=13)

現在のアプリでは 720° で30周期の成分を足している。クランク1回転あたり15次で、6,400 rpmでは1.60 kHz。ローブ通過を仮定した文献値より高いので、最初の候補は720°で25周期（12.5次）とする。プーリー比の概算は 20,000 ÷ 6,400 = 3.125。公称過給機上限を使った推定で、純正 1LE のプーリー寸法と実車録音の追跡で確認する。シミュレーションの回転数・変速・過給機音量の値は変更しない。

- [Chevrolet の ZL1 1LE Nürburgring 車載](https://www.youtube.com/watch?v=5_xrAMCYlCo)
- [TheTopher の純正候補 6MT 車載](https://www.youtube.com/watch?v=LUJaTj8BcrE)

調整前後の車内30秒で同じ69窓（4,800〜6,200 rpm、開度0.45超）を比較。点火4次を基準とすると、12.5次は −27.79 から −24.62 dB、15次は −20.63 から −22.33 dB。同条件の高負荷実車音での合否は保留。アプリ録音の最大開度は0.696で、開度0.8以上の判定には使わない。
