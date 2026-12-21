"""Lines of docs/commentary/design-contract.md (cues 146-160, cast slots 233-238 and the extra wordings).

Each line is (english, japanese). Roles are set by render_race_speech.py: CAST presenter, ANALYST analyst, PIT pit
reporter, ENG engineer, DRIVER driver. No personal pronouns, nothing from BANNED, and no claim about the race that the
game does not check against the recording before it plays the line.
"""
from __future__ import annotations

# 146-148: the analyst's answer after the presenter reads a gap, by which way the gap moved since it was last said.
GAP_TREND_CLOSER = [
    ("And that's coming down every lap.", "毎周、確実に縮まっています。"),
    ("They're eating into it, a little at a time.", "少しずつ差を削っています。"),
    ("Closer than last time we looked.", "前に見たときより近づいています。"),
    ("That gap is shrinking.", "差は縮まっています。"),
]
GAP_TREND_STEADY = [
    ("Much the same as last time. Neither one is giving an inch.", "前回とほとんど同じ。どちらも一歩も引きません。"),
    ("Holding steady. This could go on for a while.", "差は安定しています。しばらく続きそうです。"),
    ("No real change there.", "大きな変化はありません。"),
]
GAP_TREND_WIDER = [
    ("That's grown since we last looked.", "前に見たときより広がっています。"),
    ("The car in front has found a bit of breathing room.", "前の車が少し余裕を作りました。"),
    ("Slipping away a little now.", "少しずつ離れていきます。"),
]
# 149: the payoff of a storyline set up earlier in the race (the big mover). A position slot follows.
STORY_PAYOFF = [
    ("Remember the one we picked out earlier? Now up to", "序盤にお話しした1台を覚えていますか。今は"),
    ("We said to keep an eye on this one. Now running", "注目と言っていたこの車、現在"),
    ("The climb goes on. That's", "まだ上がってきます。これで"),
]
# 150: a projection from the recorded gaps. A slot "about N laps." follows.
PROJECT_CATCH = [
    ("At this rate, they'll be on the back of the car ahead in", "このペースなら、前の車に追いつくまで"),
    ("If it keeps coming down like this, that gap is gone in", "この調子で縮めば、差がなくなるまで"),
    ("Closing fast. At this pace, catching in", "急速に接近中。このペースなら追いつくまで"),
]
# 151-153: the analyst's prediction, and the word once the recording has settled it.
PREDICT_MOVE = [
    ("I think a move is coming here. They're too close to stay patient.", "ここで仕掛けると思います。これだけ近いと我慢できないでしょう。"),
    ("Watch this. I'd be surprised if this lasts another lap.", "見ていてください。このままあと1周持つとは思えません。"),
    ("My feeling is the car behind goes for it soon.", "後ろの車は近いうちに仕掛けると見ています。"),
    ("Something is going to give here, I can feel it.", "ここで何か起きる気がします。"),
]
PREDICT_RIGHT = [
    ("There it is. I said a move was coming.", "ほら、仕掛けると言ったでしょう。"),
    ("Called it! That's the move.", "読みどおり！ 仕掛けました。"),
    ("Just as we thought.", "予想どおりです。"),
]
PREDICT_WRONG = [
    ("Well, I got that one wrong. The car in front has kept them behind.", "読みが外れました。前の車が抑えきっています。"),
    ("So much for my prediction. Very well held by the car in front.", "私の予想は外れですね。前の車が見事に守っています。"),
    ("I'll take that one back. No move yet.", "さっきの予想は撤回します。まだ動きはありません。"),
]
# 154: an aside for a quiet moment. Nothing about the race in progress, a car or the track.
ASIDE = [
    ("You know, the hardest thing in a race like this is staying patient for the whole distance.",
     "こういうレースで一番難しいのは、最後まで我慢し続けることなんです。"),
    ("I always say the first lap tells you who's brave, and the last lap tells you who's clever.",
     "最初の周で勇気が、最後の周で賢さが分かる、と私はいつも言っています。"),
    ("I did a bit of racing myself, a long time ago. Never quite this tidy.", "私も昔は少し走っていましたが、ここまできれいではありませんでした。"),
    ("Somewhere in the pit lane, somebody is staring very hard at a timing screen right now.",
     "今ごろピットのどこかで、誰かがタイミング画面をじっとにらんでいるはずです。"),
    ("The cars look calm on television. Inside the cockpit it's anything but.", "テレビで見ると落ち着いて見えますが、コクピットの中はまったく違います。"),
    ("Spare a thought for the tyres. They're doing more work than anyone today.", "タイヤに同情しますね。今日一番働いているのはタイヤです。"),
    ("Some drivers talk on the radio all race. Others you barely hear from.", "無線でずっと話すドライバーもいれば、ほとんど話さないドライバーもいます。"),
]
# 155-156: after the wrap-up, the presenter names the driver of the day (the name follows), the analyst says why.
DRIVER_OF_DAY = [
    ("And our driver of the day,", "そして、今日のドライバー・オブ・ザ・デイは"),
    ("Our pick for driver of the day,", "私たちが選ぶ今日のベストドライバーは"),
]
DRIVER_OF_DAY_WHY = [
    ("Made up more places than anyone else today.", "今日、誰よりも多く順位を上げました。"),
    ("Nobody gained more ground from the grid.", "グリッドから最も順位を上げました。"),
]
# 157: the pit reporter after the team's call to come in, heard in the broadcast.
RADIO_BOX = [
    ("That's the call to come in. All eyes on the stop now.", "ピットインの指示が出ました。ここからは作業に注目です。"),
    ("So they're bringing it in. Let's see where they come out.", "ピットに呼び戻しました。どこで戻るか見てみましょう。"),
    ("The call is made. Now it's down to the stop and the out lap.", "決断が下されました。あとは作業とアウトラップ次第です。"),
]
# 158: strategy, from the stop count in the recording.
STILL_TO_STOP = [
    ("Hasn't been in yet.", "まだピットストップをしていません。"),
    ("Yet to stop.", "まだピットに入っていません。"),
    ("Not been into the pits yet.", "まだピットに入っていない1台です。"),
]
# 159: a hot take of the closing gap (the closing laps, a gap under 0.6 s). A gap slot follows.
GAP_DOWN_HOT = [
    ("Closing right in, and it's down to", "どんどん迫る、差は"),
    ("Here they come! The gap is just", "来ました！ 差はわずか"),
]
# 160: the driver asks, the engineer answers with a number piece (team radio, open-ended like cue 56).
RADIO_ASK_GAP = [
    (("What's the gap ahead?", "前との差は？"), ("Gap ahead,", "前との差、")),
    (("Gap to the car in front?", "前の車との差は？"), ("To the car in front,", "前の車まで、")),
    (("How far is the car ahead?", "前の車までどれくらい？"), ("Car ahead is at", "前の車まで、")),
]

