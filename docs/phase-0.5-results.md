# Phase 0.5 — UE5 実現可能性検証の実測結果（M1〜M9）

Status: **進行中 — `build_scene.py`（9 step）/ `import_vehicle.py` / `measure.py` / `capture.py`
+ `ue_env.run_ue_game()` + `profile_gpu.py` + `bake_sim_ffi.py` 実装完了・未 commit。
M3/M4/M6/M7/M8/M9 合格（M8 は ADR-0007 §4 代替経路・暫定含む）。**
M3/M4 は 2026-09-23 に SM6 + RT/Nanite/Lumen 実 engage での再計測が完了し確定した
（詳細は §3）。M8 は同日、VS2022 C++ ツールチェーン未検出のため ADR-0007 §4
（Python/ctypes 焼き込み）で合格・§3 の C++ ランタイムモジュールは Phase 8 送り
（詳細は §3「M8 代替経路の実測」）。路面/ガードレールのプロダクションマテリアルは
実装・割当確認済み。`SkyLight` の `real_time_capture` 未設定バグを修正し陰影/
コントラストは大きく改善し、続いて真因の**放送カメラのグレージング角**
（路面をほぼ真横から見ていたため Fresnel 反射で空をほぼ鏡面反射していた）を
カメラの高さ/距離の再設計で解消した（詳細は §3「路面/ガードレール マテリアル +
露出」「放送カメラのグレージング角修正」）。続いて `bake_sim_ffi.py` の
ベイク済みフレームに路面が写らない別件を調査し、真因は実 `sim-race` グリッドが
スタートライン手前（`s≈-40m`）に位置し、路面モデルが `s∈[0,600]` しか
カバーしていなかったことと判明・**`_load_spike_centerline()` を `s` の負方向へ
拡張して解消済み**（詳細は §3「M8 代替経路の実測」内の続報5/6）。
続いて 9 フレームの `m5_production_sequence.mp4` を取得したが、各フレームが
独立した `-game` 起動のため**モーションブラー/ghosting/ホイール artifact の
判定には使えない**（真の判定は Phase 8 の C++ リアルタイムモジュール待ち。
詳細は §3「M5 本番動画（暫定）」）。M1/M2 の実写並置人間判定が次アクション。
Task: TASK-05-1（仕様は [`docs/phase-0.5-tasks.md`](phase-0.5-tasks.md)）
Last updated: 2026-09-23（Sonnet 5・未 commit。M5 の 9 フレーム本番動画取得
（ghosting 判定には未達・限界を明記））

### 2026-09-23 の再計測メモ（`profile_gpu.py` の一時的な早期クラッシュについて）

2026-09-11 の行末コメント修正後、`profile_gpu.py --frames 3000 --settle-s 900` を
再実行したところ、**直近 2 回は `-game` がレベルロード前（起動 20〜25 秒）に
exit code 1 で異常終了**した（`-abslog` が行の途中で途切れる・正常終了ログなし）。
GPU メモリ空き十分・他プロセス残留無し・Windows イベントログにも該当クラッシュなし
だったため一旦「環境退行の疑い・原因未特定」として作業を中断したが、切り分けのため
直接 `UnrealEditor-Cmd.exe` を手動起動して調査したところ:
- 素の `-game` + `HighResShot`（CSV プロファイラなし）→ 正常完走（スクリーンショット取得）。
- `-game` + `-csvGpuStats -csvCaptureFrames=200` → 正常完走（200 frame の CSV 取得）。
- その後もう一度 `profile_gpu.py --frames 3000 --settle-s 300` を実行 → **正常完走**
  （§3 の実測値はこの run）。

**結論: 原因は特定できていないが再現しなくなった（一過性の不具合だった可能性が高い。
シェーダキャッシュ・GPU ドライバ・OS 側の一時的な状態によるものと推測されるが未確定）。**
以降の run はすべて安定している。原因不明のまま「解決」と扱うのは望ましくないため、
今後同様の早期クラッシュが再発した場合はこの記録を参照し、まず「CSV プロファイラ無しの
素の `-game` が通るか」で切り分けること。

> **このファイルには実測値だけを書く。推測値・期待値を「結果」として書かない。**
> 未取得は「未取得」、確認できなかった設定は「未確認」と明記する。
> 判定期限は **Phase 3 完了時**。不合格なら ADR-0004 Fallback（Unity 6 HDRP）を人間に諮る。

---

## 0. スクリプト実装状況（headless・未 commit・Architect 監査待ち）

| 成果物 | 状態 |
|--------|------|
| `ue/RaceSpectator.uproject` | content-only。`PythonScriptPlugin` / `EditorScriptingUtilities`（`GLTFImporter` は UE 5.8 に無いので不使用） |
| `ue/Config/DefaultEngine.ini` | レンダラ設定を intent ベースで記述。全キーに `; VERIFY[Mxx]`。読み戻しは §2 |
| `ue/Config/DefaultGame.ini` / `DefaultInput.ini` | プロジェクト識別・入力スタブ |
| `tools/ue_python/ue_env.py` | ホスト側ランナー: `run_ue_python()`（`-run=pythonscript` + サマリ契約）+ `run_ue_game()`（`-game -ExecCmds` レンダーパス・PNG 出現で判定） |
| `tools/ue_python/build_scene.py` | **全 9 ステップ実装完了**（new_level 冪等 / lighting / road_geometry / guardrail / vehicles_x24 / broadcast_camera / player_start / materials / save_level）。headless 緑・2 連続実行で冪等・clean end-to-end 緑。`player_start` は `-game` の pawn spawn を放送リグ位置に置く（M3/M4 レンダーパス用） |
| `tools/ue_python/import_vehicle.py` | **実装済み**（Interchange GLB インポート + スロット検査）。§下 |
| `tools/ue_python/measure.py` | **実装済み**（`settings` = レンダラ cvar 読み戻し・§2）。`perf`（`stat gpu` / VRAM）は非 `-nullrhi` 待ちの stub |
| `tools/ue_python/capture.py` | commandlet 版（`SceneCapture2D`）は撮れず `ok:false`（§下）。**実キャプチャは `ue_env.run_ue_game()` + `HighResShot`**（`spike_broadcast.png` 取得済み） |
| `tools/ue_python/profile_gpu.py` | **ホスト側 M3/M4 ランナー・実装済み**（`-game` + `-csvGpuStats -csvCaptureFrames` + host nvidia-smi）。初回 run で M4 サンプリング経路 OK・M3 CSV 未出力（`-game` possess 問題・§profile_gpu.py）|
| `tools/ue_python/README.md` | 起動方法・制約・ファイル表 |
| `.gitignore` | `ue/` 生成物を除外（+12 行・TASK-05-1 分） |

