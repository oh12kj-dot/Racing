# 第0段 棚卸し（作業中）

## 準備と重なり

- 本体 `C:/AI/App_Dev/Racing` の開始時は master `c3c517b5d94e5cddfcd4e97de57003d09bb93f93`、未コミット変更なし。fetch 後の master...origin/master は 0 / 0。
- 作業ツリー `build/wt-personality-20261227`、ブランチ `personality-20261227`、プロンプト取込後の基準 `a2c53f818a611aea1691dff023bd5f8214efd406`。共有素材は `build/shared/ue-Content` を指し、1234 ファイル、差異なし（本体・release-trunk と同じ実体）。
- clean_workspaces check は 0 FAIL / 1 WARN、既存作業ツリーの削除候補 6 件。いずれも触らない。
- 未統合の 961 refs と指定範囲の変更ファイルを `target/personality-20261227/unmerged-branches.csv` に記録。`driving-v2-20261226` は未統合で `crates/sim-session/src/lib.rs` と sim-driver を変更中。作業ツリー porpoise にも同ファイルの未コミット変更あり。指定により第2段に入る前に判断が必要。
- `hud-panel-20261227` は `RaceHud.cpp`、`SimWorker.*` 等を変更、`sound-real-20261225` は `RaceAudio.*` を変更中。各段の前に再確認する。
- 配布の SOURCE_COMMIT は `c3c517b5d94e5cddfcd4e97de57003d09bb93f93-dirty`。デスクトップの Race Spectator.lnk は `C:/AI/App_Dev/Racing/dist/RaceSpectator/RaceSpectator.exe`、引数 `-SimAppVenueWalls`。

## 初期観察（未完）

- `abilities()` は 24 台分を固定 seed で生成。seeded_field は pace ±標準偏差 0.03、aggression と risk 0.06、consistency 0.04、error_rate 0.02 を揺らし、予選でソートする。Road は aggression ×0.80、risk ×0.75、error ×0.30。
- `defending_skill` と `wet_skill` は sim-driver 内で設定・検証以外の参照が見つからない（全リポジトリ横断の確認は未完）。走行上の効果は未測定。
- 現行 `drive_review` の CSV は車 ID、位置、操縦、接触などを記録するが、能力値、人物 ID、タイヤ摩耗を含まない。現在の名前は UE 側で作られ、sim に人物 ID がない。測定を始める前に不足項目を得る計測方法を確定する。
- RaceRoster の seed は `RaceStartup.cpp:520`、画面や実況の名前は RaceRoster の車番号から引く。経歴・苗字の音声は pool 番号、ラジオの声は車番号を基準とする。完全な利用先の表は未完。

## 検証・残作業

- レース 0 回、フルレース 0 回。ログからの相関集計 0 回。能力値の相関・7 種の digest・段末テストはいずれも未実施。
- 段末前に誤って `cargo test --release` を開始したが、コンパイル中に中止し、試験は実行されなかった。段末に改めて 1 回だけ行う。
- 能力値14項目の利用台帳、名前と実況の詳細、既存ログの精査、計測計画と計測、段末検証が未完。
