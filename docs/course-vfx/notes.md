# 作業の記録

## 第0段（2026-12-25、ブランチ `course-vfx-20261225`、`d13c63e9` から）

- 足したもの: `00-baseline.md`、`01-gaps.md`、`design-contract.md`（KJ の確認待ち）、`video-watch-list.md`、`refs-used.json`（48枚）、`masks.json`、`effect-moments.json`、道具 `tools/diagnostics/course_vfx/`。ゲームのコード・材質・crates は変えていない。
- 画像・写真・測定の生データは `target/course-vfx/`（Git 管理外）。

### 測り直すとき

```
py tools/diagnostics/course_vfx/scenes.py timing OUT --a target/app1/<A>/Windows --b target/app1/<B>/Windows
py tools/diagnostics/course_vfx/scenes.py views target/app1/<PKG>/Windows OUT S1 --x="-SimAppSunPath=noon"
py tools/diagnostics/course_vfx/scenes.py effects target/app1/<PKG>/Windows OUT S1
py -X utf8 tools/diagnostics/course_vfx/metrics.py measure docs/course-vfx/masks.json --refs target/course-vfx/refs/full --game OUT --out OUT.json
```

### 落とし穴

- パッケージは `/Windows` まで渡す。
- 描画の機能を切って原因を調べるときは、Development 版に `-ExecCmds="ShowFlag.X 0"` を渡す。`-dpcvars` の ShowFlag は UE に拒否され、何も変わらないまま正常に終わる。必ず、切れば絵が変わるはずの機能（Tonemapper）で効いているかを先に確かめる。
- パッケージを作ると `ue/Config/DefaultEngine.ini` に `SecurityToken=` の行が付く。コミットしない。
- 固定視点 `roadside` は、今は一般車の車体に付くカメラで、コース脇の眺めではない。

### できなかったこと

- 底打ちの場面は、先頭 200 秒で1回もなく撮れていない。フォーミュラの横滑りもない。
- 走行ラインの帯の幅と濃さ（M5）は、写真から測れなかった。
- S2 が前回より 1.8 ms 重い理由と、S2 の車18の「計算は砂利、画面は芝」の理由は調べていない。
- 影が暗い理由は、切り分けをしていない（B1 の作業で最初に調べる）。

## 第1段（2026-12-25、B1 前倒し＋A1〜A5。`bf14bcfc` から）

### 変えたこと

| 項目 | 主なファイル | 戻すスイッチ |
|---|---|---|
| B1 太陽・空・色調（昼だけ。朝・夕・ガレージは元の値） | `ClearSkyAppearance.h`、`RaceSpectatorGameMode.cpp` | `-SimAppLegacyDayLight` |
| A1 路面、A2 ゴムの帯、A3 縁石 | `build_aoyama_surfaces.py`、`TrackMesh.cpp` | `-SimAppLegacyRoadFinish` |
| A4 芝・砂利・舗装ランオフ | `CourseLook.h`、`TrackMesh.cpp`、`VenueScene.cpp`、`VenueSpectatorBanks.inl`、`VenueFacilities.cpp`、`build_aoyama_ground.py` | `-SimAppLegacyGroundTone` |
| A5 タイヤの跡（フォーミュラと一般車） | `RaceSurfaceEffects.*`、`SimWorker.cpp`・`SimRecording.h`（記録側だけ）、`build_race_surface_fx.py` | `-SimAppNoClassTyreMarks` |

4つとも付けると、基準と同じ絵に戻る（18視点の平均差 0.65〜0.90。基準を2回撮った差は 0.4〜0.88）。

- 全体が赤茶だった原因: レベルの太陽に色温度（5500K）が付いているのに、昼の設定がさらに 5800K の色を掛けていた（二重）。
- 空の視点ごとの差は、散乱量（Mie .00125→.007）では縮まらず、空全体を明るくすると縮んだ（トーンマップの肩）。

### 物差し（noon、固定視点。「中」は写真の幅に入った視点の数）

| 物差し | 写真の幅 | 前（平均） | 後（平均） | 中 | 合否 |
|---|---|---|---|---|---|
| 路面 R/G | .91〜1.20 | 1.43 | 1.03 | 16/16 | 合格 |
| 縁石の赤／路面 | 2.16 以下 | 2.53 | 1.66 | 11/11 | 合格 |
| 縁石の鮮やかさ | .95 以下 | .95 | .79 | 11/11 | 合格 |
| 芝 R/G | .62〜1.46 | .73 | .89 | 14/14 | 合格 |
| 砂利 R/G | 1.12〜1.47 | 1.46 | 1.24 | 10/10 | 合格 |
| 日なた／日陰 | 8.3〜35.3 | 70 | 15.6 | 2/2 | 合格 |
| **空 B/G** | 1.32〜1.64 | 1.88 | 1.46 | **6/9** | **不合格（7/9 以上が必要）** |