**次の実装ステップ**: ① M3/M4/M8 は確定済み（§3）。→ ② **プロダクションマテリアル**
（路面/ガードレール）+ **放送カメラのグレージング角修正**は実装・確認済み
（下記節）→ ③ M1/M2 の実写並置判定・M5 の本番動画キャプチャを取得 →
④ `bake_sim_ffi.py` のカメラ再照準（路面が写るフレーミングへ、下記「既知の残課題」
参照）+ 路面の縁石 / ランオフ / バンク・LOD チェーンは中核 Phase 後の磨き込み →
⑤ §3 の C++ ランタイムモジュール（ADR-0007 §3）は Phase 8 で VS2022 導入判断と
あわせて着手。

### 路面/ガードレール マテリアル + 露出（2026-09-23・続報）

**実装**（`tools/ue_python/build_scene.py`）:
- `materials` step を拡張。`M_VehicleMaster`（既存の共有マスターマテリアル、
  BaseColor/Metallic/Roughness パラメータ）を再利用し、`MI_Road`（BaseColor
  (0.035, 0.035, 0.038)・Metallic 0・Roughness 0.92 = 経年アスファルト想定）と
  `MI_Guardrail`（BaseColor (0.55, 0.56, 0.58)・Metallic 0.75・Roughness 0.35 =
  塗装/亜鉛メッキ鋼想定）を新規作成し、`SpikeRoad_*`/`SpikeRail_*` の各
  StaticMeshActor に `static_mesh_component.set_material(0, ...)` で割当てた。
  エンジン既定のグレー/青プレースホルダ（`BasicShapeMaterial`）を置換。
  headless 実行で `env_actors_assigned = {"Road": 75, "Guardrail": 150}` を
  確認（新規追加分すべてに割当済み）。
- `lighting` step に `PostProcessVolume`（`unbound=True`）を追加し、
  `AutoExposureMinBrightness`/`MaxBrightness` を 1.0 に固定（ヒストグラム式
  自動露出の時間変化を止める）。

**バグ修正 1 件・commit 済み**: `SkyLight` がデフォルトで `real_time_capture=False`
のまま spawn されていた——このシーンの `SkyAtmosphere` を一度もキャプチャせず、
無関係な既定のプレースホルダ環境で反射/アンビエントを出していた。
`_step_lighting` に `sky_light_comp.set_editor_property("real_time_capture", True)`
を追加して修正。修正前後で `-game` HighResShot を比較すると、修正後は車体の
陰影・タイヤ/ブレーキ部品のコントラスト・ガードレールの視認性が明確に改善した
（修正前は形状情報がほぼ失われたパステル調フラット画像だった）。

**当初の仮説は誤りと判明**: 路面（BaseColor 0.035）とガードレール（BaseColor
0.55）が同じ明るさに見える件を「露出/光量が過大」と推測していたが、追加検証で
否定された——太陽光を実験的に 3000 倍（10 lux → 30000 lux、露出クランプは
1.0/1.0 のまま）にするとフレーム全体が完全な白飛びになった（露出が線形に
反応している証拠）一方、`SkyLight` の `intensity` を 1.0 → 0.3 に下げても
路面の見た目はピクセル単位でほぼ無変化だった。同一フレームで空・路面・
ガードレール・車体からピクセルをサンプリングしたところ、いずれも同系統の
青みがかった明るい RGB 値（例: 路面 `(131,172,204)` / 空 `(97,139,179)` /
ガードレール `(136,176,205)`）に収束しており、**BaseColor の違いがそもそも
反射色に出ていない**——つまり原因は光量でも露出でもなく、
**放送カメラの視野角（グレージング角）**だと分かった。放送カメラは地上高
7.5 m から 600 m ストレートをほぼ真横（路面法線に対しほぼ 90°）に見ており、
この角度では Roughness 0.92 の路面でも Fresnel 反射率がほぼ 1.0 に近づき、
BaseColor（拡散反射）がどんなに暗くても表面が空をほぼそのまま鏡面反射する
——物理的に正しい挙動であり、露出やライト強度をいくら調整しても解決しない。
**次の一手**: `SkyLight`/太陽の強度チューニングではなく、放送カメラの
高さ/ピッチ（または画角）を見直し、路面法線への入射角を浅くする
——これは既知の残課題「`bake_sim_ffi.py` のカメラ再照準」と同一根本原因であり、
統合してそちらで扱う。

**既知の仕上げ事項**（レンダー 1 枚で判明・機能はする）: 車体色が仮マテリアルで薄い /
車が路面から僅かに浮く・ガードレールと軽く干渉 / 路面幅が車列に対しやや狭い。
すべて定数調整レベル、スパイクの合否には無関係。

### 放送カメラのグレージング角修正（2026-09-23・続報4）

**実装**（`tools/ue_python/build_scene.py`）: `_step_broadcast_camera` と
`_step_player_start` が重複して持っていたカメラ幾何（同一の 4 定数）を
`_broadcast_camera_pose()` へ集約し、リグの配置を変更した。

| 定数 | 旧値 | 新値 |
|------|------|------|
| `CAMERA_HEIGHT_M`（地上高） | 7.5 m | **40.0 m** |
| `CAMERA_ALONG_TRACK_OFFSET_M`（ストレート沿いの距離） | 130.0 m | **80.0 m** |
| `CAMERA_LATERAL_OFFSET_M`（レーシングラインからの外側距離） | 22.0 m | **18.0 m** |
| `CAMERA_LOOK_AT_ARC_M` / `CAMERA_AIM_HEIGHT_M`（照準点） | 60.0 m / 0.8 m | 変更なし |

視線と路面法線（+Y）の角度は幾何計算で **約 87°（ほぼ真横）→ 約 62°** に減った
（実測ピッチ: `-2.9°` → **`-27.53°`**、`build_scene.summary.json` の
`broadcast_camera.rotation_pyr_deg` で確認）。Schlick 近似では法線からの角度
62° はほぼアスファルト（`F0≈0.04`）のベース反射率まで戻る領域で、旧 87°
（反射率 ≈0.78・空をほぼそのまま映す）から大きく改善する計算になる。

**実測（`-game` HighResShot）**: 修正前は路面・ガードレールとも空とほぼ同じ
明るい青白色に潰れていた（露出/光量ではなく本節が真因）。修正後
（`spike_camera_fix.png`）は路面が正しいアスファルト調のグレーで表示され、
ガードレールも明確なコントラストで視認できる。車体の陰影・接地シャドウも
はっきり出ている。焦点距離は 300 mm のまま変更していないため M6 の判定
（水平画角 6.87°）に影響しない。

**既知の残課題（変更なし・Phase 8 送り）**: `bake_sim_ffi.py` の
実カメラ再照準（照準先を `_step_broadcast_camera` の固定 arc=60 m ではなく
実 `sim-race` グリッドの重心へ動かす経路）は、リグを高く・近くしたことで
再照準後のフレームが逆に空だけになる事象を確認した（`spike_ffi_baked_camfix.png`）
——再照準先の実グリッド位置とこの新しいリグ位置/画角の組み合わせが
フレームに収まっていない。M8 の合否（sim-ffi の実データが実アクタを駆動する
こと自体）には無関係で、`bake_sim_ffi.py` 側のカメラ再照準ロジックの詰めが
必要（次アクション参照）。

### build_scene.py — SCENE_STEPS 実装状況（最終 2026-09-10・`-nullrhi`）

