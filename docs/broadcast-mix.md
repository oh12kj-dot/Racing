# 放送クリップのミックス仕上げ（2026-12-18）

`tools/ue_build/master_broadcast.py` が、放送クリップ（`radio=false`）に presence/air の EQ（3.2 kHz +1.2 dB、5.2 kHz +1.5 dB、7 kHz 以上のシェルフ +1.5 dB）、ソフトリミッター、true-peak −3 dBTP の上限をかける。無線は変更しない。長さ・ファイル名・manifest は同じ。

実測（バンク 2780、放送クリップ 1496 本）:

| 項目 | 処理前 | 処理後 | 基準（改善計画 Phase 1） |
|---|---|---|---|
| 4 kHz 以上のエネルギー比（平均） | 4.5% | 7.1% | 4–8% 合格 |
| true peak 最大 | −1.96 dBTP | −3.00 dBTP | −3 dBTP 以下 合格 |
| クリップ RMS（平均 / p5–p95） | −15.3 / −16.2…−13.7 dB | −15.1 / −16.0…−13.6 dB | クリップ間のばらつきは元から約 2.5 dB で変更なし |

手順: `render_broadcast_intonation.py` の出力（`bank-2780-cb`）に `master_broadcast.py --bank ... --out bank-2780-mx` を実行し、`RACE_SPEECH_ASSETS` に指定してパッケージする。

未確認: 耳での確認。ゲーム内のダッキング（声がエンジンより 8 dB 以上大きいこと）、LRA、統合ラウドネスは、参考音源とステム出力がないため測っていない。ゲーム内のミックス処理は変更していない。
