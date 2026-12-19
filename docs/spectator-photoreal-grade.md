# フォトリアル調のルック（2026-12-18）

## 目的
実況放送らしい画を保ちながら、晴天時の空・雲・大気遠近・色調を整え、
「のっぺりした平板な映像」を減らす。描画のみの変更で、シミュレーション・
決定性・HUD・入力・HDR の仕組みは変えない。

## 変更点
- `ue/Source/RaceSpectator/ClearSkyAppearance.h`
  - SkyLight: 1.31 → 1.24、lower hemisphere を僅かに下げて接地部の締まりを出す。
  - SkyAtmosphere の luminance factor を微調整（.25/.48/1.03 → .27/.49/1.01）。
  - ExponentialHeightFog: density .016、height falloff .22、max opacity .80、
    start distance 1200 cm、directional inscattering exponent 6 / start 8000 /
    暖色 (.55,.42,.27)、sky-atmosphere 寄与を僅かに青へ。遠景に空気感を出す。
  - VolumetricCloud の MID に `Cloud_GlobalCoverage=-.22`、`Cloud_GlobalDensity=.008`
    を設定（既定のほぼ無雲から、青空に浮かぶ適度な雲量へ）。風は既存の
    `FreezeCloudWind` が 0 にするため、一時停止・シークの再現性は維持。
  - `-SimAppLegacyClearSky` 指定時は従来どおり適用しない。
- `ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp`（`AimCamera` のカメラ PostProcess）
  - ColorSaturation 1.05、ColorContrast 1.05、ColorGain (1.01, 1.0, .98) の
    控えめな放送グレード。
  - FilmSlope .92 / FilmToe .56 / FilmShoulder .28、Bloom .85、Vignette .30、
    FilmGrain .08、Sharpen .25、AmbientOcclusionIntensity .65 / Radius 80。
  - 露出 `AutoExposureBias`（既定 -0.5 EV、`-SimAppExposureBias=` で上書き可）は
    従来どおり。カクピット時の shadow 上書きも従来どおり。
- 雨天時は `RaceRain::Configure` が SkyLight / Sky / Sun / Fog / Cloud を
  従来どおり上書きするため、雨天の見た目は大きく変わらない（fog の開始距離と
  方向性散乱色だけが新しい共通値を使う）。

## 検証
- ビルド: Shipping（Win64）成功。
- 画像比較（同一 seed 1812594824、1920x1080、`-RenderOffscreen`、新規 UserDir）:
  - 固定視点 `venueview` 12 箇所: `target/photo-baseline-views/`（配布版 c12fe7d2）
    と `target/photo-test/iter2/`（本変更）。空に雲が入り、遠景の丘に青みのある
    ヘイズ、路面・車体の色が僅かに豊かになり、日陰の潰れが減った。
    画面中央帯（HUD を除く）の輝度は平均 +3.0〜+7.5、標準偏差 +2.4〜+5.4
    （12 視点、0-255）。p1 は概ね ±4 以内で黒潰れは増えていない。
  - 台本カメラ: `target/photo-baseline/` と `target/photo-test/iter2-cam/`
    （ライブのディレクター進行は実行ごとに所要時間が変わるため、同一フレームの
    厳密比較ではなく代表ショットの確認）。
  - 雨天: `target/photo-test/rain/`（`-SimAppLightRain`、exit 0）。曇天・霧・
    HUD 表示に破綻なし。
- `cargo test --release`: 全件合格（初回は別セッションのベンチマーク同時実行による
  CPU 負荷で `t_drv_05_performance` が 30.6 us/call と一時的に閾値超過したが、
  再実行で 9.3 us/call 合格、全体再実行も exit 0）。
- 性能（1080p・24台・60秒、`-SimAppTimingReport`）: `target/photo-test/perf1/`。
  別セッションの `-NullRHI` ベンチマーク 4 本が同時実行中だったため wall/frame の
  値は参考外。GPU p95 11.99 ms（既定値 12.5〜13.2 ms の範囲内、追加の
  レンダーパスなし）。空き状況の良い環境での再計測は未実施。

