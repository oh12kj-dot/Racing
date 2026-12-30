## 第4段: 設定と受け渡し
1. RaceConditions と FRaceConditionsSettings（上の「共有するもの」）、文字の形の書き出し・読み込みと試験（知らない鍵を残す、壊れた値は既定に戻して記録する）。
2. 起動オプション（Contract 7）。docs/simapp-options.md と tools/list_simapp_options.py に足す。
3. FFI（Contract 8）と、UE の SimWorker・SimRecording の受け取り（フレームごとに雨の強さ・濡れ具合・空の時刻・車ごとのタイヤの種類）。今の開始メニューの晴れ・小雨はそのまま動くこと。
4. 設定画面の作業が master にあれば、その画面に時間と天気の項目を出し、その保存に入れる。無ければ画面は作らず、設定画面の作業に渡すメモ（鍵の一覧、選択肢、既定、説明の文）を docs/weather-time/YYYY-MM-DD/SETTINGS-HANDOFF.md に書く。
5. 点検を受け、報告して止まる。

