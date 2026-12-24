"""Lines of docs/commentary/design-contract-2.md. Stage 1: the analyst over a replay (cues 161-168).
Stage 2: where one car gains on the next, and the strategy (cues 169-179); stage 3: calm and hot versions of the
battle lines, and the time before the race (cues 180-189). See the notes at each list.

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

# Stage 2 I (cues 169-173), the presenter, after the name of a car of the pair on screen. True of the last two laps
# in the recording (0.10 s in one part of a corner, 4 km/h, 5 m), and no reason is given. "into Turn N." or "out of
# Turn N." (cast slots 210-229) follows the corner and braking lines.
CORNER_GAIN = [
    ("Quicker than the car ahead, two laps running,", "2周続けて前の車より速い、"),
    ("Taking time out of the car in front, two laps in a row,", "2周続けて前の車との差を詰めた、"),
    ("Two laps running, that's quicker than the car ahead,", "2周続けて前の車を上回っている、"),
    ("Finding time on the car in front, this lap and last,", "この周も前の周も、前の車よりタイムを稼いだ、"),
]
CORNER_LOSE = [
    ("Losing time to the car ahead, two laps running,", "2周続けて前の車に離される、"),
    ("Slower than the car in front, two laps in a row,", "2周続けて前の車より遅い、"),
    ("Giving time away to the car ahead, this lap and last,", "この周も前の周も、前の車にタイムを失った、"),
    ("Two laps running, that's time lost to the car in front,", "2周続けて前の車に遅れを取っている、"),
]
STRAIGHT_BEHIND = [
    ("Faster than the car in front down the long straight, two laps running.", "長いストレートでは、2周続けて前の車より速いです。"),
    ("Two laps in a row, a higher top speed than the car ahead.", "2周続けて、最高速で前の車を上回っています。"),
    ("More speed than the car in front on the longest straight, this lap and last.", "いちばん長いストレートで、この周も前の周も前の車より伸びています。"),
]
STRAIGHT_AHEAD = [
    ("Faster than the car behind down the long straight, two laps running.", "長いストレートでは、2周続けて後ろの車より速いです。"),
    ("Two laps in a row, a higher top speed than the car behind.", "2周続けて、最高速で後ろの車を上回っています。"),
    ("More speed than the car behind on the longest straight, this lap and last.", "いちばん長いストレートで、この周も前の周も後ろの車より伸びています。"),
]
BRAKE_LATER = [
    ("Braking later than the car ahead, two laps running,", "2周続けて前の車より奥でブレーキ、"),
    ("Later on the brakes than the car in front, two laps in a row,", "2周続けて前の車よりブレーキが遅い、"),
    ("Going deeper than the car ahead before braking, this lap and last,", "この周も前の周も、前の車より奥までブレーキを待った、"),
]
# Stage 2 H (cues 174-176), the analyst, once both cars have stopped: the order timed before and after the stops.
UNDERCUT = [
    ("Behind before the stops, in front after them, and first to stop. That's the undercut.",
     "ストップの前は後ろ、終わってみれば前。先に入った車です。アンダーカットです。"),
    ("First to stop, and the order has turned around. A proper undercut.",
     "先にピットに入って、順番が入れ替わりました。見事なアンダーカットです。"),
    ("In first, and now ahead of the car that stayed out. The undercut has worked.",
     "先にピットに入り、コースに残った車の前に出ました。アンダーカット成功です。"),
]
OVERCUT = [
    ("Stayed out longer, and comes out of it in front. That's the overcut.",
     "長くコースに残って、前に出ました。オーバーカットです。"),
    ("Behind before the stops, ahead after them, and by stopping later. The overcut has worked.",
     "ストップの前は後ろ、今は前。あとから入って順番を変えました。オーバーカット成功です。"),
    ("Second to stop, and the place is gained. An overcut.",
     "あとからピットに入って、前に出ました。オーバーカットです。"),
]
PIT_SAME = [
    ("Both have stopped now, and the order between these two hasn't changed.",
     "これで2台ともストップを終えて、この2台の順番は変わっていません。"),
    ("The stops are done for this pair, and it's the same order as before.",
     "この2台はストップを終えました。順番は入る前と同じです。"),
    ("Different laps for the stops, same result. No change between these two.",
     "入った周は違っても、結果は同じ。この2台の順番は変わりません。"),
]
# Cue 177, the presenter: the car of the pair whose tyres have done three laps fewer. What it is worth is not said.
FRESHER_TYRES = [
    ("On the fresher tyres of the two.", "2台のうち、タイヤが新しいのはこちらです。"),
    ("With fewer laps on the tyres than the other car here.", "もう1台より、タイヤの周回数が少ない状態です。"),
    ("Has the newer set of tyres in this pair.", "この2台では、こちらのタイヤのほうが新しいです。"),
    ("Running the younger tyres here.", "こちらのほうが、使った周回の少ないタイヤです。"),
]
# Cues 178-179, the presenter: the pace mode of the car on screen has just changed.
PACE_PUSH = [
    ("Switched to push mode now.", "プッシュモードに切り替えました。"),
    ("Pushing now. The pace mode has gone up.", "ここからプッシュです。ペースのモードを上げました。"),
    ("Into push mode for this part of the race.", "レースのこの場面で、プッシュモードに入りました。"),
]
PACE_SAVE = [
    ("Into save mode now.", "セーブモードに入りました。"),
    ("Saving now. The pace mode has come down.", "ここはセーブです。ペースのモードを下げました。"),
    ("Switched to saving for this part of the race.", "レースのこの場面で、セーブに切り替えました。"),
]

# Stage 3 K (cues 180-183): the battle on screen (the presenter, after the chaser's name) and the pressure on the leader
# (the analyst). Calm: the gap has opened or the pair has been left alone. Hot: it has come down twice, is under 0.3 s,
# or the two have just swapped or run side by side, so these must be true from side by side up to about a second.
BATTLE_CALM = [
    ("Settled in behind the car in front.", "前の車の後ろに落ち着いています。"),
    ("Following the car ahead for now.", "今は前の車についていく展開です。"),
    ("Still in touch with the car in front.", "前の車が見える位置を保っています。"),
    ("Behind the car ahead, and no move just yet.", "前の車の後ろ、まだ仕掛ける動きはありません。"),
]
BATTLE_HOT = [
    ("This is really hotting up with the car in front!", "前の車との争いが、本当に熱くなってきました！"),
    ("Here comes the challenge on the car ahead!", "前の車に迫ってきました！"),
    ("The fight is on with the car in front!", "前の車との勝負です！"),
    ("It's getting tense behind the car ahead!", "前の車の後ろで、緊張が高まっています！"),
]
PRESSURE_CALM = [
    ("Second is close, but there's no move on just yet.", "2位は近くにいますが、まだ仕掛ける動きはありません。"),
    ("The leader has a little breathing space, but only a little.", "トップには少し余裕があります。ただし、ほんの少しです。"),
    ("Second is sitting there, a little way back for now.", "2位は少し後ろの位置で、今はついていくだけです。"),
]
PRESSURE_HOT = [
    ("This is for the lead, and there's nothing in it!", "トップ争いです、差はほとんどありません！"),
    ("Second is right there! The leader can't relax for a moment!", "2位がすぐそこです！ トップは一瞬も気が抜けません！"),
    ("Look how close this is at the front!", "先頭のこの近さを見てください！"),
]
# More wordings for the existing hot gap line (cue 159); a gap in tenths follows.
MORE_HOT = {
    "CastGapDownHot": [("Reeling them in! The gap is just", "引き寄せています！ 差はわずか"),
                       ("Another chunk out of it! Now it's", "また大きく縮めました！ 差は"),
                       ("The gap is tumbling! Down to", "差がみるみる縮まる！ 今は")],
}
# Stage 3 Q (cues 184-189): over the pictures of the standing grid, before the opening call. Only what the race setup and
# the grid order say. After GRID_PAIR two grid places follow ("P5." "P6."); GRID_BIO leads into the story of the driver
# on pole, who is in the picture.
GRID_DRY = [
    ("It's a dry track for this one.", "今日のコースは乾いています。"),
    ("Dry all the way round the circuit today.", "今日はコース全周がドライです。"),
    ("No rain to worry about. The track is dry.", "雨の心配はありません。路面はドライです。"),
]
GRID_WET = [
    ("It's a wet track for this one.", "今日のコースは濡れています。"),
    ("Wet all the way round the circuit today.", "今日はコース全周がウェットです。"),
    ("The track is wet, so expect plenty of spray.", "路面はウェット。水しぶきが多くなりそうです。"),
]
GRID_FORMAT5 = [
    ("No scheduled stops today, so places have to be won on the track.", "今日は予定されたピットストップがありません。順位はコース上で奪うしかありません。"),
    ("A short one today, with no stops planned.", "今日は短いレース、ピットストップの予定はありません。"),
]
GRID_FORMAT8 = [
    ("Everyone has a stop to make today, so watch the pit lane too.", "今日は全車に1回のピットストップがあります。ピットレーンにも注目です。"),
    ("One stop each in this race. The timing is up to the teams.", "このレースは1台につき1回のピットストップ。タイミングはチーム次第です。"),
]
GRID_PAIR = [
    ("A pair to watch, next to each other on the grid,", "グリッドで隣り合う、注目の2台は"),
    ("Keep an eye on these two from the start,", "スタートから目を離せない2台、"),
    ("Two to follow when they get going,", "走り出したら注目したい2台、"),
    ("Watch these two on the run to turn one,", "1コーナーまでの加速で注目の2台、"),
    ("Side by side in the order, and worth watching,", "順位が隣どうし、見ておきたい2台は"),
]
GRID_BIO = [
    ("First, the driver on pole.", "まずはポールポジションのドライバーから。"),
    ("This is the car on pole.", "こちらがポールポジションの車です。"),
    ("At the front of the grid.", "グリッドの先頭です。"),
    ("Starting from the front.", "先頭からのスタートです。"),
]

# Stage 4 S (cues 190-201): the series. Every line is true of the saved results of the earlier races, or of the order on
# screen counted onto them. SERIES_GRID ends on a grid place ("P4."), SERIES_CHAMPION on the driver's name.
SERIES_OPEN = [
    ("This is round one of a five-race series.", "全5戦のシリーズ、その第1戦です。"),
    ("A new series starts here, five races in all.", "ここから新しいシリーズが始まります。全部で5レースです。"),
    ("Everyone starts level on points today. It's round one of five.", "今日は全員がゼロ点からのスタート。5戦のうちの第1戦です。"),
]
SERIES_FINALE = [
    ("This is the last race of the series.", "これがシリーズの最終戦です。"),
    ("Round five of five. The title is settled today.", "5戦のうちの第5戦。今日、チャンピオンが決まります。"),
    ("The final round. After this one we have a champion.", "最終戦です。このレースが終われば、チャンピオンが決まります。"),
]
SERIES_POLE = [
    ("The championship leader starts from pole today.", "ランキング首位が、今日はポールポジションからスタートします。"),
    ("First in the standings, and first on the grid.", "ランキングも首位、グリッドも先頭です。"),
    ("Pole position today belongs to the points leader.", "今日のポールポジションは、ポイントリーダーのものです。"),
]
SERIES_GRID = [
    ("The championship leader starts today from", "ランキング首位の今日のスタートは"),
    ("The points leader lines up today in", "ポイントリーダーの今日のグリッドは"),
    ("First in the standings, but on the grid today it's", "ランキングは首位、しかし今日のグリッドは"),
]
SERIES_TIGHT = [
    ("First and second in the standings are less than a win apart.", "ランキングの1位と2位の差は、1勝分もありません。"),
    ("The top two in the points are close enough for one race to change it.", "ポイントの上位2人は、1レースで入れ替わる差です。"),
    ("There's less than a race win between the top two in the championship.", "ランキング上位2人の差は、優勝1回分より小さくなっています。"),
]
SERIES_RIVALS = [
    ("These two have touched before in this series.", "この2台は、このシリーズで前にも接触しています。"),
    ("There's history here. They touched earlier in the series.", "この2台には因縁があります。シリーズの前のレースで接触しています。"),
    ("They've met before in this series, and there was a touch.", "このシリーズで前にも競り合い、接触がありました。"),
]
SERIES_TRADED = [
    ("These two have passed each other before in this series.", "この2台は、このシリーズで前にも抜き合っています。"),
    ("They've swapped places before, earlier in the series.", "シリーズの前のレースでも、順位を入れ替えた2台です。"),
    ("This pair has form. They've each passed the other already in this series.", "おなじみの組み合わせです。このシリーズで、もう互いに抜き合っています。"),
]
SERIES_PROVISIONAL = [
    ("As they run now, that's the lead of the championship.", "このままの順位なら、ランキング首位です。"),
    ("If it stays like this, that's top of the standings.", "このまま終われば、ランキングのトップに立ちます。"),
    ("On points as they run, this would be the championship lead.", "今の順位で計算すると、ランキング首位になります。"),
]
SERIES_WIN_LEAD = [
    ("And the race winner is first in the standings too.", "レースの勝者が、ランキングでも首位です。"),
    ("Race winner today, and first in the championship.", "今日のレースの勝者で、ランキングも首位です。"),
    ("That win means first place in the points as well.", "この優勝で、ポイントでも首位です。"),
]
SERIES_SAME_LEAD = [
    ("The championship lead hasn't changed hands today.", "今日、ランキング首位は入れ替わりませんでした。"),
    ("No change at the top of the standings.", "ランキングのトップは変わりません。"),
    ("The points leader before the race is still the points leader now.", "レース前のポイントリーダーが、今も首位です。"),
]
SERIES_NEW_LEAD = [
    ("There's a new leader in the championship.", "ランキングの首位が交代しました。"),
    ("The top of the standings has changed today.", "今日、ランキングのトップが入れ替わりました。"),
    ("The championship lead has changed hands.", "ランキング首位が別のドライバーに移りました。"),
]
SERIES_CHAMPION = [
    ("The series is decided. The champion is", "シリーズが決着しました。チャンピオンは"),
    ("Five races done, and the title goes to", "5レースを終えて、タイトルを獲得したのは"),
    ("That settles it. The series champion is", "これで決まりです。シリーズチャンピオンは"),
]
