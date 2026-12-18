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