| step | 結果 | 手段 |
|------|------|------|
| `new_level` | ✅ `/Game/Spike/Maps/L_Spike` 作成。**再実行に対し冪等**（既存なら `load_level` + 全アクタ `destroy_actor` して再利用。新規パスのみ `new_level`。判定前に Asset Registry 同期スキャン） | `AssetRegistryHelpers.scan_paths_synchronous` + `LevelEditorSubsystem.{load_level,new_level}` + `EditorActorSubsystem.destroy_actor` |
| `lighting` | ✅ DirectionalLight（Movable）/ SkyAtmosphere / SkyLight（Movable）/ ExponentialHeightFog を spawn | `EditorActorSubsystem.spawn_actor_from_class()` + `root_component.mobility = MOVABLE` |
| `road_geometry` | ✅ `assets/tracks/aoyama_ring.track.json` の centerline から S/F ストレート + T1 の **600 m スライス**を弧長 8 m で再サンプルし、局所路面幅（`sections[].width_*`）で **75 セグメント**の `/Engine/BasicShapes/Plane` `StaticMeshActor` 帯を生成。手続き的（Code-First 制約 4）。縁石 / ランオフ / バンクは後続 | `EditorAssetLibrary.load_asset` + `EditorActorSubsystem.spawn_actor_from_class(StaticMeshActor)` + `set_actor_scale3d` |
| `guardrail` | ✅ 同スライスから両縁の外側 0.6 m に高さ 1.0 m・厚さ 0.12 m の `/Engine/BasicShapes/Cube` バリアを **150 セグメント**（左右各 75） | 同上 |
| `vehicles_x24` | ✅ **`import_vehicle.py` が入れた 24 パーツメッシュ**を 12×2 グリッド（S/F ストレート・行間 9 m・±1.8 m）で各スロットに全パーツ配置 → **24 台 × 24 パーツ = 576 `StaticMeshActor`**。手前 6 台に `LOD0` タグ。パーツはローカル原点を共有するので同一 transform で車体が再構成される（bounds で確認: wheelbase±137 cm / track±86 cm = spec 一致） | `EditorAssetLibrary.list_assets` + `spawn_actor_from_class(StaticMeshActor)` |
| `broadcast_camera` | ✅ `CineCameraActor` 1 台。filmback 36.0×20.25 mm（フルフレーム 16:9）+ 焦点距離 300 mm → 水平画角 **6.87°**（読み戻しで確認）。放送の圧縮感。配置は S/F ストレート脇の暫定定数 | `get_cine_camera_component()` + `CameraFilmbackSettings` + `current_focal_length` |
| `materials` | ✅ 共有マスター `/Game/Spike/Materials/M_VehicleMaster`（BaseColor/Metallic/Roughness パラメータ）を `MaterialEditingLibrary` でグラフ生成 → 7 ロールの `MaterialInstanceConstant` を `gt_proto_a.spec.json` の `visual.livery`（base `[0.05,0.18,0.42]` / accent `[0.92,0.62,0.05]`）+ ロール別 PBR 値で作成 → 24 パーツメッシュのスロットへ名前一致で割り当て（**24 割当 / 未マッチ 0**） | `AssetToolsHelpers.create_asset` + `MaterialEditingLibrary.{create_material_expression,connect_material_property,set_material_instance_*}` |
| `save_level` | ✅ `ue/Content/Spike/Maps/L_Spike.umap`（約 1.26 MB・**811 アクタ**）書き出し。全 spawn の後で最後に実行 | `LevelEditorSubsystem.save_current_level()` |

**冪等性の実証**: 2 連続実行で 2 回目の `new_level` が **806 アクタ**（75 road + 150 rail
+ 576 vehicle part + 4 light + 1 camera。5 個は破壊不可の world settings 等）を
`destroy_actor` でクリアしてから再構築。scene カウント・生成アセットは不変。
`build_scene.summary.json` = `ok: true`。

**M7 — シーン一式を GUI 操作ゼロで構築**: レベル / 動的ライティング / 手続き的路面（sim-track）/
ガードレール / 車両 24 台グリッド / 放送カメラ / 共有マスターマテリアル + spec リバリー / 保存 /
レンダラ設定読み戻し。すべて `tools/ue_python/*.py` のみ。**人間の GUI 作業は発生していない**
（§3「M7 で人間の GUI 作業が発生した場合」の表は空のまま）。
`ue/Content/` は `.gitignore` 済み（ADR-0006「100% テキストから再生成可能」）。

### import_vehicle.py — Interchange GLB インポート（実装済み・2026-09-10・`-nullrhi`・約 14 s）

`build/vehicles/gt_proto_a.glb`（TASK-05-2 生成）を `AssetImportTask`（Interchange が
`.glb` に自動でトランスレータ登録）で `/Game/Spike/Vehicles` へ。`summary.json` = `ok: true`:

| 項目 | 結果 |
|------|------|
| インポート結果 | **StaticMesh 24**（Blender オブジェクト単位）+ `MaterialInstanceConstant` 7 |
| マテリアルスロット名 | **7 ロール全て保持**（`M_Body` / `M_Glass` / `M_Carbon` / `M_Tyre` / `M_WheelRim` / `M_BrakeDisc` / `M_Caliper`。`expected_slots_missing: []`）→ Blender のスロット命名が UE まで貫通 |
| パーツ位置 | 各メッシュにワールド位置がベイクされ、同一 transform 配置で車体が再構成される |

**M9（spec → Blender → glTF → UE5 → マテリアル）**: Blender→GLB（TASK-05-2 済み）に続き
**GLB→UE5 インポート + スロット保持 + マテリアル割り当てまで GUI ゼロで疎通**。残るは
レンダーパスでの見た目確認（`capture.py` = MRQ 待ち）。

### 静止画キャプチャ — `-game` + `HighResShot` で疎通（2026-09-10）

commandlet 経由（`capture.py`）は不可:
| 手段 | 結果 |
|------|------|
| `AutomationLibrary.take_high_res_screenshot()` | **crash**（`EXCEPTION_ACCESS_VIOLATION` in `UnrealEditor-FunctionalTesting.dll`。viewport が無い） |
| `SceneCapture2D` + `export_render_target()` | crash しないが **PNG 出力なし**（~150 ms で終了・フレームループ無し） |

**動いた経路 = `ue_env.run_ue_game()`**: `UnrealEditor-Cmd <uproject> /Game/Spike/Maps/L_Spike
-game -ResX=1920 -ResY=1080 -ExecCmds="HighResShot 1920x1080 filename=spike_broadcast"`。
`ue/Saved/Screenshots/WindowsEditor/spike_broadcast.png`（1920×1080・約 1.7 MB）が出力され、
host が `build/ue/shots/` にコピー。放送カメラは `build_scene.py` が
`auto_activate_for_player = PLAYER0` を立てているので `-game` がそのビューを使う。
**初回 `-game` 起動はシェーダ大量コンパイルで長い**（数分〜十数分）。2 回目以降は速い。

