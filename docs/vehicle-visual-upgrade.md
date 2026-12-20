# 車両3Dモデル改善案 — GT3実車相当（放送距離を主戦場）

更新: 2026-12-09（実装フェーズ）。対象: `assets/vehicles/*.spec.json` → `tools/blender/build_vehicle.py` → GLB → UE5。
制約: ADR-0006（購入せず自作）、`tools/blender/vehicle_spec_schema.md`（スキーマ変更禁止）、
`docs/phase-0.5-tasks.md` TASK-05-2（マテリアルスロット名固定）。

## 0. 目標水準（ユーザー決定 2026-12-09）

| 距離 | 目標 |
|------|------|
| 放送（長玉・遠距離） | **主戦場**。GT3と分かるシルエットと質感 |
| チェイス（近接） | 破綻しない程度 |
| オンボード（内装） | 最小限 |

優先順位は `PLAN.md` Phase 10 の「マテリアル > ライティング > メッシュ密度」に従う。

## 1. 現実測（`target/app1/` のスクリーンショット）

| 画像 | 観察 |
|------|------|
| `m5_ship_100s.png`（放送・長玉） | **車・路面・空がすべて白飛び**。車のシルエットすら判別不能 |
| `m3_exp_base.png` / `m3_exp_nobloom.png`（中距離） | 露出は正常。空は青、路面は灰、車は青。Bloom の有無で大差なし |
| `m3_m4_man_chase.png`（チェイス） | 車体は単純ロフト。**フェンダーが無くタイヤが車体からはみ出す**。リアウイングは板1枚。ガラスは青い塊 |

**結論**: 白飛びは露出設定ではなく**遠距離の水平視線での Fresnel 反射**が原因。
`tools/ue_python/build_scene.py` の `_broadcast_camera_pose` 付近のコメントに既に記載がある
（Roughness 0.92 でも誘電体反射は水平で 1.0 に近づく）。中距離では視線角が立つため発生しない。

## 2. 律速の特定（優先順）

1. **遠距離の白飛び**（放送距離で何も見えない）— メッシュ以前の問題
2. **フェンダー／ホイールアーチの欠落**（GT3のシルエットを決める最大要素）
3. **キャビン形状**（ルーフ位置・ガラス面・A/Cピ柱）
4. **マテリアル**（クリアコート・カーボン・ガラス・タイヤ）
5. **ディテール**（ライト・ミラー・ダクト・ウイング）
6. **リバリー**（24台の識別性）

## 3. 改善案

### 3.1 遠距離の白飛び（最優先・最小工数）

`tools/ue_python/build_scene.py` の `_build_master_material` に Specular パラメータを追加し、
車体・路面・ガードレールの誘電体反射を抑える。

- `MaterialExpressionScalarParameter` で `Specular` を追加し、既定 0.05（UE 既定 0.5 の 1/10）。
- 車体（`M_Body`）は ClearCoat を残しつつ、ベースの Specular を 0.05 に。
- 路面・ガードレールは Specular 0.0（拡散のみ）。
- 併せて `PostProcessVolume` に `bOverride_ToneCurveAmount` を立て、ACES を明示。
- 検証: 放送距離のスクリーンショットで車のシルエットと塗装色が判別できること。

代替案（採らない）: 遠距離でマテリアルを差し替える LOD 的アプローチは、24台×部品数で
切り替えコストが増えるため、まず Specular 低減で解決を試す。

### 3.2 フェンダーとホイールアーチ（シルエットの要）

`tools/blender/build_vehicle.py` の `build_grid_body` 内 `body_point` に、
前後アクスル位置で**外側へ張り出すフェンダー**を追加する。

- `section_at(x)` の `half_width` に、前後アクスル中心からの距離に応じたバルジを加算:
  `bulge = A * exp(-((x - axle_x) / sigma)^2)`、`A ≈ 0.055 m`、`sigma ≈ 0.42 m`。
- ホイールアーチ開口は既存の `opening_at(x, bottom)` を流用し、開口の縁に
  アーチリップ（`M_Carbon` の細い帯）を追加して「切り抜き」に見せる。
- タイヤがボディ内に収まることを確認（`track_front/2 + tyre.width/2 <= half_width + bulge`）。
- 検証: チェイス画像でタイヤがフェンダーに覆われること。

### 3.3 キャビンとガラス

- `roof_start_x` / `roof_end_x` を後方へ寄せ、GT3らしい「キャビン後退」を作る
  （現行 `0.45 / -0.75` → 例 `0.30 / -0.85`。`dimensions.height` との整合に注意）。
- ガラス面をボディから 8〜12 mm インセットし、A/Cピ柱を `M_Body` の細い帯で表現。
- フロントガラスの傾斜を強め、ルーフ前端で折れるクリースを入れる。

### 3.4 マテリアル（UE5 側）

`tools/ue_python/build_scene.py` の `_ROLE_PBR` と `_build_master_material` を拡張。

| スロット | 目標 |
|----------|------|
| `M_Body` | ClearCoat 1.0、CoatRoughness 0.05、BaseRoughness 0.35、Specular 0.05 |
| `M_Carbon` | 織り目テクスチャ（手続き的チェッカー 2 mm 周期）、Roughness 0.45 |
| `M_Glass` | 透過 0.15、Roughness 0.05、Specular 0.5（ガラスは反射を残す） |
| `M_Tyre` | Roughness 0.92、Specular 0.0、サイドウォールに文字（`M_RaceNumber` と同方式） |
| `M_WheelRim` | Metallic 1.0、Roughness 0.25 |
| `M_BrakeDisc` | Metallic 0.9、Roughness 0.55、高温時に発光（任意） |

### 3.5 ディテール（遠距離で効く順）

