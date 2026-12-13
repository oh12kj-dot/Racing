# AX-26 / Formula Sprint（プレビュー）

開始画面の **F / FORMULA AX-26** をクリックするか、F キーで開始する。
Aoyama Ring、同じシャシーの24台、ドライ5周、スリック、ピットなし、接触ダメージなし。
5 / 8 キーと既存の2枚のカードは従来のGT3用。上段の天候・ダメージ選択もGT3にだけ適用する。
I キーは単座の車内視点。前方中央の支柱はヘイローの一部。

## 比較対象と設計の境界

公式車、チーム、ロゴ、計測データを複製したものではない。実物の寸法とレイアウトを観察し、
既存の架空ドライバーと配色を使う独自のシングルシーターを制作した。

- [FIA 2026年規則の発表資料](https://www.fia.com/news/new-era-competition-fia-showcases-future-focused-formula-1-regulations-2026-and-beyond)
  と [Mercedes-AMG 2026 W17 技術仕様](https://www.mercedesamgf1.com/f1-w17-2026-technical-specifications)
  から、全幅1.90m、ホイールベース3.40m、18インチリム、8速、露出した前後輪とアームを採用。
  AX-26 は全長5.40m、車重788kgの架空設定。公表重量、認証や競技規則への適合を主張しない。
- [Silverstone 実車写真](https://www.mercedesamgf1.com/news/in-pictures-the-best-images-from-silverstone-2026) の
  M611988（斜め前の全景）、M613295（斜め前から側面）、M611895（ヘイローと吸気口）を参照。
  同じ方向からUE Shippingを確認し、最初の造形からヘルメットの高さ、側面吸気リップ、前翼の段差、
  手首とステアリングの追従を補正した。参照画像の配布・テクスチャ化は行わない。
  撮影レンズや車体は同一ではない。実車より外板・タイヤ側面・ミラー・グローブの細部は簡略で、
  全開口の流路、独立して動くアームの物理拘束、部品単位の破損や実車と同じ反射は未再現。

## 実装と制約

- `assets/vehicles/formula_x.spec.json` は質量・重心、前後トレッド、前後幅の異なるタイヤ、空力、
  サスペンション、制動、8速RWD、回転数とトルクを個別定義する。出力・空力は推定。
  電力回生・配分、アクティブエアロ、公式ピット規則、チーム差は未実装。
- 既存のAPPプリセットで混走なし、AX-26の同梱仕様と一致する場合だけ車両パラメータから
  走行速度プロファイルを組み直す。改行コード差は許容するが、車両仕様を書き換えた場合はDLLを再ビルド。
  ルート・交通判断・実況・ラップ計時は共用。単座専用の隊列AIや個別タイヤ接触判定にはしていない。
- `FormulaGrid` は既存マップのGT3モデルを非表示にし、車体、前後多段翼、露出サスペンション、
  床板、ディフューザー、座席、ヘイロー等をゼロから構築する。車輪は4つの物理姿勢を直接使用。
  上腕・前腕は手の位置に合わせ、操舵角は前輪の車軸から、ギアとLEDは記録のギアと回転数から得る。
  V6の合成音は専用のパルス・フィルターと12,200rpm上限を使う。コンプレッサー等の音源経路は共用。
  音響は実録の再現ではない。既存のレベル／マテリアルの再Cookは不要だが、旧DLLの流用は不可。

## 再現確認

```powershell
cargo build --locked --release -p sim-ffi
cargo test --locked --release -p sim-session --lib
python tools/ue_build/test_distribution.py
python -I tools/ue_build/app_race_check.py --dll target/release/sim_ffi.dll --formula --seed 1812594824 --max-minutes 10
python -I tools/ue_build/app_race_check.py --dll target/release/sim_ffi.dll --formula --seed 42 --max-minutes 10
python -I tools/ue_build/ref_digest.py --setup app --preset 2 --mixed 3 --seed 1812594824 --ticks 2400 --mode frames --passes
```

5周の判定はスタート時の初回通過を除き、先頭の6回目の通過から各車の次回通過まで。
会場壁を有効にしたRelease DLLで両seedとも24台全車6回以上通過、8速到達、非有限値・DNF・ピット各0。
最高速311.20 / 311.18 km/h、最速周66.27 / 66.20秒、追越6 / 1回。結果はこのコースでのシミュレーション値。
GT3の車体姿勢は比較元a7d016cfと上の2,401フレームのハッシュが一致（0x0d7a2914a04f0943）。
全条件のGT3同一性を保証するものではない。

Shippingで `-SimAppVenueWalls -SimAppEnableBroadcastIntro -SimAppRaceMenuTest=formula-click` と
`formula-key`、従来の `5-click` を使用。スクリプト時だけ `-SimAppFormula` で直接選択できる。
`venueview:formulafront`、`formulaside`、`formularear`、`formulapod`、`formulaeye` で先頭グリッド車を観察。
上記の最初のseedでは13.283秒付近、左右前輪の平均操舵角が約6.30度、5速で、
車載から操舵・LED・シフト表示を確認可能。通常の観戦時はこれらの検証専用カメラを必要としない。