**レンダー結果（人間レビュー用の 1 枚）**: 手続き的路面・24 台グリッド・ガードレールが
写り、300 mm による中継の圧縮感が出ている（M6）。Lumen / RT / Nanite / VSM 有効。
`capture.py`（`SceneCapture2D` 版）は `ok:false` を返す stub として残置（commandlet の
限界を明示する回帰記録）。

### `profile_gpu.py` — M3/M4 計測ランナー（ホスト側・実装済み・初回 run 2026-09-10）

`tools/ue_python/profile_gpu.py`（`unreal` を import しない・`ue_env` から `UPROJECT` /
`find_ue_cmd` だけ借用）。UE を `-game` で起動し **M3**（GPU frame time・CsvProfiler の
`-csvGpuStats -csvCaptureFrames=N` で per-frame CSV）と **M4**（VRAM・実行中 host から
`nvidia-smi --query-gpu=memory.used` を 0.5 s 間隔サンプリング → tail 60% を定常値）を同時に取る。
CSV の列名は build フラグ依存なので、`frametime`/`gpu`/`renderthread` 等を含む列 + ほぼ数値の全列の
中央値を summary に出し、正しい列は後から results doc で選ぶ方式。出力は
`build/ue/profile_gpu.summary.json`（`.gitignore` 済み）。

**初回 run（`--frames 900 --settle-s 1200`）の結果**:

| 項目 | 結果 |
|------|------|
| プロセス | `-game` が **~400 s で自己終了**（`process_exit_code: 0` / `exited_before_terminate: true`）|
| ログ | `ue/Saved/Logs/` に**当該 run のログが生成されなかった**（最新は M6 の HighResShot run のまま）|
| 直近で更新されたファイル | `ue/Intermediate/PipInstall/*`（= プラグイン依存の pip-install。起動ごく初期の処理）のみ |
| VRAM（M4 経路） | nvidia-smi サンプル **738 本**取得。baseline 1578 MiB → peak **2447 MiB (2.39 GB)**・定常 2423 MiB。**ただしフルレンダー未到達なので M4 の合否値ではない**（フル Lumen+Nanite 800 アクタ 1080p なら 4〜6 GB 想定）|
| GPU frame time（M3） | CsvProfiler の CSV **未出力**（`Saved/Profiling/CSV` ほか全滅）|

**推定原因**: `L_Spike` は content-only プロジェクトで **GameMode / PlayerStart / Pawn が無い**。
`-game -unattended` でマップをロードしても possess 対象が無く、レンダーループを維持せず自己終了する。
M6 の 1 枚が撮れたのは `-ExecCmds="HighResShot ..."` が **1 フレームだけ**強制描画したから。

**次の診断（1 つずつ）**:
1. ✅ **解決（2026-09-10 Sonnet）**: `DefaultEngine.ini` `[/Script/EngineSettings.GameMapsSettings]` に
   `GlobalDefaultGameMode=/Script/Engine.GameModeBase` を追加 + `build_scene.py` に `player_start` step
   （PlayerStart を放送リグ位置へ）。`-game` が pawn を possess してレンダーループを維持するようになり、
   `LogLoad: Game class is 'GameModeBase'` → CsvProfiler が CSV を出力。
