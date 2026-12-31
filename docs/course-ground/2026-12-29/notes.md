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

## 第0段の結果（21:15）

原因と直し方の案は [00-patchwork.md](00-patchwork.md)。UE の起動 28 回、Development 版のビルド 3 回。
KJ が見た所はヘアピンの塀の内側（2026-12-29）。枯れた芝は演出なので残す。

- 雨の基準の連番（019）は 600 秒の上限で切れ、最後の視点 fast の再生中だけ欠けた（1970/2160 枚）。ほかの視点には影響しない。
- 層の色分けは、日の強い所で白く飛ぶ（nearverge、rig13 の一部、at_3700）。その数は使っていない。
- 次は KJ の返事待ち（第1段に進むか、ピットの建物のまわりを何にするか、ドライバーの作業との順番）。
- `run_checks.py --level quick --changed`（18 秒）: options、structure、cpp-tests、python-tests は合格。**build、digest-s1、visual-quick は未実施**（道具の表示は FAIL。比べる元のパッケージがこの PC に記録されていない）。
  記録には Development と Shipping の 2 つのパッケージと撮影が要り、1 回 10 分の上限を超えるので KJ に聞く。Development 版のビルドと起動は、撮影のたびに終了コード 0。
  基準のコミットの画像とも比べていない（同じビルドの 2 回の撮影が揺れの範囲であることだけ確かめた）。足したのは、スイッチが無ければ動かない QA の部品だけ。
- 21:15 に見ると、master は `17703f31` に進み、予選が入っていた（`SimAppOptionTable.inl` と `RaceSpectatorQa.cpp` が重なる）。第1段の前に取り込む。
- ドライバーの作業（`wt-driver-redesign`）はまだ master に無い。第1段の案は `RaceField.cpp` を触らない見込み。

## 第1段の結果（2026-12-29）

[01-seams.md](01-seams.md)。UE のビルド 3 回（許可は 5 回まで）。速さだけ未測定。KJ の返事待ち（v2 の見た目でよいか、速さをいつ測るか、第2段へ進むか）。

## 第2段の結果（2026-12-30）

[02-sparse.md](02-sparse.md)。何も足していない。第1段の直し残し（芝の黒い線）を直し、速さも測った（合格）。UE のビルドは第1段の許可 5 回を使い切ったので、第3段の前に新しい許可が要る。KJ の返事待ち: 足す物と、重さの上限をどうするか。

## 第3段はやらない・第4段のまとめ（2026-12-30）

KJ「何もたさなくて良いです。」第2段の案 6 つはどれも作らない。重さの上限（`docs/perf/budget.json`）も変えない。

- スイッチは第1段の `-SimAppGroundSeams=v2` だけ。既定は前の見た目のまま。
- 重さ: 最後のビルドの Shipping で測定済みで、その後コードを変えていないので測り直さない。前との差は合格（S4 の GPU p95 +.11 ms、ゲーム p95 +.17 ms、上限 +.3 ms）。`budget.json` の GPU 平均では、S2（14.01 → 14.02）と S4（14.10 → 14.25）が上限 14.0 を超える。どちらも既定ですでに超えている。
- 材質とテクスチャは足していないので、目録は変わらない。
- origin/master（afc42329）との取り込みは、試しの計算では衝突なし。まだ取り込んでいない。
- 未実施: master を取り込んだあとのビルドと確認、最後のビルドでの visual-quick、v2 を付けたダイジェスト、雨のときの新しい舗装とヘアピンの芝。
- 残る判断（KJ）: v2 を製品の既定にして master に入れるか。入れるには新しいビルドの許可が要る。

## 既定にして master とデスクトップへ（2026-12-30）

KJ「はい、デスクトップまで進めてください」。直した画を既定にした。`-SimAppGroundSeams=v2` はやめ、前の画に戻すときは `-SimAppLegacyGroundSeams`。上の節と 00〜02 にある `v2` は、今の既定のこと。

| 確認（master afc42329 を取り込んだあと） | 結果 | 時間 |
|---|---|---|
| ビルド（Development と Shipping） | 合格 | 246 秒 |
| options、structure、cpp-tests、python-tests | 合格 | 43 秒 |
| digest-s1（新しい画が既定） | **同じ** | 73 秒 |
| 雨の固定視点 10 か所、前と今（[12_rain.jpg](12_rain.jpg)、左が前） | ヘアピンの芝の段差と黒い線、ピット裏の土が消えた。新しい崩れなし | 約 4 分 |
| Shipping の起動と、晴れの 6 視点 | 終了コード 0。スイッチなしで新しい画 | 54 秒 |

走らせていない: visual-quick（比べる元が前の画なので、変えた所が必ず違うと出る。代わりに上の視点を目で見た）、速さ（第2段の終わりに同じ描き方で測った）、レースの計算の試験（crates を変えていない）。
`budget.json` の GPU 平均は、市販車と雨で上限 14.0 ms を 0.02 ms と 0.25 ms 超えている（直す前から超えていた。KJ に伝えたうえでの反映）。上限の数字は変えていない。