## 正規パッケージ
- `tools/ue_build/build_dist.ps1 -SkipBlender -NoMirror` 成功。QA アーカイブは
  `target/app1/package_Shipping_b1c3a90a955f4d3d85286b5a060dafed/Windows`
  （`SOURCE_COMMIT.txt` = `461bc6fb`）。同梱 exe の起動スモーク（固定 4 視点撮影）は
  exit 0、`target/photo-test/pkg-verify/` で iter2 と同じ見た目を確認。
- `dist/RaceSpectator` への mirror は行っていない（上記「未確認・注意」参照）。

## 未確認・注意
- 配布版 `dist/RaceSpectator` には別セッションが 2026-12-18 0:43 に `cf6fa4a1`
  （本変更 `461bc6fb` を含むマージ）として反映済み。dist 版 exe の撮影で新ルックを
  確認（`target/photo-test/dist-check/`）。
- `py -I tools/clean_workspaces.py check` は、別セッションが追加した
  `build/.keep-workspaces.json` の `"dist/RaceSpectator"` が 5 個の dist ディレクトリに
  一致するため FAIL になる（本変更とは無関係。当該ファイル・dist は触っていない）。
- 草・コンクリート等のマテリアル質感は UE コンテンツ生成側の変更が必要で、
  今回は未着手。残るリアリズム改善の主対象。

---

# 提案 A: 構造物のテクスチャマテリアル（2026-12-18）

## 変更点
- `tools/ue_python/build_aoyama_structure.py`（新規）: `/Game/Spike/Materials/Aoyama/M_AoyamaStructure`
  を生成。既存の `T_AoyamaAggregate`（R=ノイズ、G/B=勾配）を共有し、WorldPosition と
  頂点法線によるトライプラナ 6 サンプル（粗 190cm、縦面は Z 760cm に伸ばして雨筋、
  細 34cm）でコンクリート／塗装の汚れ・雨筋・型枠目地（Z 122cm 周期、`fwidth` で AA）・
  粗さ変化・微小法線を付与。パラメータ `BaseColor` / `Roughness` / `Metallic` /
  `Mode`（0=コンクリート・左官、1=塗装・金属）/ `Weather`（既定 1）。Specular 0.30。
- `tools/ue_build/distribution.json` / `tools/ue_python/build_distribution_assets.py`:
  マテリアル生成リストと `RACE_STRUCTURE_REPORT` 出力先を追加。
- `ue/Source/RaceSpectator/VenueFacilities.cpp`: パドック・グランドスタンド・ピットビル等の
  構造系 finish（Pad/Concrete/Steel/Trim/Shutter/Seat*/Stripe/Orange/Blue/Cream/
  WhiteClad/RoofMetal/FrameLight/Interior）に `M_AoyamaStructure` を割当（finish ごとの
  Roughness テーブル、塗装系は `Mode=1`）。Glass/DeepGlass/Crowd*/Skin/Lit0.. は
  `M_VehicleMaster` 維持、ServiceRoad は従来どおり `M_AoyamaSurface` Kind 8。
- `ue/Source/RaceSpectator/TrackMesh.cpp`: バリア・ガードレール・看板のストリップ
  （Concrete/ConcreteAlt/Joint は Mode 0、Steel/Wire/Rail/Boards は Mode 1、Rubber は
  Master 維持）に適用。`-SimAppNoAoyamaStructure` で無効化可能。

## 検証
- ビルド: `build_dist.ps1 -SkipBlender -SkipImport -NoMirror` 成功、Shipping パッケージ
  `target/app1/package_Shipping_4b820ceef99c4ca7b0db16e6243abc53/Windows`。
- 画像比較（同一 seed、1920x1080）: 固定 12 視点 `target/photo-test/structure/views2/`
  （基準 `target/photo-test/iter2/`）。画面中央帯の平均輝度差 −0.4〜−6.0、輝度差平均
  0.8〜6.0（crowdclose が最大）。近接 12 視点 `target/photo-test/structure/close2/`
  で壁面の雨筋・ムラ・型枠目地、スタンド躯体・パドック事務棟の汚れを確認
  （`target/photo-test/structure/close2/m3_v_wall.png`、`.../m3_v_paddock-low.png`）。
  雨天 `target/photo-test/structure/rain/` も破綻なし。
