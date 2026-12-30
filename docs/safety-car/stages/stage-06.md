## 第6段: 全体の確認
1. このうち差分が触れたものだけ（cargo test --release の全部・clippy・fmt は CI）: ダイジェスト 7 種（off）、cargo test --release の全部、clippy、fmt、WASM とネイティブの一致を 1 回。
2. 中立化 on の一括の測定を 1 回: Formula・GT3・Road の 5 周を各 8 seed、GT3 と Road の 8 周を各 4 seed、雨を各 2 seed（走行の作業のスイッチが master にあれば、製品と同じ設定で）。合格の基準 2〜9 の表。中立化が出なかったレースも数える。
3. UE のビルドと、作業フォルダ用のパッケージ（target\app1\package_*。ショートカットは変えない）で、中立化が出る seed の 5 周を 1 本、画面と実況が出ることを確かめる。
4. 結果の文書 docs/safety-car/YYYY-MM-DD/RESULTS.md、HANDOFF.md の節、TODO.md（残り、KJ が決めること）、docs/stopped-car-on-track.md の 2 節（範囲外だった SC と VSC）に「この作業で引き受けた」と書く。
5. 報告して止まる。製品のプリセットで on にするかは KJ が決める（on にすると、製品のダイジェストは設計どおりに変わる。その値も報告に書く）。

