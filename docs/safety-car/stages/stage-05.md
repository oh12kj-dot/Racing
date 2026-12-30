<!-- toc:begin -->
全段の目次（▶ が今の段。後の段とぶつかる作り方をしないため。後の段の中身が要るときは、その段のファイルを読む。止まるかどうかは 00-shared.md の決まりのとおり）
- 第0段: 棚卸しと、今のレースで起きている出来事の数（何も変えない）
- 第1段: 設計（Design Contract）
- 第2段: レース管理（走りはまだ変えない）
- 第3段: 走り
- 第4段: 画面
- ▶ 第5段: 実況と場内放送
- 第6段: 全体の確認
<!-- toc:end -->

## 第5段: 実況と場内放送
1. 準備 4 の調べ直し（車の音の作業が master に入ったか）。入っていなければ、文の表と音声の生成までにして、RaceAudio の変更の前で止まる。
2. 文の表: FCY が出た、SC が出た、SC はこの周で戻る、再開（緑）、の英語と日本語字幕（各 3 通り以上）。場内放送の文も。原因を言わない。render_race_speech.py と render_venue_pa.py の BANNED_ALLOWED に、これらの文だけ "safety car"・"yellow"・"flag" を許す。docs/commentary/design-contract-2.md と docs/commentary-common-gaps.md の「SC は言わない」に、この作業で何を言うようにしたかを書く。check_voice_semantics.py の自己試験に、合格と不合格の例を足す。
3. 音声を事前に作る（Kokoro → 放送の声は Chatterbox。文面のハッシュのキャッシュで既存の文は作り直さない。場内放送は今の場内放送の作り方）。distribution.py の SPEECH_BANK_SIZES を直す。素材の印があれば従う。
4. RaceAudio と RaceVenuePA に、中立化の出来事を、話す価値で選ぶ仕組みの中で優先の高い候補として足す。CastYellow（局所の黄旗）とは、同じ出来事で二重に話さない決まりにする。-SimAppNoSafetyCarDisplay で消える。
5. 確かめ: 第3段の場面のうち 3 つだけを、ログ（voice_cast など）を残して走らせ、check_voice_semantics.py で合格の基準 11 を確かめる。KJ が聞く束（場面ごとの短い音声と字幕）を target\safety-car-YYYYMMDD\listen\ に置く。
6. 独立した点検を受け、報告して止まる。