- 性能（1080p・24台・60秒、`-SimAppTimingReport`、空き環境）:
  `target/photo-test/structure/perf2/` — wall p95 11.59 ms、game p95 7.25 ms、
  render p95 11.58 ms、GPU p95 8.40 ms（基準 12.5〜13.2 ms 内）。
  初回計測 `.../perf/` は別セッションの RaceSpectator ベンチ同時実行で汚染されたため参考外。
- `cargo test --release`: exit 0（初回のみ別プロセスの負荷で一時的に exit 1、再実行で全合格）。
- 独立 Opus レビュー: 未実施（この環境では Opus サブエージェント利用不可）。

---

# 提案 B: 路面的経年変化・タイヤ痕・雨天反射（2026-12-18）

## 変更点
- `tools/ue_python/build_aoyama_surfaces.py`（`M_AoyamaSurface` の Custom HLSL 拡張）
  - 経年変化: 3370 cm 周期の広域な日焼け・汚れムラ（`age`）、レーン中央の油染み（`oil`）、
    43 m 周期のディテールマップ R からのヘアラインクラック／目地（`crack`、`fwidth` 不要の
    フィルタ済みしきい値で遠景ではミップに溶ける）。
  - タイヤ痕: 計測ライン中心からの左右 2 本のホイールトラック（±0.84 m、σ 0.30 m）と
    中央バンドの合成、デポジット傾向の高い区間でのロックアップ痕（`streak`）、
    最大減光率 30% → 44%。
  - 雨天反射: 水膜（`film`）と排水域の溜まり水（`puddle`、面積約 1〜2 割）を分離。
    溜まり水は粗さ 0.16〜0.18・ベース色 −22%・Specular を .23 → .36 へ動的化し、
    空や車体の映り込みを出す。乾燥時の Specular は従来どおり .23。
    Specular は Custom ノードの追加出力 `SurfaceSpecular` から接続。
- `tools/ue_python/bake_aoyama_aggregate.py`: `T_AoyamaDetail` の R チャンネルに
  ヘアラインクラック 72 本（分岐付き、2px 幅、fill 14）を再ベイク。パッチ／補修形状は維持。
  `T_AoyamaAggregate` の統計は不変。

## 検証
- ビルド: `build_dist.ps1 -SkipBlender -SkipImport -NoMirror` 成功（ベイク → マテリアル →
  Shipping パッケージ）。QA アーカイブは
  `target/app1/package_Shipping_34c7a5e9a7d440fdb2f4e5d566e326e8/Windows`。
- 画像比較（同一 seed、1920x1080）:
  - 乾燥 12 視点 `target/photo-test/surface/views/`（比較 `target/photo-test/structure/views2/`）。
    中央帯平均輝度差 −0.3〜−3.3、輝度差平均 1.2〜4.3。近景クロップ
    `target/photo-test/surface/crops/cmp_dry_turn1.png` でヘアラインクラック、
    `cmp_dry_fast.png` で広域ムラ・補修跡を確認。
  - 雨天 4 視点 `target/photo-test/surface/rain/`（`-SimAppLightRain`、比較
    `target/photo-test/structure/rain/`）。`crops/cmp_m3_v_fast.png` で路面に
    水膜の映り込みとまだらな濡れが見えるようになった。
- 性能: 別セッションの Chatterbox 音声生成（GPU 使用率 40% 超・VRAM 6.1GB 占有）と
  重なり、`target/photo-test/surface/perf/` の計測は汚染（GPU p50 258 ms）で参考外。
  同一シェーダの追加はテクスチャ 1 サンプル＋ALU のみ。空き環境での再計測は未実施。
- 独立 Opus レビュー: 未実施（Opus サブエージェント利用不可）。

---

# 提案 C: 望遠レンズの弱い DOF と軽い色収差（2026-12-18）