1. フロントスプリッター（既存 `front_splitter_depth` を活かし、カナードを追加）
2. リアディフューザー（既存 `diffuser_height`、フィンを増やす）
3. リアウイング（2枚翼＋端板＋スワンネックステー）
4. ライト（LED デイライトの帯、`M_GridHeadlight` / `M_GridTaillight`）
5. ミラー（既存 `mirror_stems` / `mirror_caps`）
6. ルーフスクープ（エアインテーク）
7. アンテナ、牽引フック、ワイパー

### 3.6 リバリー

- 24台の塗装は `RaceSpectatorGameMode.cpp` の `Liveries[]` で既に実装済み。
- ナンバーは `M_RaceNumber` で実装済み。
- 追加: クラス色の帯（`M_GridAccent`）、架空スポンサー風の幾何学グラフィック
  （レース用の車両・スポンサー表現では実在ロゴは禁止。`vehicle_spec_schema.md` の IP ポリシー）。
  例外（ユーザー指示 2026-12-20）: ロードカー13車のガレージ用エンブレムのみ、実ロゴ画像から起こした
  `RoadEmblems.h` / `RoadEmblemData.h` を使う。出典: Porsche は Commons 公有、Mustang / Corvette は
  carlogos.org（低解像度）、Aston Martin は en.wikipedia（フェアユース）。`-SimAppNoEmblems` で無効化できる。

## 4. 性能予算

- 現行: 24パーツ/台 × 24台 = 576 アクタ。
- フェンダー・ディテール追加で三角形数が増えるため、**LOD0/1/2 を Blender 側で生成**し、
  UE の `StaticMesh` LOD としてインポートする（`import_vehicle.py` の拡張）。
- 目標: 放送距離で 24 台同時に p95 ≤ 16.6 ms、VRAM ≤ 7 GB（M5 の基準を維持）。

## 5. 受け入れ基準

| # | 基準 | 判定方法 |
|---|------|----------|
| V1 | 放送距離で車のシルエットと塗装色が判別できる | スクリーンショット目視 |
| V2 | チェイスでタイヤがフェンダーに覆われ、破綻がない | スクリーンショット目視 |
| V3 | 寸法一致テストが通る（`test_dimensions_match_spec`） | `python -m unittest tools/blender/tests/test_pipeline.py` |
| V4 | マテリアルスロット名が 7 種すべて保持される | `import_vehicle.py` のサマリ |
| V5 | sim の digest が不変（見た目のみの変更） | `cargo test --release` と参照 digest |
| V6 | 24 台同時で p95 ≤ 16.6 ms、VRAM ≤ 7 GB | `profile_gpu.py` |

## 6. 作業順（最小検証単位）

1. 3.1 の Specular 低減 → 放送距離で白飛びが消えることを確認（**最初にこれだけ**）
2. 3.2 のフェンダー → チェイスでタイヤが覆われることを確認
3. 3.3 のキャビン → 放送距離のシルエット確認
4. 3.4 のマテリアル → 質感確認
5. 3.5 のディテール → 遠距離で効くものから
6. 3.6 のリバリー → 識別性確認
7. LOD と性能検証

各段階でスクリーンショットを `target/visual/` に保存し、前段と比較する。

## 7. 実装結果（2026-12-09）

| 項目 | 変更 | ファイル |
|------|------|----------|
| 白飛び対策 | マスターマテリアルに `Specular` パラメータ追加、ロール別に 0.0〜0.5 | [`tools/ue_python/build_scene.py`](tools/ue_python/build_scene.py) |
| 白飛び対策（路面） | 実行時生成マテリアルに `Specular=0` | [`ue/Source/RaceSpectator/TrackMesh.cpp`](ue/Source/RaceSpectator/TrackMesh.cpp) |
| 白飛び対策（塗装） | リバリー MID に `SpecularFactor=0.05` | [`ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp`](ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp) |
| フェンダー | アクスル中心で全幅まで張り出すガウスバルジ、前後に肩ステーション追加 | [`tools/blender/build_vehicle.py`](tools/blender/build_vehicle.py) |
| キャビン後退 | `roof_start_x` 0.45→0.30、`roof_end_x` -0.75→-0.80、`cabin_width` 1.42→1.36 | [`assets/vehicles/gt_proto_a.spec.json`](assets/vehicles/gt_proto_a.spec.json) |
| リアウイング | ツインエレメント（メイン＋フラップ）＋スワンネックステー | [`tools/blender/build_vehicle.py`](tools/blender/build_vehicle.py) |
| ディテール | ミラー、ルーフスクープ、ヘッドライト、テールライトバー | [`tools/blender/build_vehicle.py`](tools/blender/build_vehicle.py) |
| サーフェス | ボディとガラスにスムーズシェーディング | [`tools/blender/build_vehicle.py`](tools/blender/build_vehicle.py) |
| 塗装質感 | ClearCoat 1.0 / CoatRoughness 0.05、SpecularFactor パラメータ追加 | [`tools/ue_python/build_livery.py`](tools/ue_python/build_livery.py)、[`ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp`](ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp) |

### 検証結果

- `python -m unittest tools.blender.tests.test_pipeline.TestGeneratePipeline`: **7/7 合格**（寸法一致・向き・スロット・三角形予算・ホイール位置・決定性）
- `cargo test --release -p sim-core -p sim-driver -p sim-vehicle`: **全合格**（見た目のみの変更で sim digest 不変）
- `python -m py_compile`: 全スクリプト合格
- 残: `test_blender_is_reachable` は環境依存（Blender ランチャの有無）で失敗するが、実パイプラインのテストはすべて通る

### 未実装（次のステップ）

- リバリーの質（架空スポンサー風グラフィック）
- LOD と 24 台同時の性能検証
- UE5 実機でのスクリーンショット比較（放送距離を主判定）
