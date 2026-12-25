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