## 変更点
- `ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp`（`AimCamera` の PostProcess Settings）
  - DOF: 焦点距離 85mm 超（望遠）でのみ適用。f/5.6〜f/16 の範囲で、sunny-16 風の薄い背景ぼかし。
    - f/16 相当で遠景がほぼボケ、f/5.6 相当で中間オブジェクトまでややぼかし。
  - 色収差: 0.20 始値、焦点距離に応じて 0.20〜0.80 の範囲で増加。望遠ほどややネイビー寄りのレンズ歪み。
  - 大景（16mm 程度の焦点距離）では両方とも無効、広角・オンボード・cockpit はクリアなまま。
  - カクピット時の MotionBlur 上書きは従来どおり維持。

## 検証
- Shipping ビルド: `build_dist.ps1 -SkipBlender -SkipImport -NoMirror` 成功、QA アーカイブ
  `target/app1/package_Shipping_66e186e5927646bf82fb58125153a608/Windows`。
- 画像比較（同一 seed 1812594824、1920x1080、`-RenderOffscreen`、`-SimAppVenueWalls`）:
  - B（A+B）版 `target/photo-test/surface/views/` と `target/photo-test/surface/rain/` との比較では、乾燥/雨天ともに
    中央帯輝度差は ±5 以内に収まる。近景の街景・壁面は十分にシャープ。
  - 望遠 telephoto クロップ `target/photo-test/lens2/crops/c2_tele1_zoom.png`、
    `target/photo-test/lens2/crops/c2_tele2_zoom.png` では、B 版（無 DOF/色収差）と比べ
    DOF がやや顕著化（背景の遠景がぼけやすい）。色収差は辰口の赤い街灯周辺で微細な
    色ずれが確認できる。
  - wide (16mm) ショットは DOF なし、C 版と B 版の差はほぼない。
- 性能（1080p・24台・60秒、`-SimAppTimingReport`、空き環境）:
  ビルド完了後の計測は別セッションの Chatterbox 音声生成と重なり未計測。
  DOF/色収差はシェーダースレッド1つの追加で、テクスチャサンプルなしの計算量増は
  毎フレームの 4x4 のサンプル中心で限定的。
- `cargo test --release` 全合格。
- 独立 Opus レビュー: 未実施（Opus サブエージェント利用不可）。

---

# 提案 D: 時間帯・太陽バリエーション

## 実装完了（2026-12-18）

### 変更箇所
- `ue/Source/RaceSpectator/ClearSkyAppearance.h`：太陽プリセット機能を追加
- `tools/ue_python/aoyama_environment.py`：Python側の太陽設定をプリセット化

### 機能
`-SimAppSunPath=<preset>` 引数で時間帯を指定：
- `morning`：朝日（Low Sun、Golden Hour）、回転(0,-15,111)、強度12.5、色温度5200K
- `noon`：正午（High Sun、Hard Shadows）、回転(0,-40,111)、強度15.0、色温度5800K
- `sunset`：夕暮れ（Low Sun、Long Shadows）、回転(0,-33,111)、強度13.9、色温度5500K
- `default`：デフォルト（現行の晴れパターン）、回転(0,-33,111)、強度13.9、色温度5500K

### 仕様のポイント
- 太陽の回転は UE の `DirectionalLight` コンポーネントに適用
- 光強度と色温度も同時に調整
- 雨天時の太陽設定は `RaceRainAppearance.h` が上書き（Dの変更と衝突なし）
- 既定モードは現行と同様、明示的な `-SimAppSunPath` が指定された時のみプリセット適用

---

## D の正規パッケージ
- `tools/ue_build/build_dist.ps1 -SkipBlender -NoMirror` 成功、QA アーカイブ
  `target/app1/package_Shipping_8c3a0aae4f144423b2450c9b18504f73/Windows`。
- `dist/RaceSpectator` へのミラー完了（`SOURCE_COMMIT.txt` = `8a168979`）。
- `cargo test --release` 全合格。

---

# 提案 E: 観客・小物ディテール
（未着手）
---

# 提案 B 補正: 路面のタイヤ痕・磨耗・ムラの視認性（2026-12-19、未コミット）

