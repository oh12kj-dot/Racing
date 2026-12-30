## 第7段: 順位表・帯の表示と実況
1. 上の帯に天気のアイコン・空の時刻・路面の濡れ具合、順位表に車ごとのタイヤの種類（順位表の下のパネルの作り直し PR #92 が master にあればそのタイヤの表示に合わせる）。字幕の設定で日本語も。表示だけを消す起動オプション -SimAppNoConditionsHud。
2. 実況と場内放送: 出来事（雨が降り始めた、雨のタイヤに替える車が出た、路面が乾いてきた、スリックに戻す車が出た、ライトが点いた）ごとに一言（英語の声と日本語字幕）。記録にその出来事があるときだけ。tools/ue_build/ の render_race_speech.py・render_venue_pa.py・check_voice_semantics.py の決まりに合わせ、BANNED を緩めるときは必要な語だけを BANNED_ALLOWED に足す。車の音の作業が master に入っていなければ、文の表と音声の生成までにして止まる。
3. 確かめ: 耳で聞く束（target\weather-time-YYYYMMDD\listen\）と、言った出来事と記録の照合の表。
4. 点検を受け、報告して止まる。

