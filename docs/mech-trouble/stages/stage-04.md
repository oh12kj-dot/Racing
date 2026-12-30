## 第4段: FFI と画面と音
1. sim-ffi: 車ごとのトラブルの状態と理由を返す関数を足す（今ある関数と構造体は変えない）。ABI を 1 つ上げ、ヘッダーを生成し直す。レースの設定（RaceSetup.json の mech_trouble、行、起動オプション）。
2. UE: SimRecording にフレームごとの状態、RaceHud の印、RaceHudCarPanel の表示、新しい RaceMechTrouble（湯気、煙、つぶれたタイヤ）、車の音（変速、出力低下）、ディレクターの出来事。早送りと巻き戻しで見た目が同じこと。
3. 確かめる: UE のビルドと `run_checks.py --level quick --changed`、描き方を変えた画面だけの画像（トラブルの場面の保存点から）。
4. → 報告して止まる（画像の縮小版を並べる）。

