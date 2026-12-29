# F1 作り直しの記録（全チーム共通）

## 準備（2026-12-28）
- 基準のコミット: `89225d28df8ce05f636f7f6ee22376ab16a6e8fc`（origin/master）。作業ブランチ `f1-rebuild-20261228`。
- 作業フォルダ: プロンプトは ue/Content のあるいつもの作業ツリーを指定しているが、今の CLAUDE.md は本体のフォルダでブランチを切り替えないと決めている。そのため、セッション用の作業ツリー（orca の langouste）で作業する。素材はビルドの前に `build/shared` へのジャンクションでつなぐ（docs/worktrees.md と同じ形）。
- 着手時: 作業ツリーも本体もコミットしていない変更なし。動いていたのは `race-setup-20261227` の `cargo test` だけ。
- `clean_workspaces.py check`: FAIL 0、WARN 1。

### ほかの作業が変えているファイル
- driving・sound・optimize を名前に含む未マージの origin のブランチは6本（`driving-prompt-2026-12-25`、`fix/driving-core-1215`、`optimize-prompt-2026-12-26`、`rescue/20261221-sol-driving-audit-1220-haz-note-wt`、`rescue/20261221-wt-driving-gt3-1220`、`sound-real-prompt-2026-12-25`）。ue/Source/RaceSpectator/ と assets/vehicles/ の変更は**どれも0件**。プロンプトの決まりで触れなくなるファイルはない。
- 決まりの対象外だが今動いている作業: `race-setup-20261227`（未マージ）が ue/Source/RaceSpectator の48ファイルを変えている。この作業と重なりうるもの: `FormulaGrid.cpp`（台数の数行）、`CourseLook.h`、`RaceField.cpp`、`RaceStartup.cpp`、`RaceMenuFlow.cpp`、`RaceStartMenu.cpp`、`RaceBroadcastIntro.cpp`、`SimAppOptionTable.inl`。
- `personality-20261227`、`snapshot-20261228`、`接触とペナルティ` は ue/ と assets/vehicles/ を変えていない。

## 座標
- 記録は X が前、Z が上、原点は車軸の中点の真下の路面、cm。`FormulaGrid.cpp` と同じ。
- `FormulaGrid.cpp` の +Y は車の**右**（車輪の並びが左前・右前・左後・右後で、`Side` が −1・+1）。CLAUDE.md 6節の車両ローカルとは X→+X、Y→+Z、Z→+Y。

## 直す前の AX-26（コードを取り出して数えた。UE は動かしていない）
| | 三角形 |
|---|---|
| 車体（Tub） | 33,224 |
| ヘルメット | 4,200 |
| ハンドルと計器 | 4,714 + 92 |
| 車輪4つ | 20,464 |
| 合計（腕を除く） | 62,694 |

- 部品18（車体、ヘルメット、ハンドル、計器、車輪4、腕と手10）、マテリアル1（M_GT3CabinStable）。
- 車体の範囲: X −243〜293、Y ±91、Z 4.7〜96.8 cm。

## チーム名と実況
- 音声のうち `k1`〜`k24`（ECall::CastTeam）が架空のチーム名を読む。使うのは `DispatchBackground`（選手紹介）の1か所。国とスタート位置の言い方も同じ所から選ばれる。
- KJ の決定（2026-12-28）: 実在のチーム名で読み上げる（DESIGN-CONTRACT.md 9節）。

## 回数（第1段）
- 絵を出した起動は11回、合計 約6分（ガレージ6回、スタートの短い場面5回）。やり直しは排気のゆらぎの比較の2回（カメラが固定でなかった）。
- 絵を出さない起動: ピットの検査（1回、アプリ3回）、S1〜S4（2周のレース4本、5分）、メニューの検査（3分39秒）。
- フルレース: 0回。
- 計算だけ: 製品ダイジェスト7種を2回（基準と最後）、`cargo test --release` 1回（15分）。
- 一覧は `target/car-references/f1/runs/runs.csv`（git には入れない）。`digest7` の1行は、パッケージの指定の誤りで動かなかった回。
