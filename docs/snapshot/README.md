# レースの途中から再開する

同じ Release ビルドを使って保存・確認・再開する。リポジトリのルートで実行する。

```powershell
cargo build --release -p sim-session --features snapshot-file-tools --example snapshot
target/release/examples/snapshot.exe save gt3_5 --at lap:4-10s --out target/lap4.racesnap
target/release/examples/snapshot.exe run target/lap4.racesnap --for 30 --log target/lap4.csv
```

`--at tick:240` はシミュレーション開始から240 tick、`--at t:20` は青信号を基準とした20秒、`--at lap:4:car=3-10s` は車番号3 が4周目へ入る10秒前。車番号は1始まり。探索は1時間分、先読みして保持できる範囲は最大60秒。時刻は60 Hzの tick に丸める。場面を待ってから保存する場合は、1秒間隔のメモリ保存のうち直前のものから目的の tick まで復元して進める。

- `--info FILE` は見出しを表示する。本文の整合性は `run` で検査する。
- `verify CASE --at tick:240 --for 5` は連続走行と復元後を毎 tick 比較する。
- `checkpoints CASE --every lap --out DIRECTORY` はレース開始と先頭の周回境界で保存を並べる。 `--every 30` は30秒間隔。
- `scenario start|overtake|pit-entry|wall-recovery CASE [--index N]` は場面の少し前で保存する。 `--index` は0始まり。壁復帰は会場付き Formula（例 `F5`）を指定する。場面が発生しなかった場合は理由が出る。

プリセットの検証は `app5`、`gt3_5`、`gt3_8`、`gt3_5_rain`、`road`、`road_rain`、`legacy` を使う。 `legacy` の検証終点は9,000 tickで、チェッカー待ちは行わない。

## 診断ツールで区間だけ調べる

`drive_review` のモード（例 `G5C`）で保存し、同じモード・シードと `v2` で始まるタグを指定する。旧走行モードは `old-G5C` で保存し、タグの `v2` を省く。 `collision_eval` の `gt3`、`road`、`formula` にはそれぞれ `collision-gt3`、`collision-road`、`collision-formula` を使う。 `v2` の場合は保存ケース名に `-v2` を付ける。両ツールとも Release の `snapshot-file-tools` 機能でビルドし、従来の引数の末尾に `--from FILE --for SECONDS` を付ける。collision_eval の本数は1を指定する。

区間の集計では、接触・操舵・ペダル・追い抜きなどを指定範囲から数える。レース全体の結果として保存されている周回数や順位は、元のレースの値を表示する。診断ツールは別実行ファイルなので、同じビルドと構築条件を照合したうえで持ち込み扱いとして出力に印を付ける。製品のゲートには同一実行ファイル・同一入力の厳密復元を使う。

保存済みファイルの厳密な同一実行ファイル検証と時間比較:

```powershell
target/release/examples/snapshot.exe verify-file target/lap4.racesnap --for 30
target/release/examples/snapshot.exe scenario overtake app5
target/release/examples/snapshot.exe scenario pit-entry gt3_8
target/release/examples/snapshot.exe scenario wall-recovery F5
```

場面索引は `target/snapshots/scenarios.json`、個別保存はrevision/ケース・seedの配下。
場面の実発生tick、保存tick、長さtick、車番号（1始まり）を記録する。追い抜きは
実PassEventの8秒前から15秒、pit-entryは実入庫10秒前からPitControl::Doneの5秒後、
wall-recoveryは実壁拘束をコース外で確認したrejoin開始3秒前から走路内で復帰完了まで。
実在しない場面はエラーとして終了する。人工イベントは生成しない。

`run --log` はdrive_reviewと同じ観測列（速度km/h、車番号1始まり）に
`elapsed_s` と `run_state` を追加。tickは保存した絶対sim tick、interval集計は
復元点から加算した値のみ。`verify-file` は同じ実行ファイルで厳密に読み、独立Aと
全比較tickの動的byte、構築binding、観測を照合、T/end本文も全byte照合し、
比較計算時間を除いた開始からの走行時間とファイル読込・復元・区間走行時間を出す。
`drive_review` と `collision_eval` の別exe読込は診断carry-overの扱いでゲート外。