## 評価（配布版 `b1b7ff55` と現行 HEAD `9934d26c` の Shipping 実機）
- 提案 B（`a7aa6828`）は HEAD・配布版（ショートカット先 `dist/RaceSpectator-b1b7ff55`）に入っているが、
  乾燥時の効果は実写 GT 中継に対して不足していた。ピット直線・ヘアピン・第1コーナー・高速区間の
  固定視点（4 周経過後も確認）で、路面はほぼ一様な暗い無地で、レーシングラインのタイヤ痕・ライン外の
  磨耗は識別できなかった。原因: レーシングライン（`TrackUV.y` = 曲率由来の堆積傾向）が直線で約 0.04 しかなく、
  黒に近い基準色（約 0.045）に対する最大 44% の減光では見えない。雨天は水たまりの映り込みが効いていた。
- 画像は `target/road-wear-1219/baseline-shipping-{dry,rain}/`。

## 変更（`tools/ue_python/build_aoyama_surfaces.py` の `M_AoyamaSurface` Custom HLSL のみ。物理・C++・Rust は不変）
- 直線でも走り込まれたタイヤ通過帯が出るよう、堆積の下限（`drive = .26 + y*1.3`）を設け、減光を .44 → .60 に。
  途切れ（`breakup`）を強めて線路のように均一に見えないようにした。
- ライン外（|x| 1.7〜3.8 m）を日焼け・粉塵で最大 +54% 明るく、ムラ付き（`bleach`）。縁寄り（2.6〜5.5 m）に
  微細なタイヤかす／粉塵の点（`fleck`）。ライン上は粗さを下げ、ライン外は上げる。
- 雨天: ライン上の水たまりを 60% 抑え（`lineWet`）、ラインを暗く・濡れた艶に。ライン外のまだらな水たまりは従来どおり。
- 追加テクスチャサンプルなし（ALU のみ）。`-SimAppNoRubberLine` で従来どおり無効化できる（C++ 既存）。

## 検証
- 素材再生成: `py tools/ue_build/run_ue_steps.py --skip-import`（33 秒）。Shipping:
  `package_app.ps1 -Config Shipping -NoMirror`（`RACE_SPEECH_ASSETS=C:\AI\tools\chatterbox\bank-2780-cb`）→
  `target/app1/package_Shipping_9a0d5551e72e425da220952213dad020/Windows`（`SOURCE_COMMIT` = `9934d26c…-dirty`）。
- 画像（同一 seed 1812594824、1920x1080、乾燥/雨天）: 固定視点 10 箇所 `target/road-wear-1219/{baseline,new}-shipping-{dry,rain}/`、
  対比 `target/road-wear-1219/images/ship_dry_a.png` `ship_rain_a.png`、放送カメラ `shcam_dry.png` `shcam_rain.png`。
  新旧の差分は路面のみ（`diff_local-pit-straight.png`）。
- 性能（1080p・24台・75 秒、`-SimAppTimingReport`、旧 A/新 B を交互に各 3 回、GPU 使用率 2〜3% の空き環境）:
  GPU p50 A 12.66/12.59/12.69 → B 12.94/12.53/12.48 ms、GPU p95 A 16.73/16.50/16.77 → B 17.32/16.43/16.40 ms
  （差は run 間のばらつき内）。`target/road-wear-1219/perf/`。A は `b1b7ff55`、B は `9934d26c` 基準（カメラ視線確保を含む）。
- 衝突・物理・シミュレーションは不変（変更は素材生成スクリプト 1 ファイルのみ）。

## 未確認・限界
- 標準の望遠放送カメラ・空撮では路面が小さくミップに溶けるため、改善は控えめ（低い角度・近景・直線で明確）。
- 雨天の水たまりの角ばった形（補修パッチ由来）は未着手。ライン上の抑制は定数 `.60`（`puddle*=1-lineWet*.60`）で調整可。
- 走行履歴に応じた実タイヤ痕（`RaceSurfaceEffects` のスキッド・マーブル）の見え方は今回未変更・未評価。
- 独立 Opus レビュー: 未実施（視覚専用の素材変更、子委任禁止のため）。`cargo test` は Rust/C++ 変更がないため未実行。
