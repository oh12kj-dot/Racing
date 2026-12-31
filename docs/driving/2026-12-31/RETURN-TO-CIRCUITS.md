# サーキットの作業へ戻す引き継ぎ

2026-12-31。コース依存をなくす作業（`course-indep-20261231`）を先に master へ入れ、サーキット（`circuits-20261230`）があとから取り込む。まとめは [REPORT.md](REPORT.md)。

## ぶつかるファイル

`driver.rs`、`lateral.rs`、`rejoin.rs`、`lib.rs`（sim-session のグリッドの条件）。driver.rs、lateral.rs、rejoin.rs はこちらの形を採る。`CourseRules::aoyama_launch_corridor()` の呼び出しは要らない。試しの統合は 10 分かからなかった。

## `rules.json` の項目

| 項目 | 取り込んだあと |
|---|---|
| `start_corridor.turn_exit_m` | 残すなら、`World` を作る前に `track.set_start_turn_exit_m(値)` で渡す。または `start_turn.rs` の表に移す。二重に持たない |
| `start_corridor.blend_m`、`yield_m`、`isolated_s` | 要らない。共通の定数 |
| `grid.paired_formula`、`grid.paired_road` | 要らない。名前の条件が無い |
| `gravel_crawl` | 要らない。どのコースでも働く |

`build_selected_course` は、`start_corridor` と `gravel_crawl` を理由に拒否しない形にする。

## ハヤカゼ

- `start_turn.rs` の表に 1 行足す: `track: 0x17229e61b613b195`、`exit_m: 915.0`。焼き込みのラインか形を変えたら測り直す。
- 中心線の枠は残す（走行ラインに合わせた 2 列は白線に入らない）。GT3 と Road にも中心線の枠だと伝えて `CentrePaired` を使うのがよい。
- `measure_start_turn` は、GT3 の車種ごとの焼き込みを使うように直す。今の道具はハヤカゼで仮のラインを使い、954.5 m を出す。
- T4 は seed 42 が 2 件で不合格。原因と案は [03-hayakaze.md](03-hayakaze.md) の 5 章と 7 章。

## サーキット側の試しの環境

一時の作業フォルダ `build/wt-course-indep-hayakaze`（ブランチ `course-indep-hayakaze-20261231`、`e507f0b7` を未コミットでマージ）。