# Extra wordings for the calls heard most (stage 2, P). Keys are cue names; each entry is one more wording.
MORE_CAST = {
    "CastGapChasing": [("Hunting down the car in front, gap is", "前の車を追い詰める、差は"),
                       ("On the chase. The gap,", "追走中。差は"),
                       ("Trying to reel them in. It's", "引き寄せにかかっています。差は")],
    "CastLeadingBy": [("Out in front by", "先頭、リードは"), ("Clear at the front, by", "トップを走り、差は")],
    "CastOnAirBattle": [("Not letting the car in front settle.", "前の車を落ち着かせません。"),
                        ("Glued to the back of the car ahead.", "前の車の真後ろにぴたりとついています。")],
    "CastPassWhere": [("Through, and it's done,", "抜き去りました、"), ("And that's the move,", "決まりました、")],
}
MORE_ANALYST = {
    "CastWhyBrake": [("Later on the brakes, and that was enough.", "ブレーキを遅らせ、それで十分でした。")],
    "CastWhyExit": [("Carried more speed out of the turn, and that made it easy.", "コーナー出口の速度で上回り、楽に抜きました。")],
    "CastWhyTow": [("Sat in the slipstream, then pulled out at just the right time.", "スリップストリームに入り、絶妙なタイミングで抜け出しました。")],
    "CastLeadPressure": [("The leader can feel them now. Every corner counts.", "トップも背後を感じているはずです。1つ1つのコーナーが勝負です。")],
    "CastClosing": [("Second's coming. Bit by bit, that gap is going.", "2位が迫ります。少しずつ差がなくなっていきます。")],
}
# Pairs (presenter, analyst) for cues mixed lead-by-reply (COMBINE): same two roles in every wording.
MORE_PAIR = {
    "CastAskBattle": [(("Have they got enough to get by?", "抜けるだけの速さはあるでしょうか？"),
                       ("Close enough to try. Getting it done is another matter.", "仕掛けられる距離です。決められるかは別ですね。")),
                      (("What does the car behind need here?", "後ろの車には何が必要でしょう？"),
                       ("One clean exit. Then it's a drag race to the next corner.", "きれいな立ち上がりが1回あれば。あとは次のコーナーまでの勝負です。"))],
    "CastPass": [(("Past, and into the place!", "抜いて、順位を上げました！"),
                  ("Nicely judged. No hesitation at all.", "見事な判断です。迷いがありませんでした。"))],
}
# Driver replies (radio): more than "Copy". Cue number -> extra replies (MAX_REPLIES caps the total at 3).
MORE_REPLIES = {
    9: [("Thanks, clear.", "ありがとう、クリアね。")],
    12: [("Yes! Let's go!", "よし！ いくぞ！")],
    13: [("Ugh. I'll get it back.", "くそっ。取り返す。")],
    49: [("Understood, saving it.", "わかった、セーブする。")],
    52: [("That felt great!", "最高のスタートだった！")],
    53: [("Yeah... not ideal. I'll fight back.", "ああ…よくないな。巻き返す。")],
    71: [("Three to go, got it.", "あと3周、了解。")],
    76: [("Good, I'll keep it there.", "よし、このままいく。")],
    79: [("I can feel them. On it.", "感じてる。任せて。")],
    80: [("Nice. I'll push on.", "いいね。このまま攻める。")],
}


def catch_slots(words):
    """Cast slots 233-238: "about two laps." ... "about seven laps." (file castnum-lc2 ... lc7)."""
    return [(f"lc{n}", f"about {words[n]} laps.", f"about {n} laps.", f"約{n}周。") for n in range(2, 8)]
