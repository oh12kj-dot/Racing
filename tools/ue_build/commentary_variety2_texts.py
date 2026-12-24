"""Lines of docs/commentary/design-contract-2.md. Stage 1: the analyst over a replay (cues 161-168).

Each line is (english, japanese), in the analyst's voice. They name no car: a replay shows the cars without the live
name tags. No personal pronouns, nothing from BANNED, no cause, blame or consequence. The "on" and "out" lines state
what the recording of the same clip shows (the car moves on, rejoins, or one of the two spins, goes off or crawls).
"""
from __future__ import annotations

REPLAY_SPIN = [
    ("Here's the moment. The rear lets go, and round it goes.", "この瞬間です。リアが流れて、回ってしまいました。"),
    ("Watch the back of the car. It just comes round.", "車の後ろに注目。そのまま回っていきます。"),
    ("That's where the grip runs out.", "グリップがなくなったのはここです。"),
    ("And round it goes.", "そして、回りました。"),
]
REPLAY_SPIN_ON = [
    ("All the way round, and then straight back to work.", "大きく回って、すぐにまた走り出しています。"),
    ("Round it goes, but the car is moving again.", "回りましたが、また動き出しました。"),
    ("A spin, and away again.", "スピンして、再び走り出します。"),
]
REPLAY_CONTACT = [
    ("There's the touch. Two cars, one piece of road.", "ここで当たっています。1台分の場所に2台です。"),
    ("Watch how close they get. There, they touch.", "どれだけ近いか見てください。ここで触れました。"),
    ("Just a touch, and both carry on.", "軽く触れて、2台とも走り続けます。"),
    ("That's where they meet.", "2台が触れたのはここです。"),
]
REPLAY_CONTACT_OUT = [
    ("There's the touch, and one of them pays for it.", "ここで当たって、1台が大きく遅れました。"),
    ("They touch, and one car comes off worse.", "2台が触れて、1台のほうが大きく影響を受けました。"),
    ("You can see them touch, and one car loses out.", "2台が触れて、1台が後れを取ったのが見えます。"),
]
REPLAY_OFF = [
    ("Here it is. The car runs out of road.", "ここです。コースの幅が足りなくなりました。"),
    ("Watch it drift wide, and off it goes.", "外へふくらんで、そのままコースの外へ。"),
    ("That's where it leaves the track.", "コースを外れたのはここです。"),
    ("Wide, wider, and off.", "外へ、さらに外へ、そしてコースの外へ。"),
]
REPLAY_OFF_ON = [
    ("Off the road there, but back on again.", "ここでコースの外へ。でも、また戻ってきました。"),
    ("Wide and off, then back to the track.", "ふくらんでコースの外へ、そしてコースに復帰です。"),
    ("Off it goes, and finds the way back.", "コースを外れて、そして戻ってきました。"),
]
REPLAY_INTRO = [
    ("Let's see that again.", "もう一度見てみましょう。"),
    ("Here's another look.", "別の角度からどうぞ。"),
    ("Take another look at this.", "これをもう一度ご覧ください。"),
    ("Let's go back to that.", "さっきの場面に戻りましょう。"),
]
REPLAY_BACK = [
    ("Back to the live pictures.", "生の映像に戻りましょう。"),
    ("And we're back live.", "生中継に戻りました。"),
    ("Right, back to the race.", "では、レースに戻ります。"),
    ("Let's get back to the race as it stands.", "では、今のレースに戻りましょう。"),
]
