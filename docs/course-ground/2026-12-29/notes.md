# コースの地面の作業の記録（2026-12-29〜）

プロンプト: [COURSE-GROUND-PROMPT.md](../COURSE-GROUND-PROMPT.md)。ブランチ `course-ground-20261229`、基準 `4a391875`（origin/master）。
生の画像・ログ・CSV は `target/course-ground-20261229/runs/`（Git 管理外）。

## 準備で記録した状態（2026-12-29 19:15）

- 本体: `master` = `4a391875` = `origin/master`、変更なし。`dist/RaceSpectator/SOURCE_COMMIT.txt` = `ead95abe…`。
- 作業フォルダは `build/wt-course-ground-2`。`build/wt-course-ground` という空のフォルダが先にあった（19:10 作成、作った人は不明）ので、触らずに別の名前にした。
- まだ master に無い作業との重なり:

| 作業 | 重なるファイル | 中身 |
|---|---|---|
| `driver-redesign-20261229`（作業中、コミット前） | `RaceField.cpp`、`SimAppOptionTable.inl` | ドライバーの人形の引数 1 つと、スイッチ 1 行。地面・雨とは別の行 |
| `qualifying-20261229` | `SimAppOptionTable.inl` | 予選のスイッチの行 |
| `origin/art/venue-ground-1215`（12-21 で止まっている） | `TrackMesh.cpp`、`VenueScene.cpp`、`VenueFacilities.cpp` | 昔の退避。動いていない |
| 天気と時刻（PR #97） | なし | プロンプトだけで、実装は始まっていない |

- 止まる条件の「RaceField.cpp を変えている作業がある」に当たるので、第0段（見た目を変えない）まで進めて止まり、KJ に聞く。第0段では `RaceField.cpp` を変えない。
- KJ の画像や場所の手がかりは無かった。

## 第0段で撮るもの（撮る前に決めた）

共通: Development 版、1920×1080、種 1812594824、`-SimAppVenueWalls`、レース時刻 60 秒で一時停止。ショートカットにある `-SimAppPersona -SimAppPenalties` はレースの計算の設定で地面の描画に関わらないので付けない。

| 場面 | 視点 |
|---|---|
| S1 昼（`-SimAppSunPath=noon`）、つぎはぎ | 既存: road marshal edgefast edgehairpin edgelast gravelexit fast stands meadow rig1 rig8 gate。足した視点: topstraight topclose topfield topentry toprunoff（真上から）、nearroad nearentry nearverge（低い位置） |
| S1 既定の太陽 | nearroad、gravelexit、meadow |
| 切り分け（S1 昼） | つぎはぎの出た視点だけ。スイッチ 7 種と `viewmode unlit` |
| S4 雨、ちらつき | road edgehairpin gravelexit rig1 rig8 fast。30 コマ/秒の連番を、一時停止と再生中で |

足した視点と、連番を撮る `burst:名前,枚数`、`-SimAppSurfaceIdView` は QA の部品だけ。

## 測る値と、合格の値（第1段で使う。手本の写真を測ったあとに確定する）

| 値 | 測り方 | 仮の合格の値 |
|---|---|---|
| G1 境い目の段 | 層の境い目の両側の明るさの比と R/G の比（中央値） | 舗装どうし 1.10 倍以内、芝どうし 1.10 倍以内 |
| G2 補修の縁の線 | 真上の近い画像で、細くて暗い線の長さと、周りとの明るさの比 | 線の明るさが周りの .85 倍以上 |
| G3 繰り返し | 真上の画像の自己相関。15・34・43・72 m のずれの山 | 山の高さ .10 以下 |
| G4 格子 | 外の地面の 2 次元の周波数で、10 m の格子の山と周りの比 | 2 倍以下 |
| R1 ちらつき | 一時停止の連番で、隣のコマとの明るさの差の平均。晴れの同じ視点との比 | 1.5 倍以内 |
| R2 | R1 の差が、明るい点と暗い面のどちらに出るか | （原因の判断用） |
| 色の物差し | `metrics.py measure docs/course-vfx/masks.json` | 前のプロンプトの範囲のまま |