- 空の不合格の内訳: 低い側 woodfast 1.292・back 1.311、高い側 local-turn1 1.770。既定の太陽でも 6/9（1.653、1.694、1.873 が高い側）。値を何度も変えたので、ここで止めた。基準は緩めていない。
- 既定の太陽: 路面・芝・砂利は全視点が中、縁石の赤 10/11。日なた／日陰は1視点が 6.3 で下に外れた（上限だけの合格条件は満たす）。
- 小雨は路面・芝・砂利が全視点で中。空 B/G 1.13 は写真（晴れ）より白く、第4段で合わせる。
- 遠景の鮮やかさ（.64、7/7 が下）と木／芝は第2段の範囲。

### 確認

- digest: S1 `0x012d0a0acfd7b1ae`、S2 `0x56da197061a57469`、S3 `0xc7aca0f21823446a`、S4 `0x539207f987d8c502`。4つとも基準と同じ。
- `cargo test --release`: 1196 合格、2 失敗、156 無視。失敗は `paired_handover_keeps_a_real_shoulder_open` と `formula_narrow_outward_wall_can_recover_when_clear`。どちらも TODO.md に登録済み。
- 自己テスト4つは終了コード 0。自動テスト Dust 2件・SurfaceWear・Crowd・Paddock は成功（`Crowd.HWRTGeometry` は `-nullrhi` では必ず失敗するので GPU ありで成功を確認）。
- 決定性（S1〜S3、gate・edgehairpin・road）: 60 秒→95→20→60 秒とシークした絵の差 0.68〜0.81 は、止めたままの揺れ 0.71〜0.80 と同じ。
- KJ の指示（2026-12-25「検証と手戻りは最低限」）で、項目ごとの速さの測定はやめ、段の終わりに基準版と1回ずつ比べた。

### 契約と違うところ

- A1 の「焼いた高さの模様からの法線マップ」は新しく作らず、既にある骨材の法線の強さを変えた。
- 秋の舗装ランオフの近景と、昼の火花の写真は見つからなかった。

### 速さ（段の終わり。Shipping、基準版と第1段の版を1回ずつ。GPU ドライバー 621.47）

| 場面 | GPU 平均 前→後 | GPU p95 の差 | ゲーム p95 の差 | 33 ms 超 |
|---|---|---|---|---|
| S1 GT3 | 12.52 → 12.48 | -0.20 | **+0.54** | 0 → 0 |
| S2 一般車 | 14.23 → **14.35** | +0.20 | -0.19 | 0 → 0 |
| S3 フォーミュラ | 11.11 → 11.44 | +0.45 | +0.14 | 0 → 0 |
| S4 小雨 | 13.30 → 13.22 | -0.27 | -0.48 | 0 → 0 |
| S5 コックピット | 16.19 → 16.24 | +0.11 | -2.68 | 0 → 0 |

- VRAM の中央値は 3.9〜4.5 GB で変わらない。
- **S2 は上限 14.0 ms を超えた。** 基準版も 14.23 で超えていて、段の分は +0.12。第0段（ドライバー 621.40）では 13.34 だった。ドライバーが理由かは切り分けていない。
- **S1 のゲーム p95 +0.54 は上限 +0.5 をわずかに超えた。** 1回ずつの値で、ほかの場面は減っているので揺れの可能性が高いが、測り直していない。
- 2026-12-25 23:13:04〜06 に KJ が GPU ドライバーを 621.40 から 621.47 へ更新し、測定中の版が 23:13:10 に GPU デバイス喪失で落ちた。更新後は同じ条件で完走。上の表はすべて更新後の値。第0段の数値とは直接比べない。

### 未達のまま残したもの

- 空 B/G（6/9）。
- A5: フォーミュラの跡は、記録には2周で 225 個ある（GT3 1493、一般車 522）が、滑りが小さく（中央値 .148）薄いので、撮った画像では見分けられない。「3クラスで見える」は満たしていない。
- 動画は作っていない（KJ の「検証は最低限」に合わせた）。

### 画像

`target/course-vfx/sheets/` の `stage1_A.jpg`・`stage1_B.jpg`（前・後・写真）、`stage1_marks.jpg`（跡の前後）、`stage1_marks_gate.jpg`（一般車とフォーミュラ）。