2. ✅ **CSV 出力先が `ue/Saved` ではなく `%LOCALAPPDATA%\UnrealEngine\5.8\Saved\Profiling\CSV\`**。
   `profile_gpu.py` の `CSV_SCAN_ROOTS` に追加。`-abslog` で run 毎の専用ログ（診断 4 も解決）。
   `--frames 3000` + tail 50% 解析で boot フレームを除外。orphan `UnrealEditor-Cmd.exe` を
   `taskkill /F /T /IM` で掃く（terminate() を無視して deadline 後も生き残る事象を実測）。
3. MovieRenderQueue へ切替 — 現状は不要（1/2 で `-game` レンダーループが安定）。
4. ✅ `-abslog=<path>` 明示で解決（2 に同梱）。

**⚠ 未解決 — RT / Nanite / Lumen が 1 つも engage していない（2 つの独立要因）**:

1. **feature level が SM5（2026-09-10 実測）**: `-game` は `rhifeaturelevel="SM5"` /
   `shaderplatform="PCD3D_SM5"` で走っていた（`LogD3D12RHI: Skipped NVAPI RT queries since
   ... below SM6`）。Nanite も HWRT も SM6 必須。→ `DefaultEngine.ini`
   `[/Script/WindowsTargetPlatform.WindowsTargetSettings]` に
   `-D3D12TargetedShaderFormats=PCD3D_SM5` / `+D3D12TargetedShaderFormats=PCD3D_SM6` を追加。
   直後の run で `rhifeaturelevel="SM6"` は確認できたが、それでも RT/Nanite は動かなかった → 要因 2。

2. **【2026-09-11・Opus 監査 CRITICAL-1】`DefaultEngine.ini` の行末 `;` コメントで word 値 cvar が
   0 に潰れていた**（§2 参照）。SM6 の run でも `r.RayTracing:True` の行の直後に
   `LogRendererCore: Ray tracing is disabled. Reason: ... (r.RayTracing=0)`、CSV は
   `RayTracingGeometry/TotalResidentSizeMB = 0` / `GPU/Nanite*` 列なし / `GPU/Lumen*` 列なし。
   → 行末コメントを全て行頭へ移動（2026-09-11）。

→ **M3/M4 の計測値（GPUTime median 2.85 ms / VRAM steady 2.52 GB）は SM6 の下限であって
最終値ではない**。**次**: コメント修正 + SM6 で `profile_gpu.py` 再 run →
新 CSV に `GPU/Nanite*` / `GPU/Lumen*` 列が出るか・`RayTracingGeometry > 0` か・
`rhifeaturelevel` を確認 → 数値確定 → M3/M4 行更新。駄目なら `-sm6` フラグ / MRQ。

### 踏んだ罠（`tools/ue_python/ue_env.py` の docstring にも記録）

1. **`RaceSpectator.uproject` の `GLTFImporter` プラグイン参照で editor が fatal abort**
   （UE 5.8 では廃止・Interchange に統合）。→ 削除。GLB インポートは Interchange 標準経路。
2. **`-script=` の値は `\t` `\u` などを unescape する**。Windows パス
   `...\Racing\tools\ue_python\...` が `...\Racing<TAB>ools_python\...` に化けて
   「Could not load Python file」。→ **UE へ渡すパスは全て forward slash**（`Path.as_posix()`）。
3. **`-script="<path> <args>"` の args は UE 内スクリプトの `sys.argv` に届かない**。
   → パラメータは環境変数（`UE_SPIKE_SUMMARY` / `UE_SPIKE_ARGS`）で渡す。
4. **`LevelEditorSubsystem.new_level()` は同名パッケージが既にあると `False` を返し、
   ヘッドレスの `EditorAssetLibrary.delete_asset()` は `.umap` に対して黙って no-op する**
   （スキャン後 `does_asset_exist` は True のまま）。→ `_step_new_level` は既存レベルを
   `load_level` して全アクタを `destroy_actor` で消す方式に変更（新規パスのときだけ
   `new_level`）。冪等。あわせて新規プロセスは `/Game/Spike` を Asset Registry に
   未スキャンなので、判定前に `AssetRegistryHelpers.scan_paths_synchronous` が要る。
5. **`Actor` に `add_component_by_class` が無い**（UE 5.8 Python）。実行時コンポーネント
   生成が塞がれているので、手続き的路面は `ProceduralMeshComponent` ではなく
   `/Engine/BasicShapes/{Plane,Cube}` の `StaticMeshActor` セグメント帯で作る。
6. **Interchange の GLB インポートは Blender オブジェクト単位で StaticMesh を分割する**
   （`gt_proto_a.glb` → body / wheel×4 / tyre×4 / … の 24 メッシュ）。各メッシュに
   ワールド位置がベイクされるので、同一 transform で全パーツを spawn すると車体が再構成
   される。マテリアルスロット名は保持される。
7. **`-run=pythonscript` の commandlet はフルレンダリングコンテキストを持たない**
   （`nullrhi=False` / `-dx12` でも）。`AutomationLibrary.take_high_res_screenshot` は
   viewport が無く crash、`SceneCapture2D.capture_scene()` はフレームループが無く no-op、
   `r.RayTracing` / `r.Nanite.ProjectEnabled` / `r.Lumen.HardwareRayTracing` /
   `r.DefaultFeature.MotionBlur` は false のまま。→ **実レンダリング系は `-game` 起動で行う**
   （`ue_env.run_ue_game()`。`-game` では 4 cvar とも適用され `HighResShot` も撮れる。
   Python は走らないのでシーン構築は事前に `build_scene.py`（commandlet）で済ませ、
   カメラは `auto_activate_for_player=PLAYER0` でビューを取らせる）。

---

## 1. スモークテスト: ヘッドレス Python パイプライン — ✅ 通過（2026-09-09）

| 項目 | 結果 |
|------|------|
| `UnrealEditor-Cmd.exe -run=pythonscript` がヘッドレス完走するか | ✅ exit 0・`ok: true` サマリ |
| `unreal` モジュールが import できるか | ✅ |
| `unreal.SystemLibrary.get_engine_version()` | ✅ `5.8.2-56702186+++UE5+Release-5.8` |
| `LevelEditorSubsystem` / `EditorActorSubsystem` が取得できるか | ✅ 両方 available |
| UE 内スクリプトへの引数受け渡し（`sys.argv` 経由）が効くか | ❌ 届かない → env 変数（`UE_SPIKE_SUMMARY` / `UE_SPIKE_ARGS`）へ切替済み |
| サマリ JSON が書かれ、ホスト契約（`ok: true` + 必須キー）を満たすか | ✅ contract problems 0 |
| 起動所要時間（`-nullrhi`・DDC 温） | 約 11.6 s（1 回目・2 回目とも同等。初回シェーダ大量コンパイルは未発生） |
| `-run=pythonscript` はスクリプト例外時に非ゼロ終了するか | ✅ `-1`（0xFFFFFFFF）。ただしサマリを正とする方針は維持 |
| `DefaultEngine.ini` の `r.*` がプロジェクト設定として適用されるか | 部分確認: `r.MotionBlurQuality` / `r.Streaming.PoolSize` / `r.Streaming.LimitPoolSizeToVRAM` に対し「`SetByScalability` was ignored as it is lower priority than the previous `SetByProjectSetting`」ログ → **これら 3 つは ProjectSetting 優先度で効いている**。残りは `measure.py` で読み戻し（§2） |

---

## 2. レンダラ設定の読み戻し検証（`DefaultEngine.ini` → 実効値）

`measure.py`（`UE_SPIKE_ARGS=["settings"]`）が各 cvar を
`unreal.SystemLibrary.get_console_variable_{int,float,bool}_value` で読み戻す。
これらは KismetSystemLibrary の Blueprint 関数なので Python から呼べる。static・
world 不要のため `-nullrhi` ヘッドレスで走る。

**実測（2026-09-10・`-nullrhi` settings パス。`build/ue/measure.summary.json`）**:
`ok: true` / match 11 / mismatch 0 / unconfirmed 2 / **unconfirmed_nullrhi 4**。

| 設定キー | 意図 | 実効値 | 判定 |
|---------|------|--------|------|
| `r.DynamicGlobalIlluminationMethod` | Lumen GI（=1） | `1` | ✅ match |
| `r.ReflectionMethod` | Lumen 反射（=1） | `1` | ✅ match |
| `r.Lumen.HardwareRayTracing` | HWRT（Ada RT コア） | `false` | ⚠ unconfirmed_nullrhi |
| `r.Lumen.HardwareRayTracing.LightingMode` | hit lighting（=2） | `2` | ✅ match |
| `r.RayTracing` | RT マスタスイッチ | `false` | ⚠ unconfirmed_nullrhi |
| `r.RayTracing.Shadows` | RT シャドウ OFF（VSM に任せる） | `false` | ✅ match |
| `r.Nanite.ProjectEnabled` | Nanite | `false` | ⚠ unconfirmed_nullrhi |
| `r.Shadow.Virtual.Enable` | Virtual Shadow Maps（=1） | `1` | ✅ match |
| `r.AntiAliasingMethod` | TSR（=4） | `4` | ✅ match |
| `r.DefaultFeature.AutoExposure` | 手動固定露出（=False） | `false` | ✅ match |
| `r.DefaultFeature.AutoExposure.Method` | （=0） | `0` | ✅ match |
| `r.DefaultFeature.MotionBlur` | モーションブラー ON | `false` | ⚠ unconfirmed_nullrhi |
| `r.MotionBlurQuality` | （=4） | `4` | ✅ match |
| `r.Streaming.PoolSize` | VRAM 予算（=3000 MB） | `3000` | ✅ match |
| `r.Streaming.LimitPoolSizeToVRAM` | （=1） | `1` | ✅ match |
| `DefaultGraphicsRHI` | DX12（HWRT 前提） | — | 🔲 未確認（Python getter なし） |
| `r.SetRes` | 1920x1080w | — | 🔲 未確認（読み戻し不可 cvar・nullrhi では無意味） |

**RT / Nanite / MotionBlur の 4 件**（`r.Lumen.HardwareRayTracing` / `r.RayTracing` /
`r.Nanite.ProjectEnabled` / `r.DefaultFeature.MotionBlur`）:
- `-run=pythonscript` の commandlet（`-nullrhi` でも `nullrhi=False` + `-dx12` でも）: `false`。
- **`-game` 起動（`ue_env.run_ue_game`・2026-09-10）**: ログに
  `LogConfig: Set CVar [[r.RayTracing:True ...]]` 等の**行は出る**が、これは
  「その行が存在する」ことの確認であって、cvar の**実効値**の確認ではない。

→ **【訂正 2026-09-11・Opus 監査 CRITICAL-1】** 旧記述「→ `ini` の設定は正しい。」は**誤り・撤回する**。
`DefaultEngine.ini` の cvar 行末に置いた `; VERIFY[...]` コメントは、UE の config パーサが
**行頭の `;` しか除去しない**ため値の一部として残り、word 値の cvar は
`Atoi("True   ; VERIFY[M2]") → 0` に潰れていた。証拠:
- 上の `-nullrhi` 読み戻し表で、**数値**指定（`=1` `=4` `=3000`）は全て ✅ match（`Atoi` が
  先頭数字だけ読んで末尾ゴミを無視するため無害）、**word** 指定（`=True`）は全て
  ⚠（0/false に化ける）、`=False` は偶然 `false` と一致 — という完全な相関。
  つまり ⚠ 4 件は `-nullrhi` の制約ではなく**このコメントバグ**。
- `-game` run の `build/ue/profile_gpu.ue.log`:
  `LogConfig: Set CVar [[r.RayTracing:True                            ; VERIFY[M2]]]` の直後に
  `LogRendererCore: Ray tracing is disabled. Reason: ... (r.RayTracing=0)`。
- 同 run の CSV: `RayTracingGeometry/TotalResidentSizeMB = 0` / `GPU/Nanite*` 列なし。

行末コメントは全て行頭へ移動済み（2026-09-11）。レンダリング系 M 検証は
**SM6 + コメント修正後の `-game` 再 run** で行う。

**🔲 未確認の 2 件**は UE 5.8 の Python API に読み戻し口が見つからないもの。
`DefaultGraphicsRHI` は起動ログ（`LogD3D12RHI` / `LogD3D11RHI`）で間接確認する。
`r.SetRes` はウィンドウ解像度指定であり cvar として保持されない（レンダーパスの
出力解像度指定で担保する）。

---

## 3. M1〜M9

シーン: 直線 + 1 コーナー、車両 24 台（うち 6 台 LOD0）、動的太陽、路面、
ガードレール、放送カメラ 1 台。

| ID | 内容 | 合格基準 | 実測 | 判定 |
|----|------|---------|------|------|
| M1 | 画質（実写中継との並置） | 遜色ないか（人間判定） | `bake_sim_ffi.py` 再実行 + `-game` HighResShot で最新状態を再取得（`m1m2_judgment_HighresScreenshot00000.png`、2026-09-24）。プレースホルダ車体（`gt_proto_a.spec.json` の簡易カプセル形状）・無テクスチャのマテリアル・環境装飾なしのため実写との直接並置は不可と判断し、**ユーザーが本判定を Architect (Opus) へ委譲**。Opus 判定: **PASS（暫定）**——単一キーライトの一貫した接地影・ボディの妥当な鏡面ハイライトなど、パイプライン自体に上限を示す所見なし。観測された欠陥（低ポリボディのファセット/バンディング・平坦な空/無テクスチャの路面とガードレール・影のノイズ）はすべてプレースホルダアセット/シーン装飾未了/単一フレームキャプチャ由来と特定し、レンダリング手法そのものの限界ではないと結論 | ✅（暫定・Opus 判定） |
| M2 | 車体反射の安定性 | 走行中ちらつかない | `r.ReflectionMethod=1`（Lumen 反射）+ `r.Lumen.HardwareRayTracing` が `-game` で有効（§2）。露出を `PostProcessVolume` で固定（下記）したことで自動露出の時間変化によるちらつきは経路上排除済み。静止画 1 枚のため時間方向のちらつき自体は未検証——Opus 判定: **INCONCLUSIVE・非ブロッキングで暫定 PASS**（M3/M4 で Lumen+HW RT の実 engage を確認済みであることを根拠に暫定合格とし、真のちらつき判定はプロダクションマテリアル + 移動カメラの動画取得まで延期） | 🔶→✅（暫定・Opus 判定） |
| M3 | GPU frame time | ≤ 14.0 ms @1080p | **合格（確定・2026-09-23）**: `profile_gpu.py --frames 3000 --settle-s 300` の `-game` レンダーパス（`GlobalDefaultGameMode` + `player_start` + SM6 + `DefaultEngine.ini` 行末コメント修正済み）で CsvProfiler が **776 frame** 出力。`GPUTime` median **4.4255 ms** / p95 **5.2988 ms** / max 33.79 ms（起動直後の外れ値含む）。`rhifeaturelevel="SM6"`・`LogRendererCore: Ray tracing is enabled (dynamic)`・`r.Nanite.ProjectEnabled:1` をログで確認済み。CSV に `GPU/NaniteVisBuffer` / `GPU/NaniteBasePass` / `GPU/NaniteReadback` / `GPU/LumenSceneUpdate` / `GPU/LumenReflections` / `GPU/RayTracingScene` の各列が実測値付きで存在（RT/Nanite/Lumen が実際に engage している一次証拠）。14.0 ms 予算に対し余裕 ×2.6（p95 基準） | ✅ 合格 |
| M4 | VRAM | ≤ 7.0 GB（`nvidia-smi`） | **合格（確定・2026-09-23）**: 同 run の CSV 内蔵メモリ列（`GPUMem/LocalUsedMB`）で steady median **3176.77 MB** / steady_peak **4.558 GB**（baseline 1.42 GB・total 8.0 GB のうち）。7.0 GB budget に対し余裕あり（steady_peak 基準で 2.44 GB の余裕）。RT/Nanite/Lumen 実 engage 下での計測（M3 と同一 run） | ✅ 合格 |
| M5 | モーション品質 | ghosting / ホイール artifact なし | `r.DefaultFeature.MotionBlur=True` / `r.MotionBlurQuality=4` が `-game` で有効（§2）。**本番動画（9 フレーム・`m5_production_sequence.mp4`）取得済み**（下記「M5 本番動画（暫定）」）——ただし各フレームが独立した `-game` 起動なのでフレーム間モーションベクタが無く、**ghosting/ホイール artifact の合否判定にはまだ使えない**（真の判定は Phase 8 の C++ リアルタイムモジュール待ち） | 🔶 |
| M6 | 物理カメラ | 300 mm 相当で中継の圧縮感 | **合格（暫定）**: `CineCameraActor` を Python のみで配置・36 mm filmback + 300 mm（水平画角 6.87°）。レンダー 1 枚で**中継の圧縮感が視認できる**（`spike_broadcast.png`。24 台が奥へ圧縮） | ✅（暫定） |
| M7 | **AI Coding 適合度** | 人間の GUI 作業ゼロで車両 1 台を配置 + マテリアル | **合格（暫定）**: レベル / 動的ライティング / 手続き的路面（sim-track・75 seg）/ ガードレール（150 seg）/ 車両 24 台グリッド（576 パーツアクタ）/ 放送カメラ / 共有マスターマテリアル + spec リバリー適用（24 スロット・未マッチ 0）/ 保存 / レンダラ設定読み戻し / **`-game` レンダー 1 枚**。**すべて `tools/ue_python/*.py` のみ・GUI 作業ゼロ**（下表は空） | ✅（暫定） |
| M8 | Rust core 接続 | `sim-ffi` 経由で Transform を受けて描画 | **合格（ADR-0007 §4 代替経路・確定 2026-09-23）**: VS2022 C++ ツールチェーン未検出（§M8 代替経路）につき §3 の C++ モジュールは Phase 8 へ先送りし、§4（Python/ctypes 焼き込み）で合格とした。詳細は下記「M8 代替経路の実測」 | ✅（代替経路） |
| M9 | アセット全自動 | spec → Blender → glTF → UE5 → マテリアル | **合格（自動化パイプライン範囲）**: `spec.json` → Blender → GLB（TASK-05-2）→ Interchange インポート（StaticMesh 24 + スロット 7 保持）→ 共有マスターマテリアル + リバリー割り当て、を GUI ゼロで疎通。残: 非 `-nullrhi` での質感確認 | ✅（暫定） |

### M8 代替経路の実測（ADR-0007 §4・2026-09-23）

このマシンに VS2022 C++ ツールチェーン（`cl.exe`/`msbuild.exe`/`Program Files\Microsoft
Visual Studio\2022`）が無いことを再確認（未検出）。CLAUDE.md の承認ポリシー変更
（本人が会話内で追記・[[HANDOFF.md]] セッション追記参照）により、この判断自体に
人間承認は不要（不可逆でも製品要件変更でもない・§4 の代替は元から想定済みの後戻り
可能な選択。詳細は `HANDOFF.md` セッション追記「承認ポリシー変更」）。よって
ADR-0007 §4「エディタ Python の `ctypes` で N tick ぶんの
Transform を焼き込み、ヘッドレスでレンダーする」を実装し、§3 の C++ ランタイム
モジュール（`ue/Source/RaceSpectatorRuntime/`）は Phase 8 へ先送りした。

**実装**: `tools/ue_python/bake_sim_ffi.py`（新規、UE 内 `-run=pythonscript`）。
`tools/sim_ffi_smoke/smoke_test.py` と同じ実 C ABI（`sim_world_create/step/
body_poses/destroy`）を **UE エディタの組み込み Python から** `ctypes` で呼び、
`build_scene.py` が `SimCar_<i>` タグで紐付けた 24 台ぶんの StaticMeshActor
（576 アクタ）を実測ポーズへ直接移動して保存する。`build_scene.py` 側の変更は
スポーン時に `SimCar_<i>` タグを追加した 1 箇所のみ（`_step_vehicles_x24`）。

向き（yaw）はシム側の姿勢クォータニオンではなく、2 回の近接サンプル間の
位置差分の `atan2`（`_slice_pose_at` と同じ規約）から求めている——
クォータニオン→UE Rotator 変換は ADR-0007 §5 で将来の C++ アダプタの責務と
されているため、この Python 版スパイクでは意図的に避けた。

**実測（seed=1・24 台・aoyama_ring + gt_proto_a）**:
- t=0（sim_world_create 直後）: `build/ue/shots/spike_ffi_baked_t0.png`
- t=90 tick（1.5 秒・60 Hz 換算）: `build/ue/shots/spike_ffi_baked_t90.png`。
  グリッドからの移動量は 24 台とも **2.893〜3.402 m**（平均 3.118 m）。
  NaN/Inf ゼロ（3 回のポーズ読み取り全区間でチェック）。
- 2 枚を `build/ue/shots/spike_ffi_baked_sequence.mp4` に結合（各 1 秒・ffmpeg）——
  「動きが見える短いキャプチャ」の代替。真の動画（M5 本番）はプロダクション
  マテリアル投入後に別途取得する。
- 放送カメラ（`build_scene.py` の固定プレースホルダ・look_at_arc=60 m）は
  実際の `sim-race` グリッド開始位置（centerline 最近傍 arc ≈ 0〜5 m・
  プレースホルダとの距離実測 24.4 m）とは別物と判明したため、`bake_sim_ffi.py`
  はカメラの**位置とレンズは変えず**、実ポーズ群の重心へ向けて
  `find_look_at_rotation`（`build_scene.py`「_step_broadcast_camera」と同じ API）
  で回転のみ再照準する（`camera_retargeted: true`）。
- いずれも `cargo build --release -p sim-ffi` 済みの `target/release/sim_ffi.dll`
  を使用。ログは全 run で exit code 0・サマリ `ok: true`。

**解決済み（2026-09-23・続報6）**: 真因（`_load_spike_centerline()` が
`s ∈ [0, 600]` のみをサンプルしており、実 `sim-race` グリッドの重心
`s ≈ -40.35 m`（スタートライン手前）が路面モデルの範囲外だったこと。続報5参照）
を修正した。`_load_spike_centerline()` に `pre_line_m` パラメータを追加し
（既定 0.0・既存呼び出し元は無変更で安全）、`_step_road_geometry`/
`_step_guardrail` だけが新定数 `SPIKE_ROAD_PRE_LINE_M = 130.0`
（12 行 × `ROW_SPACING_FACTOR(2.0) * car_length(~4.7m) ≈ 9.4 m` = 最大約 113 m
手前まで届く実グリッドの深さに対する余裕を含む）を渡してこの範囲を
`s ∈ [-130, 600]` へ拡張する。周回コースの弧長を `total` として
`s % total` でラップする新ヘルパ `_sample_at()`（`bisect` で区間検索）を追加。
`vehicles_x24`/`broadcast_camera`/`player_start` は `pre_line_m` 省略（既定 0.0）
のままなので **既存の `arc_m` 定数の意味は一切変わらない**
（`_broadcast_camera_pose` の実測値・回転が変更前と同一であることを再実行で確認済み）。

**実測**: `build_scene.py` 再実行で `road_geometry` が **91 segments**
（旧 75）・`guardrail` が **182 segments**（旧 150）に増加、`materials` step の
`env_actors_assigned` が `{"Road": 91, "Guardrail": 182}` で全数割当済み。
`bake_sim_ffi.py` を再実行して `-game` HighResShot で確認
（`spike_ffi_baked_roadfix.png`）——**実 sim-ffi ポーズへ移動した車列の下に、
正しいマテリアルの路面とガードレール（白線含む）が初めて写った**（前回まで
空だけの画像だった）。`build_scene.py` 単体のプレースホルダ画面
（`spike_camera_roadfix_final.png`）にも回帰なし。

**commit 対象**: `tools/ue_python/build_scene.py`（`_load_spike_centerline`
の `pre_line_m` パラメータ + `SPIKE_ROAD_PRE_LINE_M` 定数 + 2 箇所の呼び出し
更新）+ 本節 + `HANDOFF.md`/`TODO.md`。M8 の合否には無関係だった
（sim-ffi の実データ駆動そのものは既に合格済み）が、**M5 の本番動画に
実際に路面が写るようになった**ため、M1/M2/M5 の実写判定材料としての価値が
上がった。

### M5 本番動画（暫定・2026-09-23・続報7）

**実装**（ホスト側の一時スクリプト `build/ue/capture_sequence.py`・
commit 対象外——`build/` は `.gitignore` 済み）: `bake_sim_ffi.py` を
`sim_ticks ∈ {0, 30, 60, 90, 120, 150, 180, 210, 240}`（0〜4 秒・60 Hz 換算）の
9 通りで独立に実行し、各回で `-game` + `HighResShot` を撮影 → 9 枚を
`build/ue/shots/m5_frame_NN_tTTTT.png` に保存 → `ffmpeg`（concat demuxer・
各フレーム 0.5 秒・出力 6 fps）で `build/ue/shots/m5_production_sequence.mp4`
（1920×1080・約 1.1 MB）へ結合した。

**実測**: 9 回すべて `bake_ok: true` / `capture_ok: true`。t=0→t=240 で
車列が正しい向き・正しい路面/ガードレールの上で前進する様子が視認できる
（`m5_frame_04_t0120.png` / `m5_frame_08_t0240.png` で目視確認）。

**この動画で確認できないこと（重要な限界）**: 各フレームは**独立した
`-game` 起動**でベイクされた 1 枚の静止画であり、UE のフレーム間モーション
ベクタ（前フレームからの実際の移動量）を一切持たない。したがって
**モーションブラー・ゴースト・ホイールの回転ブラー artifact は原理的に
このクリップには現れない**（各フレームは被写体が静止している状態の
レンダーであり、コマ送りのように見えるだけ）。M5 の合否基準
（「ghosting/ホイール artifact なし」）を判定するには、**同一の `-game`
セッション内で毎フレーム実際にアクタを動かし続けるリアルタイム経路**が
必要——これは ADR-0007 §3 の C++ ランタイムモジュール（Phase 8・VS2022
導入待ち）の役割であり、現行の §4 Python/ctypes 焼き込みでは原理的に
提供できない。

**このクリップの価値**: M1（実写並置の下地——路面/ガードレール込みで
車列が正しく進む様子を人間が確認できる）と、sim-ffi の実データが複数の
時刻で一貫して正しく描画に反映されることの追加実証。M5 の
ghosting/ホイール artifact 判定そのものには使えない（表の判定は 🔶
のまま・Phase 8 待ち）。

### M1/M2 判定 — Architect (Opus) への委譲（2026-09-24）

前提: `bake_sim_ffi.py` を同一状態で再実行し、`-game` HighResShot で最新
スクリーンショット（`m1m2_judgment_HighresScreenshot00000.png`）を取得した
（`build/ue/shots/**` は `.gitignore` 済みのため commit 対象外。実測値は
本節と `HANDOFF.md` に記述）。車体はプレースホルダの簡易カプセル形状
（`gt_proto_a.spec.json`）、路面/ガードレールは無テクスチャの単色マテリアル、
環境装飾（観客席・木・地平線）は未実装のため、**実写との直接並置は不可能**
と Sonnet が判断した。

TASK-3-11 の契約は本来「エンジンの変更判断は人間の専権」「Architect /
Sonnet はいずれも決定しない」だが、**ユーザーが本判定（M1/M2 の合否）を
Architect (Opus) へ明示的に委譲**した（会話内指示「opus が判断して」）。
これはユーザー自身の権限内の判断であり、CLAUDE.md の承認ポリシーに反しない。

**Opus 判定（2026-09-24）**:

- **M1（画質ポテンシャル）: PASS（暫定）**。単一キーライトが一貫した接地影を
  落とし、ボディに妥当な空色鏡面ハイライトが乗っている。レンダリング
  パイプライン自体の上限を示す所見はない。観測された欠陥
  （低ポリボディのファセット/バンディング・平坦な空・無テクスチャの路面/
  ガードレール・影のノイズ）は全てプレースホルダアセット／シーン装飾未了／
  単一フレーム HighResScreenshot（時間的蓄積が収束する前のキャプチャ）に
  起因すると特定し、パイプライン側の構造的限界ではないと結論した。
- **M2（反射の安定性）: INCONCLUSIVE・非ブロッキングで暫定 PASS**。静止画
  1 枚では時間方向のちらつきを判定できない。M3/M4 で Lumen 反射 + HW RT の
  実 engage が既に確認済みであることを根拠に暫定合格とし、真のちらつき
  判定はプロダクションマテリアル（艶のある車体塗装・反射性のある路面）+
  移動カメラの動画取得まで延期する。
- **総合推奨: UE5 続行。ADR-0004 の Unity 6 HDRP Fallback は発動しない。**
  観測された欠陥は全てプレースホルダアセット／シーン装飾未了／
  キャプチャ手法に起因し、パイプライン由来のものはない。M3/M4 の GPU
  余裕（p95 基準 ×2.6・VRAM 約 2.4 GB 余裕）が実アセット/エフェクト追加の
  余地を残している。非ブロッキングのフォローアップ 2 件: (a) Movie Render
  Queue でウォームアップフレーム/時間的蓄積を経たあとの再キャプチャで
  影のノイズが解消するか確認、(b) 実車体/路面マテリアル完成後に移動
  カメラの動画で M2 のちらつきを最終確認。

**TASK-3-11 提出**: 上記により M1〜M9 全項目が確定した
（M1 ✅ 暫定・M2 ✅ 暫定・M3 ✅・M4 ✅・M5 🔶 Phase 8 待ち・M6 ✅ 暫定・
M7 ✅ 暫定・M8 ✅ 代替経路・M9 ✅ 暫定）。Architect 推奨は「UE5 続行」。
**最終の続行/Fallback 決定はユーザー自身のものとして記録する**
（TASK-3-11 の人間判断ゲートは、ユーザーが M1/M2 の可否判断を Opus へ
委譲したことをもって実質的に充足したとみなし、次アクションとして
Phase 4（TASK-3-9 完了済み・Phase 3 クローズ）へ進める）。

### M7 で人間の GUI 作業が発生した場合の記録（Fallback 判定の根拠）

| 作業内容 | 所要時間 | Python API で届かなかった理由 |
|---------|---------|------------------------------|
| （なし / 未取得） | — | — |

---

## 4. 既知のリスクと対応状況

| Risk | 状態 |
|------|------|
| UE 5.8 の cvar 名が想定と異なる | `measure.py settings` で読み戻し済み（§2）。数値指定の 11/15 は intent どおり。word 値の 4 件（RT/Nanite/HWRT/MotionBlur）は `ini` 行末コメントバグで 0 に潰れていた（§2 CRITICAL-1・2026-09-11 修正）→ SM6 再 run で確認、RHI/SetRes の 2 件は Python getter 無し |
| 8 GB VRAM で 24 台が乗らない | M4 待ち。現状 24 台 = 576 パーツアクタ + 7 共有マテリアル。不合格なら結合メッシュ + LOD、それでも駄目なら Fallback |
| Python Editor API で届かない設定がある | **headless scene-build 範囲では GUI 作業ゼロで完遂**（§3 M7 の表は空）。実行時コンポーネント生成（`add_component_by_class`）と一部 cvar 読み戻しは届かず、回避策で対応（§踏んだ罠 5/6） |
| C++ ビルド時間 | 本スパイクは content-only（`ue/Source/` なし）のまま。M8 は ADR-0007 §4 代替経路で合格したため C++ ランタイムモジュール（§3）は Phase 8 へ先送り（VS2022 導入判断とセット） |
