# 車パネル: 着手前の確認と、今のパネル（2026-12-27）

## ほかの走っている作業（最初に確認）

基準は `c3c517b5`（= origin/master）。

| 作業 | このパネルで触るファイルとの重なり |
|---|---|
| 最適化（optimize） | master に入っている。ブランチは残っていない |
| F1 の車（`origin/f1-car-references-2026-12-21`） | なし |
| 走り方 v2（`porpoise`、作業中） | なし（`sim-core` / `sim-driver` / `sim-session`） |
| 音（`shrimp`、作業中） | `docs/simapp-options.md`（起動オプションの一覧。小さな競合の可能性あり） |

古い実験ブランチ（`codex/gt3-nine-1213`、`impl/road-*`、`lab/road-launch-1214` など）には `RaceHud.*` や `crates/sim-ffi` の変更が残っている。約 2 週間前のもので master より約 1000 コミット遅れ、作業フォルダもないため「走っている作業」とは数えず、止めなかった。

## 今のパネル（1080p）

- 場所と大きさ: タワーの 8 px 下。たたんだ形は x 24〜362 / y 367〜485（338×118 px、画面の 17.6% × 10.9%）。全部表示は幅約 590 px、y 644〜826。
- 中身: 車番・順位・周回（14 pt 黄）／LAST BEST CUR（13 pt）／KM/H・ギア・回転数（13 pt）／THR・BRK の細い棒（文字 10 pt）。全部表示だけ: セクター、タイヤ（1 行、前後 2 つの温度）、燃料とピット回数。
- 見づらい理由: 全部が同じ大きさの白い 1 行文字。車の名前がない。回転数の上限がわからない。タイヤは全部表示のときだけで、残量がない。
- 4k では DPI が 2.0 なので、大きさは 1080p の 2 倍。
- コード: `RaceHud.cpp` の `MakeCarPanel`、`RaceHudDesk.cpp` の `FillPanel`。

画像は [before/](before/)（車・場面は [notes.md](notes.md)）。

## メモリ

`sizeof(FSimFrame)` = 11,136 バイト。S1 の `max_frames` = 61,201（約 650 MiB）。
