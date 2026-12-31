"""Bake Race Spectator's original English dialogue. The game does not load the model.
Build tools: Python 3.10+, kokoro-onnx==0.5.0, FFmpeg.
Use the public Kokoro v1.0 FP32 model and voices-v1.0.bin (see README-speech.md).
Run with --count to print how many clips the bank holds; that needs only NumPy.
"""
from __future__ import annotations
import argparse
import shutil
import json
import os
from pathlib import Path
import subprocess
import wave

import numpy as np

import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
import driver_bios  # noqa: E402
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "worktree"))
import content_lock  # noqa: E402
import phase456_texts as p456  # noqa: E402
import commentary_variety_texts as cv  # noqa: E402
import commentary_variety2_texts as cv2  # noqa: E402
import steward_texts  # noqa: E402

RATE = 48000
CAST, ANALYST, ENG, DRIVER, PIT = "cast", "analyst", "engineer", "driver", "pit_analyst"
VOICE = {
    CAST: ("bm_fable", "en-gb", 1.02),
    ANALYST: ("am_fenrir", "en-us", .97),
    ENG: ("bm_george", "en-gb", 1.02),
    DRIVER: ("am_michael", "en-us", 1.04),
    PIT: ("am_eric", "en-us", .99),
}
FEMALE_VOICE = {
    CAST: ("bf_emma", "en-gb"),
    ANALYST: ("af_heart", "en-us"),
    ENG: ("bf_alice", "en-gb"),
    DRIVER: ("af_sarah", "en-us"),
    PIT: ("bf_lily", "en-gb"),
}
ROLE_BIT={CAST:1, ENG:1, ANALYST:2, DRIVER:2, PIT:2}
# Common gaps item 10 (docs/commentary-common-gaps.md): the pit reporter has a voice of its own. It used to
# borrow the analyst's, so the pit lane sounded like the booth. PIT shares the analyst's mask bit (no cue has both).
assert VOICE[PIT][0] != VOICE[ANALYST][0] and FEMALE_VOICE[PIT] != FEMALE_VOICE[ANALYST]
# Index mirrors FRaceAudio::ECall. Playback and event qualification are untouched.
CUES = [  # role, spoken English, Japanese subtitle
    [(ENG, "Box this lap. Box.", "この周でピットイン。ピットへ。"), (DRIVER, "Yeah, copy. Coming in.", "了解、入るよ。")],
    [(ENG, "That's done. Just watch the exit.", "作業完了。出口に注意して。")],
    [(ENG, "Careful. Stopped car ahead.", "注意。前に止まっている車がいる。")],
    [(DRIVER, "Yeah... I can't keep going.", "ごめん、もう走れない。"), (ENG, "All right. Understood.", "了解した。")],
    [(CAST, "Green flag, and away they go!", "グリーンフラッグ、レーススタート！")],
    [(CAST, "Oh, and we've got a change at the front!", "おっと、トップが入れ替わりました！")],
    [(CAST, "There it is, the checkered flag. That's the win!", "チェッカーフラッグ！ 勝負が決まりました。")],
    [(ENG, "Green, green. Go.", "グリーン、グリーン。行け。")],
    [(ENG, "Car alongside. Just hold your line.", "横に車がいる。そのラインをキープ。")],
    [(ENG, "Clear now.", "もう横にいない。クリア。")],
    [(ENG, "You're in the lane. Mind the limit.", "ピットレーンに入った。速度制限に注意。")],
    [(ENG, "Okay, you're back on track.", "コースに復帰したよ。")],
    [(ENG, "Nice move. Now try and break away.", "いい追い抜きだ。ここから引き離そう。")],
    [(ENG, "They're through. See if you can stay with them.", "抜かれた。離されないようについていこう。")],
    [(ENG, "That's the flag. Bring it back.", "チェッカーだ。そのまま戻ってきて。")],
    [(CAST, "Just five laps. No pit stops today.", "今日は5周、ピットストップはありません。"), (ANALYST, "If you want a place, you've got to make the move out here.", "順位を上げるには、コース上で仕掛けないといけません。")],
    [(CAST, "Eight laps, and one stop between laps three and five.", "8周のレース、3周目から5周目の間に1回ピットインが必要です。"), (ANALYST, "The question is who comes out in clear air.", "復帰した先に交通があるかどうかが鍵ですね。")],
    [(PIT, "The pit window's open for the lead group. The early stops could get them out of traffic.", "先頭集団はピットに入れる周回に入りました。早めに入れば、混戦を抜け出せるかもしれません。")],
    [(CAST, "One of the front runners comes in.", "上位勢の1台がピットに入ります。"), (PIT, "Watch the gap at the exit. That's what tells us if it worked.", "見るべきは出口での差です。そこで作戦の成否が分かります。")],
    [(CAST, "And the move sticks.", "抜き切りました。"), (ANALYST, "The car behind's still there. There might be a move back.", "ただ、後ろはまだ離れていません。抜き返しもありそうです。")],
    [(ANALYST, "Second's right on them now. Look at the exit. That's where the next run starts.", "2位がぴったりついています。立ち上がりに注目です。次の仕掛けはここからです。")],
    [(CAST, "Still side by side in the pack.", "中団はまだ並走しています。"), (ANALYST, "Neither can use the whole track like that. The exit matters here.", "お互いにコース幅を全部は使えません。立ち上がりが勝負です。")],
    [(ANALYST, "The leader's got room now. The closer racing is further back.", "トップは少し余裕ができました。接戦はもう少し後ろです。")],
    [(CAST, "One more lap for the leader.", "トップは残り1周です。"), (ANALYST, "No point taking an extra risk if you don't need the position.", "順位を守れるなら、余計なリスクを取る必要はありません。")],
    [(CAST, "Lead change as the other car stops.", "相手のピットインでトップが入れ替わります。"), (PIT, "On the road, yes. We need the rest of the stops before we know the net order.", "コース上ではそうですね。実質順位は全員が止まってからです。")],
    [(ANALYST, "Look at second. That gap's coming down now. One good exit could bring them right onto the rear wing.", "2位が差を詰めています。立ち上がりが決まれば、すぐ真後ろまで届きそうです。")],
    [(ENG, "You're taking time out of the car ahead. Keep it there.", "前の車との差が縮まっている。その調子。")],
    [(ANALYST, "Back on the road now. Don't read too much into that gap yet. We've still got to compare both stops.", "コースに戻りました。この時点の差は参考です。まだ両方のストップを比べる必要があります。")],
    [(ANALYST, "Now they've both been in. Look at the gap before and after. That's the net result between these two.", "これで両方がピットに入りました。前後の差を見ると、どちらが得をしたか分かります。")],
    [(CAST, "The front row is set at Aoyama. Watch the car starting fifth.", "青山リング、最前列がそろいました。5番グリッドの1台にも注目です。")],
    # 30 CastQuiet (immersion idea 7): analysis for a quiet stretch with nothing else to call.
    [(ANALYST, "Quiet spell at the front. This is where looking after the tyres pays off later.", "先頭はしばらく落ち着いています。ここでタイヤをいたわると、後半に効いてきます。")],
    # ---- December 2026 variation work (ten ideas). Every cue from 30 on is optional: a bank without its
    # file simply never plays it, and a situational cue falls back to its plain cue (see FALLBACK).
    # 31-34 RadioFlagWin/Podium/Gained/Lost (idea 3): the flag call depends on the result.
    [(ENG, "That's the win! Brilliant drive, well done.", "優勝だ！ 見事な走りだった、よくやった。"), (DRIVER, "Yes! Thank you, everyone!", "やった！ みんなありがとう！")],
    [(ENG, "That's the flag, and that's a podium. Great job.", "チェッカー、表彰台だ。よくやった。")],
    [(ENG, "That's the flag. You made up places today, good work.", "チェッカーだ。今日は順位を上げた、いい仕事だ。")],
    [(ENG, "That's the flag. Tough one today. We'll go through it together.", "チェッカーだ。今日は厳しかった。一緒に振り返ろう。")],
    # 35 CastPassFront (idea 3): a pass for a top-three place.
    [(CAST, "And that's a change in the top three!", "トップ3で順位が入れ替わりました！"), (ANALYST, "That matters. Every place up here is worth a lot.", "これは大きいですね。この位置の1つは重みが違います。")],
    # 36 CastFinalLapClose (idea 3): final lap with second place within about a second.
    [(CAST, "Final lap, and it's close at the front!", "ファイナルラップ、先頭は接戦です！"), (ANALYST, "Second's right there. One mistake is all it takes.", "2位がすぐ後ろです。ミスひとつで決まります。")],
    # 37 RaceFinishClose (idea 3): the winner crosses the line less than a second ahead.
    [(CAST, "Checkered flag, and that was close! What a finish!", "チェッカーフラッグ！ 僅差でした、すごいフィニッシュです！")],
    # 38 RetiredGravel (idea 3): retirement recorded as beached.
    [(DRIVER, "I'm in the gravel. I'm stuck.", "グラベルにはまった。動けない。"), (ENG, "Understood. Stay safe, we'll recover it.", "了解。安全第一で、回収するから。")],
    # 39-42 wet versions of the radio start, the broadcast start, the grid preview and the quiet spell (ideas 3, 4, 8).
    [(ENG, "Green, green. It's slippery out there, careful into turn one.", "グリーン、グリーン。路面は滑りやすい、1コーナーは慎重に。")],
    [(CAST, "Green flag, and they're away in the wet!", "グリーンフラッグ、ウェットの中でスタートです！")],
    [(CAST, "A wet grid at Aoyama today. Grip will be hard to find early on.", "今日の青山リングはウェットのグリッドです。序盤はグリップを探るのが難しそうです。")],
    [(ANALYST, "Spray's hanging in the air. Following closely is hard in these conditions.", "水しぶきが舞っています。この路面で近づいて走るのは難しいですね。")],
    # 43 CastFastestLap (idea 4): a new best lap of the race.
    [(CAST, "Fastest lap of the race so far.", "ここまでのファステストラップです。"), (ANALYST, "That's real pace. Worth watching what they do with it.", "本物のペースですね。ここからどう生かすか注目です。")],
    # 44-54 new radio moments (idea 4). They pass on what the recording shows; none tells a driver to give up or take a place.
    [(ENG, "That's the fastest lap of the race. Great lap.", "レースのファステストラップだ。いい周回だった。")],
    [(ENG, "Personal best. Good lap.", "自己ベストだ。いい周回だった。")],
    [(ENG, "Tyres should be up to temperature now.", "タイヤの温度が上がってきたはずだ。")],
    [(ENG, "Tyres are cold. Take it easy for the first few corners.", "タイヤが冷えている。最初の数コーナーは慎重に。")],
    [(ENG, "Okay, we're in push mode now.", "よし、ここからプッシュモードだ。")],
    [(ENG, "Okay, save mode now. Look after the car.", "よし、ここからセーブモードだ。車をいたわって。")],
    [(ENG, "Two laps to go.", "残り2周。")],
    [(ENG, "Last lap. Bring it home.", "ファイナルラップ。持ち帰ろう。")],
    [(ENG, "Good start. You've made up places.", "いいスタートだ。順位を上げた。")],
    [(ENG, "Lost a couple at the start. Long way to go.", "スタートで少し落とした。まだ先は長い。")],
    [(ENG, "Car behind is close now. They're looking at it.", "後ろの車が近い。狙ってきている。")],
    # 55-57 number read-outs (idea 6): an opening phrase with no closing squelch; the game appends a number piece.
    [(ENG, "Position check.", "順位を確認。")],
    [(ENG, "Gap to the car ahead.", "前の車との差。")],
    [(ENG, "Car behind.", "後ろの車との差。")],
    # 58 CastQuietLate (ideas 3 and 8): the quiet-spell line for the second half of the race.
    [(ANALYST, "Into the closing stages now. This is where tyre life starts to show.", "終盤に入りました。タイヤの持ちが差になって表れるところです。")],
]
BASE_CLIPS = 80  # crew 0, plain wording, cues 0-30: 78 clips for cues 0-29 plus the two takes of cue 30
CALL_COUNT = len(CUES)  # must equal FRaceAudio::CallCount
assert CALL_COUNT == 59, CALL_COUNT

# Versioned extension. Old cue numbers and files remain byte-compatible.
OPENING_DECK = [
    # Each take: live presenter pickup, then a separate, more measured analyst turn.
    [[(CAST, "Green flag! The GT3s launch.", "グリーンフラッグ！ GT3がスタート。"),
      (ANALYST, "Five laps. No scheduled stops, so any change in order has to happen on the track.",
       "5周です。予定されたピットストップはなく、順位の変動はコース上で起きます。")],
     [(CAST, "The GT3 field is racing!", "GT3のレースが始まりました！"),
      (ANALYST, "Only five laps, with a full grid heading for turn one. Not much time to settle in.",
       "わずか5周。全車が1コーナーへ向かいます。落ち着く間もなさそうですね。")]],
    [[(CAST, "Green flag for the GT3s!", "GT3にグリーンフラッグ！"),
      (ANALYST, "Eight laps. A stop for every car, so the lead on track won't always tell the full story.",
       "8周で全車にピットストップが必要です。コース上の順位だけでは勝負はわかりません。")],
     [(CAST, "Here comes the GT3 field!", "GT3が一斉に動き出しました！"),
      (ANALYST, "The first decision is when to stop. It's open from lap three through lap five.",
       "最初の判断はいつピットに入るか。ウィンドウは3周目から5周目までです。")]],
    [[(CAST, "Green flag in the rain!", "雨の中でグリーンフラッグ！"),
      (ANALYST, "Five laps for these GT3s. They're on wet tyres, but there'll still be plenty of spray.",
       "GT3は5周。ウェットタイヤでも、水しぶきはかなり出るでしょう。")],
     [(CAST, "The GT3s are racing in the wet!", "GT3、ウェットでレース開始！"),
      (ANALYST, "No stop on the schedule. The drivers have five laps to find where the grip is.",
       "予定されたピットストップはありません。この5周でグリップのあるラインを探すことになります。")]],
    [[(CAST, "It's green. The GT3s are away in the rain!", "グリーン！ GT3が雨の中スタート！"),
      (ANALYST, "Everyone's on wets. It's an eight-lap race and they'll still have to make their stop.",
       "全車ウェットタイヤです。8周で、ピットストップの義務もあります。")],
     [(CAST, "Off they go, on a wet track!", "濡れたコースでスタート！"),
      (ANALYST, "For the GT3 teams, laps three to five are the window. But first, they've got to get through the start cleanly.",
       "GT3のピットウィンドウは3周目から5周目。まずはスタートを無事に切り抜けたいですね。")]],
    [[(CAST, "Green flag for the Formula field!", "フォーミュラにグリーンフラッグ！"),
      (ANALYST, "Five laps, no scheduled stops. What happens on the road is what counts here.",
       "5周で、予定されたピットストップはありません。コース上での勝負です。")],
     [(CAST, "The single-seaters are racing!", "シングルシーターのレースが始まりました！"),
      (ANALYST, "A full grid sprinting into turn one. The whole race is just five laps.",
       "全車が一斉に1コーナーへ向かいます。レースはわずか5周です。")]],
    [[(CAST, "The Formula race goes green!", "フォーミュラのレースにグリーンフラッグ！"),
      (ANALYST, "Eight laps, with one tyre stop each. Watch what the teams do with their timing.",
       "8周で、全車にタイヤ交換の義務があります。チームがいつ動くか注目です。")],
     [(CAST, "They're off. Clear track ahead of the leaders!", "スタート！ 先頭集団の前にコースが開けています！"),
      (ANALYST, "The Formula pit window opens on lap three. After lap five it's too late.",
       "フォーミュラのピットウィンドウは3周目から。5周目を過ぎると間に合いません。")]],
    [[(CAST, "Road Sport goes green!", "ロードスポーツにグリーンフラッグ！"),
      (ANALYST, "Five laps on road tyres. No scheduled stop to change the order.",
       "市販車用タイヤで5周です。予定されたピットストップで順位が変わることはありません。")],
     [(CAST, "The road cars get away!", "市販車がスタート！"),
      (ANALYST, "From the M2 to the 718, they're all running this sprint on road tyres.",
       "M2から718まで、全車が市販車用タイヤでスプリントに挑みます。")]],
    [[(CAST, "That's a strong opening.", "好スタートです。"),
      (ANALYST, "At least two positions gained since the grid. Now it's about keeping them.",
       "グリッドから少なくとも2つ順位を上げました。次はそのポジションを守りたいですね。")],
     [(CAST, "Already making progress!", "序盤から前進！"),
      (ANALYST, "Two places or more since the start. A good return for that first run through traffic.",
       "スタートから2つ以上順位を上げました。混戦の序盤で成果を上げています。")]],
]
OPENING_FIRST = len(CUES)
CUES += [lines[0] for lines in OPENING_DECK]
OPENING_NAMES = (
    "CastOpenGT3Dry5", "CastOpenGT3Dry8", "CastOpenGT3Wet5", "CastOpenGT3Wet8",
    "CastOpenFormula5", "CastOpenFormula8", "CastOpenRoad5", "CastLaunchGain",
)

CUE_NAMES = [
    "Box", "ServiceDone", "StoppedAhead", "Retired", "RaceGreen", "LeadChange", "RaceFinish",
    "RadioGreen", "RadioAlongside", "RadioClear", "RadioLane", "RadioRejoin", "RadioPassed", "RadioLost", "RadioFlag",
    "CastFormat5", "CastFormat8", "CastPitWindow", "CastPitEntry", "CastPass", "CastLeadPressure", "CastPackBattle",
    "CastLeadClear", "CastFinalLap", "CastLeadPit", "CastClosing", "RadioClosing", "CastPitCompareRejoin",
    "CastPitCompareResult", "CastGridPreview", "CastQuiet",
    "RadioFlagWin", "RadioFlagPodium", "RadioFlagGained", "RadioFlagLost", "CastPassFront", "CastFinalLapClose",
    "RaceFinishClose", "RetiredGravel", "RadioGreenWet", "RaceGreenWet", "CastGridPreviewWet", "CastQuietWet",
    "CastFastestLap", "RadioFastestLap", "RadioPersonalBest", "RadioTyresIn", "RadioTyresCold", "RadioPush",
    "RadioSave", "RadioTwoToGo", "RadioLastLap", "RadioGoodStart", "RadioBadStart", "RadioDefend",
    "RadioNumPosition", "RadioNumGapAhead", "RadioNumGapBehind", "CastQuietLate",
]
CUE_NAMES += OPENING_NAMES
# Radio variety (December 2026). 67-70 say which way the gap moved since the driver last heard it, then a
# number piece follows. 71-72 are lap milestones; 73-81 fill quiet time with facts from the recording.
VARIETY_FIRST = len(CUES)
assert VARIETY_FIRST == 67
CUES += [
    [(ENG, "Gap ahead is coming down,", "前との差が縮まっている、")],
    [(ENG, "Gap ahead has gone up,", "前との差が広がった、")],
    [(ENG, "Car behind is closing,", "後ろが詰めてきている、")],
    [(ENG, "Pulling away from the car behind,", "後ろを引き離している、")],
    [(ENG, "Three laps to go.", "残り3周。")],
    [(ENG, "Halfway. Keep it tidy.", "レース半分。きれいにいこう。")],
    [(ENG, "Tyre temps look good.", "タイヤ温度はいい感じだ。")],
    [(ENG, "Tyres are running hot. Look after them.", "タイヤが熱くなっている。いたわって。")],
    [(ENG, "Quicker than last lap. Good.", "前の周より速い。いいぞ。")],
    [(ENG, "Nice and consistent. Similar lap again.", "安定している。ほぼ同じタイムだ。")],
    [(ENG, "You were quicker than the car ahead that lap.", "今の周は前の車より速かった。")],
    [(ENG, "Car ahead was a bit quicker that lap.", "今の周は前の車の方が少し速かった。")],
    [(ENG, "Car behind was quicker that lap.", "今の周は後ろの車の方が速かった。")],
    [(ENG, "Car behind lost time that lap.", "今の周、後ろの車はタイムを落とした。")],
    [(ENG, "Looking good out there.", "いい走りだ。")],
]
CUE_NAMES += [
    "RadioNumGapAheadDown", "RadioNumGapAheadUp", "RadioNumGapBehindDown", "RadioNumGapBehindUp",
    "RadioThreeToGo", "RadioHalfway", "RadioTyresGood", "RadioTyresHot", "RadioLapImproved",
    "RadioLapConsistent", "RadioQuickerThanAhead", "RadioAheadQuicker", "RadioBehindQuicker",
    "RadioBehindLostTime", "RadioEncourage",
]
assert len(CUES) == len(CUE_NAMES) == 82

# Broadcast liveliness (docs/broadcast-liveliness.md): incidents, composed calls, wrap-up and hot delivery.
# A line that ends without a full stop leads into a cast slot or a name that the game appends.
LIVELY_FIRST = len(CUES)
def _cast(english, japanese):
    return [(CAST, english, japanese)]
def _calm(english, japanese):
    return [(ANALYST, english, japanese)]
def _pair(presenter, presenter_ja, analyst, analyst_ja):
    return [(CAST, presenter, presenter_ja), (ANALYST, analyst, analyst_ja)]
LIVELY = [  # name, wordings
    ("CastSpin", [_pair("And that's a spin!", "スピンです！", "Round they go. Let's see if they can get going again.", "回ってしまいました。再スタートできるでしょうか。"),
                  _pair("And it's around!", "回った！", "That's turned right round. They'll need to get going again.", "完全に向きが変わりました。立て直せるでしょうか。")]),
    ("CastMoment", [_pair("Big moment there!", "ヒヤリとする場面！", "Sideways for a second there. They've held on to it.", "一瞬横を向きました。なんとか立て直しています。")]),
    ("CastOffTrack", [_pair("Off the track there!", "コースオフ！", "That's scrubbed off a lot of speed.", "かなり速度を落としました。"),
                      _pair("And they're off!", "コースを外れた！", "Well off the circuit. Getting back on cleanly is the job now.", "大きくはみ出しました。まずは安全にコースへ戻ることです。")]),
    ("CastOffTrackMinor", [_cast("Just a little wide there.", "少しはらみました。"),
                           _cast("Runs wide, but keeps it going.", "ワイドに膨らみましたが、そのまま走っています。"),
                           _cast("Over the line for a moment there.", "一瞬コースをはみ出しました。")]),
    ("CastSlowCar", [_pair("Going very slowly here.", "かなりゆっくり走っています。", "Well below the usual speed through this part of the track.", "この区間の通常の速度を大きく下回っています。"),
                     _pair("Very slow now.", "今はかなり遅いです。", "That's a big loss of time.", "大きなタイムロスです。")]),
    ("CastRetiredGravel", [_cast("Stuck in the gravel. That's the end of their race.", "グラベルで止まってしまいました。レースはここまでです。"),
                           _cast("Beached in the gravel, and out of the race.", "グラベルにはまり、リタイアです。")]),
    ("CastRetired", [_cast("And that's the end of their race.", "ここでレースを終えます。"), _cast("Out of the race.", "リタイアです。")]),
    ("CastBackUnderway", [_cast("And they're going again.", "再び走り出しました。"), _cast("Back on the road and going again.", "コースに戻って走り出しました。")]),
    ("CastDownTo", [_cast("Going again, but down to", "再び走り出しましたが、順位は")]),
    ("CastUpInto", [_cast("Up into", "浮上して"), _cast("That's up to", "これで")]),
    ("CastLeadingBy", [_cast("Leading by", "リードは"), _cast("The lead is", "トップの差は")]),
    ("CastGapChasing", [_cast("Chasing, and the gap is", "追う展開、前との差は"), _cast("Gap to the car ahead,", "前との差、")]),
    ("CastBigMover", [_cast("The big mover so far. Now running", "ここまで最も順位を上げています。現在"),
                      _cast("Nobody's gained more since the start. Now running", "スタートから最も順位を上げたのはこの車。現在")]),
    ("CastFastestRecap", [_cast("Still holds the fastest lap of the race.", "依然としてレースのファステストラップを保持しています。"),
                          _cast("Their lap is still the quickest of the race.", "ここまでの最速ラップは今もこの車です。")]),
    ("CastWinner", [_cast("Takes the win!", "優勝です！"), _cast("Wins the race!", "レースを制しました！")]),
    ("CastMargin", [_cast("The winning margin,", "勝負の差は"), _cast("At the line, the gap was", "フィニッシュでの差は")]),
    ("CastSecond", [_cast("Second place goes to", "2位は"), _cast("In second,", "2位に入ったのは")]),
    ("CastThird", [_cast("And third,", "そして3位は"), _cast("Completing the podium,", "表彰台の最後の1台は")]),
    ("CastWrapLedAll", [_calm("Never lost the lead after the start. A controlled run.", "スタート後は一度もトップを譲りませんでした。落ち着いた走りです。")]),
    ("CastWrapStarted", [_cast("The winner started", "優勝者のスタート位置は")]),
    ("CastWrapClose", [_calm("Close all the way to the line. Very little in it at the end.", "ゴールラインまで接戦でした。最後はほとんど差がありません。")]),
    ("CastWrapClean", [_calm("A clean race for the top three. No trouble for any of them.", "上位3台はトラブルなくレースを終えました。")]),
    ("LeadChangeHot", [_cast("New leader! What a moment!", "トップ交代！ すごい場面です！"), _cast("And they've taken the lead!", "トップを奪いました！")]),
    ("CastPassFrontHot", [_pair("Through, and up the order at the front!", "抜きました！ 上位で順位が動きます！", "Still almost nothing between them. This isn't over.", "まだ差はほとんどありません。勝負は続きます。"),
                          _pair("Through they go at the front!", "上位で抜きました！", "And the car behind is right there to answer.", "抜かれた側もすぐ後ろにいます。")]),
    ("RaceFinishHot", [_cast("Checkered flag! By the smallest of margins!", "チェッカー！ ほんのわずかな差です！"),
                       _cast("And they've held on at the line! Unbelievable!", "ラインまで守り切りました！ 信じられません！")]),
    ("CastFinalLapHot", [_pair("Final lap, and they're nose to tail!", "ファイナルラップ、テール・トゥ・ノーズです！", "Half a second or less. Anything can happen.", "0.5秒もありません。何が起きてもおかしくない。")]),
    # Screen match revision 2: the battle that is on screen (the chaser is named first).
    ("CastOnAirBattle", [_cast("Still hunting the car ahead.", "前の車を追っています。"),
                         _cast("Keeping the pressure on the car in front.", "前の車にプレッシャーをかけ続けています。"),
                         _cast("In a fight with the car ahead.", "前の車と争っています。"),
                         _cast("Working on the car in front.", "前の車に仕掛ける機会をうかがっています。")]),
    # ---- Common gaps with real F1 and GT3 broadcasts (docs/commentary-common-gaps.md), cues 109-122.
    # 109-110 item 3: a touch between two cars, and the local yellow for a stopped car. Nothing about blame,
    # penalties or a safety car: the sim models none of them.
    ("CastContact", [_pair("And they've touched!", "接触がありました！", "A bit of a touch there. That's close racing.", "少し当たりましたね。それだけ接近戦ということです。"),
                     _pair("Those two have touched!", "2台が当たりました！", "That was very tight indeed.", "かなり際どかったですね。")]),
    ("CastYellow", [_cast("Yellow flags are out for the stopped car.", "停止車両に対してイエローフラッグが出ています。"),
                    _cast("A yellow flag at that post for the car that's stopped.", "止まった車のために、ポストでイエローフラッグが振られています。")]),
    # 111-114 item 4: the analyst's word after a team radio message heard in the broadcast.
    ("CastRadioPush", [_calm("So they've been told to push. Let's see what that's worth.", "プッシュの指示が出ました。どれだけ速くなるか見てみましょう。"),
                       _calm("The team want more pace now.", "チームはもっとペースを求めています。")]),
    ("CastRadioSave", [_calm("And they're being asked to look after the car.", "車をいたわるように指示が出ています。"),
                       _calm("Saving mode. They're thinking about the finish.", "セーブモードです。ゴールまでを考えていますね。")]),
    ("CastRadioLaps", [_calm("The team keeping them calm for the last laps.", "チームが最後の数周に向けて落ち着かせています。"),
                       _calm("Clear and calm from the pit wall. That helps at this stage.", "ピットからの落ち着いた声。この段階では心強いですね。")]),
    ("CastRadioBest", [_calm("A personal best, and the team want more of the same.", "自己ベスト。チームはこの調子を続けてほしいところです。"),
                       _calm("Getting quicker. That's what the team wanted to hear.", "速くなっています。チームが聞きたかった知らせです。")]),
    # 115-117 item 5: the presenter asks, the analyst answers (and the tyre one comes back to the presenter).
    ("CastAskBattle", [_pair("Can they find a way past?", "前に出られるでしょうか？", "It could all come down to the exit of a corner.", "勝負はコーナーの立ち上がりになるかもしれません。"),
                       _pair("Is there a way past here?", "ここで抜けるでしょうか？", "Only with a better exit. The car in front is placing it well.", "立ち上がりで上回るしかありません。前の車はうまく抑えています。")]),
    ("CastAskLate", [_pair("Is this one decided now?", "もう勝負は決まったでしょうか？", "Not yet. A couple of laps is enough to lose a lead like this.", "まだです。2周あれば、このくらいのリードは失うこともあります。"),
                     _pair("Can anyone catch the leader now?", "トップに追いつける車はいるでしょうか？", "Only if something happens up front. On pace alone, it looks done.", "前で何か起きればですね。ペースだけなら決まりそうです。")]),
    ("CastAskTyres", [[(CAST, "What are the tyres doing by now?", "タイヤは今どんな状態でしょう？"),
                       (ANALYST, "They're past their best, so the drivers are smoother on the exits.", "ピークは過ぎています。だから各ドライバーは立ち上がりを丁寧にしています。"),
                       (CAST, "So patience is worth time out there.", "我慢がタイムにつながるわけですね。")]]),
    # 118-119 item 7: real numbers. A lap time is three pieces (minute, seconds, tenth); a stop is whole seconds.
    ("CastRecapTime", [_cast("The fastest lap of the race so far is theirs.", "ここまでのファステストラップはこの車です。"),
                       _cast("Still the quickest lap of the race.", "今もレース最速のラップです。")]),
    ("CastStopTime", [_cast("Stationary for", "停止時間は"), _cast("The stop took", "作業時間は")]),
    # 120-122 item 9: background, said once a car is on screen and the race is quiet.
    ("CastFromNation", [_cast("Representing", "国籍は"), _cast("The driver comes from", "このドライバーの出身は")]),
    ("CastTeam", [_cast("Driving for", "所属チームは"), _cast("At the wheel for", "所属は")]),
    ("CastStartedFrom", [_cast("Started this race from", "このレースのスタート位置は"), _cast("Lined up on the grid in", "グリッドの位置は")]),
    # 123 (docs/driver-backstories.md): the presenter's lead-in to a driver's fictional backstory. The story itself and
    # the analyst's word on it are separate parts (bio-*, bioa-*), chosen by the game.
    ("CastBio", [_cast(en, ja) for en, ja in driver_bios.LEADS]),
    # 124-145 (docs/commentary-phase456.md): where and why a pass happened, corner talk, the pass tally, gaps closing and
    # opening, general talk, and the analyst over a replay.
    ("CastPassWhere", [_cast(en, ja) for en, ja in p456.PASS_WHERE]),
    ("CastWhyBrake", [_calm(en, ja) for en, ja in p456.WHY_BRAKE]),
    ("CastWhyExit", [_calm(en, ja) for en, ja in p456.WHY_EXIT]),
    ("CastWhyTow", [_calm(en, ja) for en, ja in p456.WHY_TOW]),
    ("CastCornerHairpin", [_calm(en, ja) for en, ja in p456.CORNER_HAIRPIN]),
    ("CastCornerEsses", [_calm(en, ja) for en, ja in p456.CORNER_ESSES]),
    ("CastCornerFast", [_calm(en, ja) for en, ja in p456.CORNER_FAST]),
    ("CastCornerMedium", [_calm(en, ja) for en, ja in p456.CORNER_MEDIUM]),
    ("CastCornerStraight", [_calm(en, ja) for en, ja in p456.CORNER_STRAIGHT]),
    ("CastPassTally", [_cast(en, ja) for en, ja in p456.PASS_TALLY]),
    ("CastRecallPass", [_cast(en, ja) for en, ja in p456.RECALL_PASS]),
    ("CastGapDown", [_cast(en, ja) for en, ja in p456.GAP_DOWN]),
    ("CastGapUp", [_cast(en, ja) for en, ja in p456.GAP_UP]),
    ("CastTalkCraft", [_calm(en, ja) for en, ja in p456.TALK_CRAFT]),
    ("CastTalkTyres", [_calm(en, ja) for en, ja in p456.TALK_TYRES]),
    ("CastTalkTrack", [_calm(en, ja) for en, ja in p456.TALK_TRACK]),
    ("CastReplayBrake", [_calm(en, ja) for en, ja in p456.REPLAY_BRAKE]),
    ("CastReplayExit", [_calm(en, ja) for en, ja in p456.REPLAY_EXIT]),
    ("CastReplayTow", [_calm(en, ja) for en, ja in p456.REPLAY_TOW]),
    ("CastReplayInside", [_calm(en, ja) for en, ja in p456.REPLAY_INSIDE]),
    ("CastReplayOutside", [_calm(en, ja) for en, ja in p456.REPLAY_OUTSIDE]),
    ("CastReplayPlain", [_calm(en, ja) for en, ja in p456.REPLAY_PLAIN]),
]
CUE_NAMES += [name for name, _ in LIVELY]
CUES += [takes[0] for _, takes in LIVELY]
assert len(CUES) == len(CUE_NAMES) == 146
# Commentary variety (docs/commentary/design-contract.md), cues 146-160: the analyst's answer to a gap by its trend,
# storyline payoff, projection, predictions, asides, driver of the day, the pit reporter after a box call, strategy,
# a hot closing gap, and the driver asking for the gap ahead.
def _pit(english, japanese):
    return [(PIT, english, japanese)]
VARIETY_CAST_FIRST = len(CUES)
VARIETY_CAST = [
    ("CastGapTrendCloser", [_calm(en, ja) for en, ja in cv.GAP_TREND_CLOSER]),
    ("CastGapTrendSteady", [_calm(en, ja) for en, ja in cv.GAP_TREND_STEADY]),
    ("CastGapTrendWider", [_calm(en, ja) for en, ja in cv.GAP_TREND_WIDER]),
    ("CastStoryPayoff", [_cast(en, ja) for en, ja in cv.STORY_PAYOFF]),
    ("CastProjectCatch", [_cast(en, ja) for en, ja in cv.PROJECT_CATCH]),
    ("CastPredictMove", [_calm(en, ja) for en, ja in cv.PREDICT_MOVE]),
    ("CastPredictRight", [_calm(en, ja) for en, ja in cv.PREDICT_RIGHT]),
    ("CastPredictWrong", [_calm(en, ja) for en, ja in cv.PREDICT_WRONG]),
    ("CastAside", [_calm(en, ja) for en, ja in cv.ASIDE]),
    ("CastDriverOfDay", [_cast(en, ja) for en, ja in cv.DRIVER_OF_DAY]),
    ("CastDriverOfDayWhy", [_calm(en, ja) for en, ja in cv.DRIVER_OF_DAY_WHY]),
    ("CastRadioBox", [_pit(en, ja) for en, ja in cv.RADIO_BOX]),
    ("CastStillToStop", [_cast(en, ja) for en, ja in cv.STILL_TO_STOP]),
    ("CastGapDownHot", [_cast(en, ja) for en, ja in cv.GAP_DOWN_HOT]),
    ("RadioAskGapAhead", [[(DRIVER, d_en, d_ja), (ENG, e_en, e_ja)] for (d_en, d_ja), (e_en, e_ja) in cv.RADIO_ASK_GAP]),
]
LIVELY += VARIETY_CAST  # every wording after the first becomes a variant below, as for the liveliness cues
CUE_NAMES += [name for name, _ in VARIETY_CAST]
CUES += [takes[0] for _, takes in VARIETY_CAST]
# docs/commentary/design-contract-2.md, cues 161-168: the analyst over a replay of an incident, the word that opens a
# replay and the one that hands back to the live picture.
VARIETY2_CAST = [
    ("CastReplaySpin", [_calm(en, ja) for en, ja in cv2.REPLAY_SPIN]),
    ("CastReplaySpinOn", [_calm(en, ja) for en, ja in cv2.REPLAY_SPIN_ON]),
    ("CastReplayContact", [_calm(en, ja) for en, ja in cv2.REPLAY_CONTACT]),
    ("CastReplayContactOut", [_calm(en, ja) for en, ja in cv2.REPLAY_CONTACT_OUT]),
    ("CastReplayOff", [_calm(en, ja) for en, ja in cv2.REPLAY_OFF]),
    ("CastReplayOffOn", [_calm(en, ja) for en, ja in cv2.REPLAY_OFF_ON]),
    ("CastReplayIntro", [_calm(en, ja) for en, ja in cv2.REPLAY_INTRO]),
    ("CastReplayBack", [_calm(en, ja) for en, ja in cv2.REPLAY_BACK]),
]
# Cues 169-179: where one car gains on the next (the turn or nothing follows), and the strategy lines.
VARIETY2_CAST += [
    ("CastCornerGain", [_cast(en, ja) for en, ja in cv2.CORNER_GAIN]),
    ("CastCornerLose", [_cast(en, ja) for en, ja in cv2.CORNER_LOSE]),
    ("CastStraightBehind", [_cast(en, ja) for en, ja in cv2.STRAIGHT_BEHIND]),
    ("CastStraightAhead", [_cast(en, ja) for en, ja in cv2.STRAIGHT_AHEAD]),
    ("CastBrakeLater", [_cast(en, ja) for en, ja in cv2.BRAKE_LATER]),
    ("CastUndercut", [_calm(en, ja) for en, ja in cv2.UNDERCUT]),
    ("CastOvercut", [_calm(en, ja) for en, ja in cv2.OVERCUT]),
    ("CastPitSame", [_calm(en, ja) for en, ja in cv2.PIT_SAME]),
    ("CastFresherTyres", [_cast(en, ja) for en, ja in cv2.FRESHER_TYRES]),
    ("CastPacePush", [_cast(en, ja) for en, ja in cv2.PACE_PUSH]),
    ("CastPaceSave", [_cast(en, ja) for en, ja in cv2.PACE_SAVE]),
]
# Cues 180-189: calm and hot battle lines, then the time before the race.
VARIETY2_CAST += [
    ("CastBattleCalm", [_cast(en, ja) for en, ja in cv2.BATTLE_CALM]),
    ("CastBattleHot", [_cast(en, ja) for en, ja in cv2.BATTLE_HOT]),
    ("CastPressureCalm", [_calm(en, ja) for en, ja in cv2.PRESSURE_CALM]),
    ("CastPressureHot", [_calm(en, ja) for en, ja in cv2.PRESSURE_HOT]),
    ("CastGridDry", [_cast(en, ja) for en, ja in cv2.GRID_DRY]),
    ("CastGridWet", [_cast(en, ja) for en, ja in cv2.GRID_WET]),
    ("CastGridFormat5", [_calm(en, ja) for en, ja in cv2.GRID_FORMAT5]),
    ("CastGridFormat8", [_calm(en, ja) for en, ja in cv2.GRID_FORMAT8]),
    ("CastGridPair", [_cast(en, ja) for en, ja in cv2.GRID_PAIR]),
    ("CastGridBio", [_cast(en, ja) for en, ja in cv2.GRID_BIO]),
]
# Cues 190-201: the series (docs/commentary/design-contract-2.md 8).
VARIETY2_CAST += [
    ("CastSeriesOpen", [_cast(en, ja) for en, ja in cv2.SERIES_OPEN]),
    ("CastSeriesFinale", [_cast(en, ja) for en, ja in cv2.SERIES_FINALE]),
    ("CastSeriesPole", [_cast(en, ja) for en, ja in cv2.SERIES_POLE]),
    ("CastSeriesGrid", [_cast(en, ja) for en, ja in cv2.SERIES_GRID]),
    ("CastSeriesTight", [_calm(en, ja) for en, ja in cv2.SERIES_TIGHT]),
    ("CastSeriesRivals", [_calm(en, ja) for en, ja in cv2.SERIES_RIVALS]),
    ("CastSeriesTraded", [_calm(en, ja) for en, ja in cv2.SERIES_TRADED]),
    ("CastSeriesProvisional", [_cast(en, ja) for en, ja in cv2.SERIES_PROVISIONAL]),
    ("CastSeriesWinLead", [_cast(en, ja) for en, ja in cv2.SERIES_WIN_LEAD]),
    ("CastSeriesSameLead", [_cast(en, ja) for en, ja in cv2.SERIES_SAME_LEAD]),
    ("CastSeriesNewLead", [_cast(en, ja) for en, ja in cv2.SERIES_NEW_LEAD]),
    ("CastSeriesChampion", [_cast(en, ja) for en, ja in cv2.SERIES_CHAMPION]),
]
LIVELY += VARIETY2_CAST
CUE_NAMES += [name for name, _ in VARIETY2_CAST]
CUES += [takes[0] for _, takes in VARIETY2_CAST]
STEWARD_FIRST = 202
assert len(CUES) == len(CUE_NAMES) == STEWARD_FIRST
STEWARD_CUES = [(name, [_cast(en, ja) for en, ja in takes]) for name, takes in steward_texts.CUES]
LIVELY += STEWARD_CUES
CUE_NAMES += [name for name, _ in STEWARD_CUES]
CUES += [takes[0] for _, takes in STEWARD_CUES]
STRATEGY_FIRST = 207
assert len(CUES) == len(CUE_NAMES) == STRATEGY_FIRST
STRATEGY_CUES = [
    ("CastStrategyGridChoice", [_cast("There are different tyre compounds on the grid. The teams have made different choices.", "グリッドでは異なるタイヤが選ばれています。チームによって作戦が分かれました。")]),
    ("CastStrategySecondCompound", [_cast("A different compound fitted at that stop.", "今のピットストップで別のコンパウンドに交換しました。")]),
    ("CastStrategyOldTyres", [_cast("Still holding the place on the older tyres.", "古いタイヤで順位を守っています。")]),
    ("CastStrategyUndercutFailed", [_cast("The earlier stop hasn't put that car ahead.", "早めのピットストップでしたが、前には出られませんでした。")]),
]
LIVELY += STRATEGY_CUES
CUE_NAMES += [name for name, _ in STRATEGY_CUES]
CUES += [takes[0] for _, takes in STRATEGY_CUES]
# Driver abilities (docs/abilities): a fixed sentence after the usual name callout, only when the race record shows it
# (ue/Source/RaceSpectator/RaceAbilityTalk.h). Everything is fiction about fictional drivers.
ABILITY_FIRST = 211
assert len(CUES) == len(CUE_NAMES) == ABILITY_FIRST
ABILITY_CUES = [
    ("CastAbilityRainStrong", [_cast("The wet is one of this driver's strengths.", "雨は、このドライバーの得意分野です。")]),
    ("CastAbilityRainWeak", [_cast("The wet has never been this driver's favourite.", "雨は、このドライバーが苦手としている条件です。")]),
    ("CastAbilityStartStrong", [_cast("Up on the grid position already, and starts are a strength here.", "グリッドから順位を上げています。スタートが得意なドライバーです。")]),
    ("CastAbilityStartWeak", [_cast("Down on the grid position. Starts are not this driver's strength.", "グリッドから順位を下げています。スタートは苦手なドライバーです。")]),
    ("CastAbilityPole", [_cast("On pole position. One flying lap is this driver's strength.", "ポールポジションです。一発の速さが持ち味のドライバーです。")]),
    ("CastAbilityFrontThree", [_cast("Starting in the top three. Qualifying suits this driver.", "上位3番手からのスタート。予選を得意とするドライバーです。")]),
    ("CastAbilityStint", [_cast("The longest run on these tyres. Looking after them is this driver's skill.", "このタイヤで最も長く走っています。タイヤの扱いが上手いドライバーです。")]),
]
LIVELY += ABILITY_CUES
CUE_NAMES += [name for name, _ in ABILITY_CUES]
CUES += [takes[0] for _, takes in ABILITY_CUES]
CALL_COUNT = len(CUES)
assert CALL_COUNT == len(CUE_NAMES) == 218
# Written and wired but without a voice by decision (2026-12-24): the race so far never changes the pace mode. The game
# leaves a cue without a clip out of the draw.
UNVOICED = {CUE_NAMES.index("CastPacePush"), CUE_NAMES.index("CastPaceSave")}
# The ability lines have no voice in the product bank yet: render them with --ability-only, then take them out of here.
UNVOICED |= set(range(ABILITY_FIRST, CALL_COUNT))
BANNED = ("damage", "puncture", "contact", "crash", "collision", "safety car", "yellow", "flag", "mistake", "error",
          "engine", "gearbox", "failure", "penalty", "brake")
# The one cue that may say the words: it is spoken only for a car the yellow-flag display shows stopped.
BANNED_ALLOWED = {"CastYellow": ("yellow", "flag"), "CastWhyBrake": ("brake",), "CastReplayBrake": ("brake",),
                  "CastBrakeLater": ("brake",),
                  "CastStewardReview": ("contact",), "CastStewardFive": ("penalty",),
                  "CastStewardTen": ("penalty",)}
# Cue 160 is team radio whose engineer line leads into a number piece, like cue 56, but the driver asks first.
RADIO_ASK = {CUE_NAMES.index("RadioAskGapAhead")}

# Cast slots (P3): the numbers the presenter appends to a composed call. Order mirrors FRaceAudio::CastSlot*.
CAST_SPEED = 1.04
def cast_pieces():
    words = ["zero"] + NUMBER_WORDS
    out = []
    for n in range(1, 25):
        out.append((f"p{n}", f"P {words[n]}.", f"P{n}.", f"{n}位。"))
    for t in range(1, 30):
        said = f"point {words[t]} of a second." if t < 10 else f"{words[t // 10]} point {words[t % 10]} seconds."
        out.append((f"t{t}", said, f"{t // 10}.{t % 10} seconds.", f"{t // 10}.{t % 10}秒。"))
    for n in range(3, 10):
        out.append((f"s{n}", f"{words[n]} seconds.", f"{n} seconds.", f"{n}秒。"))
    for n in range(2, 8):
        out.append((f"l{n}", f"{words[n].capitalize()} laps to go.", f"{n} laps to go.", f"残り{n}周。"))
    # Common gaps (docs/commentary-common-gaps.md). Appended, so slots 0-65 keep their numbers.
    # 66-96 item 7: whole seconds 10-40 for a pit stop (3-9 are slots 53-59).
    for n in range(10, 41):
        out.append((f"s{n}", f"{spoken_number(n)} seconds.", f"{n} seconds.", f"{n}秒。"))
    # 97-169 item 7: a lap time in three pieces, "One" "thirty-two" "point four." (1:32.4).
    for m in range(1, 4):
        out.append((f"lm{m}", f"{words[m].capitalize()}", f"{words[m].capitalize()}", f"{m}分"))
    for n in range(60):
        said = f"oh {words[n]}" if 0 < n < 10 else "oh oh" if n == 0 else spoken_number(n)
        out.append((f"ls{n:02d}", said, said, f"{n:02d}"))
    for d in range(10):
        out.append((f"lt{d}", f"point {words[d]}.", f"point {words[d]}.", f".{d}秒。"))
    # 170-185 item 9: nations, in the order of NATIONS (RaceAudio.cpp CastNationCodes).
    for code, english, japanese in NATIONS:
        out.append((f"n{code.lower()}", f"{english}.", f"{english}.", f"{japanese}。"))
    # 186-209 item 9: each car's team (RaceRoster::Teams, index = car id).
    for car, team in enumerate(TEAMS, start=1):
        out.append((f"k{car}", f"{team}.", f"{team}.", f"{team}。"))
    out += p456.slots()  # 210-232
    out += cv.catch_slots(words)  # 233-238 (docs/commentary/design-contract.md)
    # 239-249: the real Formula teams, in the order of FormulaRoster::ETeam.
    for n, team in enumerate(FORMULA_TEAMS, start=1):
        out.append((f"kf{n}", f"{team}.", f"{team}.", f"{team}。"))
    return out
CAST_SLOTS = 250
CAST_FIRST_SECONDS, CAST_FIRST_LAPTIME, CAST_FIRST_NATION, CAST_FIRST_TEAM = 66, 97, 170, 186
# The 16 nations of the name pool (RaceRoster.h), in the order RaceAudio.cpp looks them up.
NATIONS = [
    ("JPN", "Japan", "日本"), ("USA", "the United States", "アメリカ"), ("DEU", "Germany", "ドイツ"),
    ("FRA", "France", "フランス"), ("ITA", "Italy", "イタリア"), ("ESP", "Spain", "スペイン"),
    ("NOR", "Norway", "ノルウェー"), ("SWE", "Sweden", "スウェーデン"), ("DNK", "Denmark", "デンマーク"),
    ("FIN", "Finland", "フィンランド"), ("NLD", "the Netherlands", "オランダ"), ("POL", "Poland", "ポーランド"),
    ("POR", "Portugal", "ポルトガル"), ("KOR", "South Korea", "韓国"), ("IND", "India", "インド"),
    ("IRL", "Ireland", "アイルランド"),
]
# RaceRoster::Teams, same order (one fixed team per car).
TEAMS = [
    "Azure Kite Racing", "Crimson Ledger Motorsport", "Verdant Arc Racing", "Ember Coast GT", "Polar Line Racing",
    "Night Comet Team", "Violet Meridian GT", "Lime Circuit Works", "Garnet Crown Racing", "Skyline Tide Racing",
    "Sunvane Motorsport", "Graphite Teal GT", "Rose Static Racing", "Deep Harbor Racing", "Forest Pennant Racing",
    "Silver Current GT", "Copper Dawn Racing", "Lagoon Spark Racing", "Oxblood Works", "Neon Fern Racing",
    "Ivory Wave GT", "Midnight Flare Racing", "Gilded Hornet Racing", "Magenta Drift Racing",
]
# FormulaRoster.h, same order.
FORMULA_TEAMS = [
    "McLaren", "Mercedes", "Red Bull Racing", "Ferrari", "Williams", "Racing Bulls", "Aston Martin", "Haas", "Audi",
    "Alpine", "Cadillac",
]
TENS = {20: "twenty", 30: "thirty", 40: "forty", 50: "fifty"}
TEENS = ["ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"]
def spoken_number(n):
    """0-59 as read aloud: "thirty-two"."""
    ones = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"]
    if n < 10:
        return ones[n]
    if n < 20:
        return TEENS[n - 10]
    return TENS[n // 10 * 10] + ("" if n % 10 == 0 else "-" + ones[n % 10])
# Cues that keep their closing squelch off: the game appends a number piece that carries it (idea 6).
OPEN_ENDED = {55, 56, 57, 67, 68, 69, 70, 160}
MAX_WORDINGS = 6  # FRaceAudio::MaxWordings: voice-N-v1 ... voice-N-v6

# Other wordings for the same moment (immersion idea 7, then ideas 1, 3 and 8). Each variant keeps the roles of its
# base cue, so it has the same cast masks. Files: voice-N-vK.wav and voice-N-vK-mX.wav, manifest "variant": K.
VARIANTS = {
    # Radio (idea 1). Team radio had one wording per moment before.
    0: [
        [(ENG, "Box, box. Box this lap.", "ボックス、ボックス。この周で入って。"), (DRIVER, "Copy, boxing.", "了解、入る。")],
        [(ENG, "Pit this lap. We're ready for you.", "この周でピットへ。準備はできてる。"), (DRIVER, "Understood. Coming in.", "わかった、入るよ。")],
    ],
    1: [
        [(ENG, "Good stop. Go, go.", "いい作業だ。行け、行け。")],
        [(ENG, "All done. Watch for cars in the fast lane.", "作業完了。ファストレーンの車に注意。")],
    ],
    2: [
        [(ENG, "Stopped car up ahead. Take care.", "前方に止まっている車。気をつけて。")],
    ],
    3: [
        [(DRIVER, "That's it. The car's done.", "ここまでだ。もう車が動かない。"), (ENG, "Okay. Thanks for the effort.", "了解。よく頑張ってくれた。")],
    ],
    5: [
        [(CAST, "New leader! That's a big moment in this race.", "新しいトップです！ このレースの大きな場面です。")],
        [(CAST, "And the order at the front has flipped!", "先頭の順位がひっくり返りました！")],
    ],
    7: [
        [(ENG, "And go, go, go!", "行け、行け、行け！")],
        [(ENG, "Green flag. Go.", "グリーンフラッグ。行け。")],
    ],
    8: [
        [(ENG, "Car on your side. Hold your line.", "横に車。ラインを守って。")],
        [(ENG, "Alongside, alongside.", "並ばれてる、並ばれてる。")],
    ],
    9: [
        [(ENG, "You're clear.", "クリアだ。")],
        [(ENG, "All clear.", "もう誰もいない。")],
    ],
    10: [
        [(ENG, "Pit lane. Limiter on.", "ピットレーン。リミッターを。")],
        [(ENG, "In the lane now. Watch the speed.", "ピットレーンだ。速度に注意。")],
    ],
    11: [
        [(ENG, "Back out on track. Watch the traffic.", "コースに戻った。周りの車に注意。")],
        [(ENG, "Rejoined. Let's build the tyres up.", "復帰した。タイヤを温めていこう。")],
    ],
    12: [
        [(ENG, "Good move. Keep it clean now.", "いい追い抜きだ。ここからはクリーンに。")],
        [(ENG, "Nice one. That's the place.", "ナイス。順位を取った。")],
        [(ENG, "Great pass. Let's build a gap.", "見事なパス。差を広げよう。")],
    ],
    13: [
        [(ENG, "They got by. Stay with them.", "抜かれた。ついていこう。")],
        [(ENG, "Lost the place. Plenty of race left.", "順位を落とした。まだレースは残ってる。")],
    ],
    14: [
        [(ENG, "Checkered flag. Nice and easy back to the pits.", "チェッカーフラッグ。ゆっくりピットへ戻って。")],
    ],
    # Broadcast pairs. 18, 19, 21, 23 and 24 are also mixed lead-by-reply in the game (idea 5).
    18: [
        [(CAST, "Pit lane now for a car from the top five.", "トップ5の1台がピットレーンへ。"),
         (PIT, "A clean stop and a clean release, that's all they need.", "作業とリリースがきれいに決まれば十分です。")],
        [(CAST, "Into the pits from the front group.", "先頭集団から1台がピットへ。"),
         (PIT, "The out-lap matters as much as the stop itself.", "作業と同じくらいアウトラップが大事です。")],
    ],
    19: [
        [(CAST, "Through, and that's the place.", "抜いて、順位を奪いました。"),
         (ANALYST, "Good commitment on the brakes there.", "ブレーキングでしっかり踏み込みましたね。")],
        [(CAST, "Up the inside, and done.", "インを突いて、決めました。"),
         (ANALYST, "Now they've got to hold it down the next straight.", "次の直線で守り切れるかです。")],
    ],
    20: [
        [(ANALYST, "Second's filling the leader's mirrors now. One mistake and it's gone.", "2位がトップのミラーいっぱいに映っています。ミスひとつで順位が入れ替わります。")],
    ],
    21: [
        [(CAST, "Two cars wheel to wheel in the midfield.", "中団で2台が並んでいます。"),
         (ANALYST, "Whoever gets the better exit comes out ahead.", "立ち上がりがいい方が前に出ます。")],
        [(CAST, "Side by side through the midfield.", "中団で横並びです。"),
         (ANALYST, "Somebody has to give at the next corner.", "次のコーナーでどちらかが引くことになります。")],
    ],
    22: [
        [(ANALYST, "That's a comfortable gap at the front now. The fight's further back.", "トップの差には余裕があります。争いはもっと後ろです。")],
    ],
    23: [
        [(CAST, "Last lap for the leader.", "トップ、ファイナルラップに入りました。"),
         (ANALYST, "Just keep it clean from here.", "ここからはミスなくまとめるだけです。")],
        [(CAST, "The leader starts the final lap.", "トップがファイナルラップに入ります。"),
         (ANALYST, "One more clean lap and it's done.", "あと1周きれいに走れば決まりです。")],
    ],
    24: [
        [(CAST, "The leader pits, and there's a new car out front.", "トップがピットに入り、先頭が入れ替わります。"),
         (PIT, "That's only the order on the road. Let the stops play out first.", "今はコース上だけの順位です。全員のピットが終わるまで待ちましょう。")],
        [(CAST, "A pit stop hands over the lead.", "ピットストップでトップが入れ替わります。"),
         (PIT, "It won't be the real order until everyone has stopped.", "全員がピットを終えるまでは本当の順位ではありません。")],
    ],
    25: [
        [(ANALYST, "Second's gaining corner by corner. This is getting close.", "2位がコーナーごとに差を詰めています。かなり近づいてきました。")],
    ],
    26: [
        [(ENG, "You're catching the car ahead. Good pace.", "前の車に追いついてきている。いいペースだ。")],
        [(ENG, "Gap ahead is coming down.", "前との差が縮まっている。")],
    ],
    # Before the race and the quiet spell (idea 8).
    29: [
        [(CAST, "The grid's formed up at Aoyama. A clean run to turn one is the first job.", "青山リングにグリッドがそろいました。まずは1コーナーをきれいに抜けることです。")],
        [(CAST, "Engines are running at Aoyama. Track position counts for a lot here.", "青山リング、エンジンがかかりました。ここでは前にいることが大きな意味を持ちます。")],
    ],
    30: [
        [(ANALYST, "Not much changing for now. Watch the lines through the fast corners, they're all a little different.", "しばらく動きは少なめです。高速コーナーのライン取り、各車少しずつ違いますね。")],
        [(ANALYST, "Everyone's settled into a rhythm. The next chance usually comes when the gaps close up again.", "各車リズムに乗ってきました。次のチャンスは、また差が縮まったときに来ることが多いです。")],
        [(ANALYST, "A quiet moment, but look at the gaps. They're moving a tenth at a time.", "静かな時間帯ですが、差を見てください。0.1秒ずつ動いています。")],
        [(ANALYST, "Nobody's making mistakes right now. That's what keeps the order settled.", "今は誰もミスをしていません。だから順位が落ち着いているんです。")],
    ],
    # New cues (ideas 3 and 4).
    31: [[(ENG, "Checkered flag, and you've won it!", "チェッカー、優勝だ！"), (DRIVER, "Get in! What a race!", "よし！ 最高のレースだ！")]],
    32: [[(ENG, "Podium finish. Really strong drive today.", "表彰台フィニッシュ。今日は本当に強い走りだった。")]],
    33: [[(ENG, "Flag. Better than where we started. Nice job.", "チェッカー。スタートより前で終われた。ナイス。")]],
    34: [[(ENG, "Flag. Not the result we wanted, but you brought it home.", "チェッカー。望んだ結果じゃないが、完走してくれた。")]],
    35: [[(CAST, "A podium place changes hands!", "表彰台圏内の順位が動きました！"),
          (ANALYST, "Now the pressure's on the car that lost it.", "今度は抜かれた側がプレッシャーを受けます。")]],
    36: [[(CAST, "Last time around, and there's nothing in it!", "最後の1周、差はほとんどありません！"),
          (ANALYST, "Watch the exits. That's where a pass comes from.", "立ち上がりに注目です。抜くならそこからです。")]],
    42: [[(ANALYST, "In the wet, a tidy lap is worth more than a brave one.", "ウェットでは、攻めた1周よりまとめた1周の方が価値があります。")]],
    43: [[(CAST, "A new best lap of the race!", "レースのベストラップ更新です！"),
          (ANALYST, "The tyres must be right in the window now.", "タイヤがちょうどいい温度に入っているんでしょう。")]],
    45: [[(ENG, "That's your best lap so far.", "ここまでで一番いいラップだ。")]],
    46: [[(ENG, "Tyres are in the window now.", "タイヤは適正温度に入った。")]],
    50: [[(ENG, "This lap and one more.", "この周とあと1周。")]],
    51: [[(ENG, "Final lap now. Keep it clean.", "最終周だ。きれいにまとめよう。")]],
    54: [[(ENG, "Pressure from behind. They're right on your gearbox.", "後ろから来ている。ぴったりついている。")]],
    58: [[(ANALYST, "Not many laps left. Everyone's weighing up how much risk to take.", "残り周回は多くありません。各車どこまでリスクを取るか考えています。")]],
}
# Radio variety: the number openers had one wording each and were most of the radio traffic.
def _eng(*pairs):
    return [[(ENG, english, japanese)] for english, japanese in pairs]


VARIANTS.update({
    55: _eng(("Position now,", "今の順位、"), ("You're running", "現在、"), ("Current position,", "現在のポジション、"),
             ("That puts you", "これで"), ("Running in", "現在の位置、")),
    56: _eng(("Gap ahead,", "前との差、"), ("Car in front,", "前の車まで、"), ("To the car in front,", "前の車との差は、"),
             ("Interval to the car ahead,", "前とのインターバル、"), ("Ahead of you, the gap is", "前の車との間隔は、")),
    57: _eng(("Gap behind,", "後ろとの差、"), ("Car behind is at", "後ろの車は、"), ("Behind you,", "後ろの車まで、"),
             ("Car behind, gap", "後ろの車との差、"), ("Your margin to the car behind,", "後ろとのマージン、")),
    67: _eng(("Closing on the car ahead,", "前に近づいている、"), ("You're catching them. Gap,", "追いついている。差は、")),
    68: _eng(("Car ahead has pulled out a bit,", "前の車が少し離れた、"),
             ("Losing a bit to the car ahead,", "前に少し離されている、")),
    69: _eng(("Gap behind is coming down,", "後ろとの差が縮まっている、"), ("They're closing from behind,", "後ろが近づいている、")),
    70: _eng(("Gap behind is growing,", "後ろとの差が広がっている、"),
             ("Pulling clear of the car behind,", "後ろを離しつつある、")),
    71: _eng(("Three laps remaining.", "残り3周だ。")),
    73: _eng(("Temperatures are fine. Tyres are working.", "温度は問題ない。タイヤは機能している。")),
    75: _eng(("That lap was an improvement.", "今の周は前より良くなった。")),
    81: _eng(("Good job. Keep doing what you're doing.", "いいぞ。その調子で。"),
             ("Stay focused. Good work so far.", "集中を切らさずに。ここまでいい仕事だ。")),
})
VARIANTS[30] += [
    [(ANALYST, "Nothing's changed for a while. The next move usually starts with someone losing a tenth.",
      "しばらく動きがありません。次の展開は、誰かが0.1秒失うところから始まります。")],
    [(ANALYST, "A calmer phase. Everyone's found a rhythm through the faster corners.",
      "落ち着いた時間帯です。各車、高速コーナーでリズムをつかんでいます。")],
]
VARIANTS[58] += [
    [(ANALYST, "Not long left now. Every tenth counts from here.", "残りわずか。ここからは0.1秒が大事です。")],
    [(ANALYST, "The closing laps. Track position is everything now.", "終盤です。今は前にいることがすべてです。")],
]
for _i, (_, _takes) in enumerate(LIVELY, start=LIVELY_FIRST):
    if len(_takes) > 1:
        VARIANTS[_i] = _takes[1:]
# Commentary variety, stage 2 P: more wordings for the calls heard most, and more than "Copy" from the drivers.
for _name, _more in [*cv.MORE_CAST.items(), *cv2.MORE_HOT.items()]:
    VARIANTS.setdefault(CUE_NAMES.index(_name), []).extend(_cast(en, ja) for en, ja in _more)
for _name, _more in cv.MORE_ANALYST.items():
    VARIANTS.setdefault(CUE_NAMES.index(_name), []).extend(_calm(en, ja) for en, ja in _more)
for _name, _more in cv.MORE_PAIR.items():
    VARIANTS.setdefault(CUE_NAMES.index(_name), []).extend(_pair(c_en, c_ja, a_en, a_ja) for (c_en, c_ja), (a_en, a_ja) in _more)
# The same sentence again at another pace (idea 10): wordings after the text variants, same words, "speed": factor.
SPEED_TAKES = {5: [1.08], 7: [1.08], 8: [1.10], 9: [.92], 12: [.95], 13: [1.06]}
# Broadcast pairs the game may mix lead-by-reply (idea 5); every wording keeps the same two roles.
COMBINE = {18, 19, 21, 23, 24, 35, 36, 43}

# Optional driver replies after a one-line engineer call (idea 9): reply-N-K[-cS][-f].wav, played some of the time.
REPLIES = {
    1: [("Copy, thanks guys.", "了解、みんなありがとう。")],
    9: [("Copy.", "了解。")],
    12: [("Yeah, got him.", "よし、抜いた。"), ("Copy. Felt good.", "了解。手応えあり。")],
    13: [("Yeah, I know.", "ああ、わかってる。"), ("Copy. I'll stay close.", "了解。離されないようにする。")],
    26: [("Copy, I can see them.", "了解、見えてる。")],
    32: [("Great job, everyone. Thank you.", "みんな、よくやった。ありがとう。")],
    33: [("Thanks. Good race.", "ありがとう。いいレースだった。")],
    34: [("Yeah... not our day.", "ああ…今日はついてなかった。")],
    44: [("Felt good, that one.", "今の周は手応えがあった。")],
    47: [("Copy, taking it easy.", "了解、慎重にいく。")],
    48: [("Copy, pushing.", "了解、プッシュする。")],
    49: [("Copy.", "了解。")],
    51: [("Copy, bringing it home.", "了解、持ち帰る。")],
    52: [("Yeah, good launch.", "うん、いい蹴り出しだった。")],
    53: [("Copy. I'll get them back.", "了解。取り返す。")],
    54: [("Copy, I've seen them.", "了解、見えてる。")],
    # Radio variety: the driver now answers more than strategy calls.
    14: [("Copy. Thanks, everyone.", "了解。みんなありがとう。")],
    45: [("Yeah, that felt tidy.", "うん、まとまった周だった。")],
    46: [("Copy, feels good.", "了解、いい感じだ。")],
    50: [("Copy, two to go.", "了解、あと2周。")],
    71: [("Copy.", "了解。")],
    73: [("Yeah, they feel good.", "うん、いい感触だ。")],
    74: [("Copy, I'll look after them.", "了解、いたわる。")],
    75: [("Copy, thanks.", "了解、ありがとう。")],
    76: [("Copy.", "了解。")],
    77: [("Copy. Keep me posted.", "了解。また教えて。")],
    78: [("Copy, I'll keep at it.", "了解、粘る。")],
    79: [("Copy, understood.", "了解、わかった。")],
    80: [("Copy, thanks.", "了解、ありがとう。")],
    81: [("Yeah, feeling good.", "うん、調子はいい。"), ("Copy, thanks.", "了解、ありがとう。")],
}
for _cue, _more in cv.MORE_REPLIES.items():
    REPLIES.setdefault(_cue, []).extend(_more)
MAX_REPLIES = 3  # FRaceAudio::MaxReplies

# Team radio crews (idea 7): each car's crew is RaceRoster::RadioCrewOf (car id % 3). Crew 0 is the original pair,
# so its files keep their old names; crews 1 and 2 add -cS to every radio file. Kokoro v1.0 voice ids.
CREWS = [
    {ENG: (("bm_george", "en-gb"), ("bf_alice", "en-gb")), DRIVER: (("am_michael", "en-us"), ("af_sarah", "en-us"))},
    {ENG: (("bm_daniel", "en-gb"), ("bf_isabella", "en-gb")), DRIVER: (("am_puck", "en-us"), ("af_bella", "en-us"))},
    {ENG: (("bm_lewis", "en-gb"), ("af_aoede", "en-us")), DRIVER: (("am_liam", "en-us"), ("af_kore", "en-us"))},
]
for _role in (ENG, DRIVER):
    assert CREWS[0][_role] == ((VOICE[_role][0], VOICE[_role][1]), FEMALE_VOICE[_role])

# Number pieces (idea 6), engineer voice, closing squelch only: num-pN (P1-P24), num-gT (T tenths, 0.2-2.9 s),
# num-sS (3-9 whole seconds). Slot order mirrors FRaceAudio::NumberSlot.
NUMBER_SPEED = 1.04
def number_pieces():
    words = ["zero"] + NUMBER_WORDS
    out = []
    for n in range(1, 25):
        out.append((f"p{n}", f"P {words[n]}.", f"P{n}.", f"{n}位。"))
    for t in range(2, 30):
        out.append((f"g{t}", f"{words[t // 10]} point {words[t % 10]}.", f"{t // 10}.{t % 10}.", f"{t // 10}.{t % 10}秒。"))
    for s in range(3, 10):
        out.append((f"s{s}", f"{words[s]} seconds.", f"{s} seconds.", f"{s}秒。"))
    return out
NUMBER_SLOTS = 59

# Car-number callouts (immersion ideas 6 and 7): the presenter names the car before a cue about it.
# The callout is two clips the game plays in sequence: a car-number piece ("Car fourteen,") and a
# surname piece ("Smith."). Driver names rotate per race: RaceRoster draws 24 surnames from this
# pool by the race seed, so the surname clips are keyed by pool index, not by car. Keep POOL in step
# with ue/Source/RaceSpectator/RaceRoster.h (same order): common surnames of each nation.
POOL = [
    ("Tanaka", "タナカ"), ("Suzuki", "スズキ"), ("Yamamoto", "ヤマモト"),
    ("Smith", "スミス"), ("Johnson", "ジョンソン"), ("Williams", "ウィリアムズ"), ("Brown", "ブラウン"),
    ("Schneider", "シュナイダー"), ("Fischer", "フィッシャー"), ("Weber", "ヴェーバー"), ("Hoffmann", "ホフマン"),
    ("Martin", "マルタン"), ("Bernard", "ベルナール"), ("Dubois", "デュボワ"), ("Moreau", "モロー"),
    ("Rossi", "ロッシ"), ("Russo", "ルッソ"), ("Ferrari", "フェラーリ"), ("Greco", "グレコ"),
    ("Garcia", "ガルシア"), ("Rodriguez", "ロドリゲス"), ("Gonzalez", "ゴンサレス"), ("Lopez", "ロペス"),
    ("Hansen", "ハンセン"), ("Larsen", "ラーセン"), ("Olsen", "オルセン"),
    ("Andersson", "アンデション"), ("Johansson", "ヨハンソン"), ("Karlsson", "カールソン"),
    ("Nielsen", "ニールセン"), ("Pedersen", "ペダーセン"), ("Jensen", "イェンセン"),
    ("Korhonen", "コルホネン"), ("Virtanen", "ヴィルタネン"), ("Makinen", "マキネン"),
    ("De Jong", "デ・ヨング"), ("Bakker", "バッカー"), ("Janssen", "ヤンセン"),
    ("Nowak", "ノヴァク"), ("Kowalski", "コヴァルスキ"), ("Wisniewski", "ヴィスニェフスキ"),
    ("Silva", "シルヴァ"), ("Santos", "サントス"), ("Ferreira", "フェレイラ"),
    ("Kim", "キム"), ("Lee", "イ"), ("Park", "パク"),
    ("Patel", "パテル"), ("Kumar", "クマール"), ("Singh", "シン"),
    ("Murphy", "マーフィー"), ("Kelly", "ケリー"), ("Byrne", "バーン"),
    # Appended 2026-12-16 (four surnames per nation, indices of existing entries unchanged):
    ("Sato", "サトウ"), ("Johansen", "ヨハンセン"), ("Larsson", "ラーション"), ("Christensen", "クリステンセン"),
    ("Jarvinen", "ヤルヴィネン"), ("Smit", "スミット"), ("Wozniak", "ヴォズニャク"), ("Costa", "コスタ"),
    ("Choi", "チェ"), ("Sharma", "シャルマ"), ("Sullivan", "サリヴァン"),
]
# The nation of each POOL entry, same order (RaceRoster.h; check_roster compares them).
POOL_NATION = ["JPN"] * 3 + ["USA"] * 4 + ["DEU"] * 4 + ["FRA"] * 4 + ["ITA"] * 4 + ["ESP"] * 4 + ["NOR"] * 3 + ["SWE"] * 3 + \
    ["DNK"] * 3 + ["FIN"] * 3 + ["NLD"] * 3 + ["POL"] * 3 + ["POR"] * 3 + ["KOR"] * 3 + ["IND"] * 3 + ["IRL"] * 3 + \
    ["JPN", "NOR", "SWE", "DNK", "FIN", "NLD", "POL", "POR", "KOR", "IND", "IRL"]
NUMBER_WORDS = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
                "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen", "twenty",
                "twenty-one", "twenty-two", "twenty-three", "twenty-four"]
CALLOUT_SPEED = 1.04
# Different intentions have different pacing, not a single uniform narration rate.
PACE = {
    0: (1.10,1.13), 1:(.99,), 2:(1.10,), 3:(.92,.97), 4:(1.08,),
    5:(1.06,), 6:(1.01,), 7:(1.13,), 8:(1.06,), 9:(1.09,), 10:(1.01,),
    11:(1.01,), 12:(1.03,), 13:(.99,), 14:(.97,), 15:(1.03,.94),
    16:(1.01,.94),17:(.99,),18:(1.05,.97),19:(1.07,.99),20:(.95,),
    21:(1.04,.96),22:(.96,),23:(1.02,.97),24:(1.05,.97),25:(.96,),26:(1.02,),27:(.99,),28:(.97,),
}
_cue = {name: index for index, name in enumerate(CUE_NAMES)}
# Delivery (P4): hot calls are read about 10% faster, the reflective ones about 5% slower.
HOT_CUES = ("CastSpin", "LeadChangeHot", "CastPassFrontHot", "RaceFinishHot", "CastFinalLapHot", "CastGapDownHot",
            "CastBattleHot", "CastPressureHot")
CALM_CUES = ("CastWrapLedAll", "CastWrapClose", "CastWrapClean", "CastAside", "CastPredictWrong", "CastDriverOfDayWhy",
              "CastBattleCalm", "CastPressureCalm")
for _name in HOT_CUES:
    PACE[_cue[_name]] = tuple(round(VOICE[role][2]*1.10, 4) for role, _, _ in CUES[_cue[_name]])
for _name in CALM_CUES:
    PACE[_cue[_name]] = tuple(round(VOICE[role][2]*.95, 4) for role, _, _ in CUES[_cue[_name]])
REPLY_PAUSE = {0:.205, 3:.285, 15:.30, 16:.33, 18:.22, 19:.24, 21:.24, 23:.29, 24:.21}

def filtered(raw: bytes, in_rate: int, role: str) -> np.ndarray:
    radio=role in (ENG,DRIVER)
    filters = ("highpass=f=270,lowpass=f=2650,equalizer=f=830:width_type=q:width=1.05:g=2,acompressor=threshold=0.105:ratio=2.4:attack=8:release=62"
               if radio else "highpass=f=88,lowpass=f=8400,acompressor=threshold=0.16:ratio=1.7:attack=13:release=85")
    if role==DRIVER:
        filters=filters.replace("f=2650","f=2840").replace("f=830","f=710")
    b = subprocess.run(["ffmpeg", "-v", "error", "-f", "f32le", "-ar", str(in_rate), "-ac", "1",
                        "-i", "pipe:0", "-af", filters, "-ar", str(RATE), "-f", "f32le", "pipe:1"],
                       input=raw, capture_output=True, check=True).stdout
    x = np.frombuffer(b, dtype="<f4").copy()
    # Keep quiet phoneme boundaries while dropping auto-added lead/tail silence.
    blocks = np.array_split(x, max(1, len(x)//480))
    active = np.flatnonzero([np.sqrt(np.mean(y*y))>.009 for y in blocks])
    if not len(active):
        raise RuntimeError("Silent TTS output")
    bounds = np.cumsum([0]+[len(y) for y in blocks])
    x = x[max(0,bounds[active[0]]-640):min(len(x),bounds[active[-1]+1]+900)]
    blocks = np.array_split(x, max(1,len(x)//480))
    rms = float(np.percentile([np.sqrt(np.mean(y*y)) for y in blocks], 67))
    x *= min(5., (.26 if radio else .255)/max(.012,rms))
    x = .73*np.tanh(x/.73)
    fade = np.linspace(0,1,240)
    x[:240] *= fade
    x[-240:] *= fade[::-1]
    return x

def squelch(rng: np.random.Generator, duration: float, tail: bool) -> np.ndarray:
    n = round(RATE*duration)
    white = rng.standard_normal(n)
    f = np.fft.rfftfreq(n, 1/RATE)
    # Measured public timing-feed examples use a quiet narrow channel with
    # intermittent ticks, not a full-band noise wash. This is original synthesis.
    band = (1.-np.exp(-(f/620)**3))*np.exp(-(f/(3040 if tail else 2710))**5)
    hiss = np.fft.irfft(np.fft.rfft(white)*band, n)
    t = np.arange(n)/RATE
    u = t/max(duration,1e-6)
    attack=np.minimum(t/(.0027 if tail else .0015),1.)
    stop=np.maximum(0.,np.minimum((duration-t)/(.0035 if tail else .007),1.))
    if tail:
        envelope=attack*stop*(.8*np.exp(-u*2.7)+.19*np.exp(-((u-.61)/.20)**2))
    else:
        envelope=attack*stop*(.65*np.exp(-u*4.7)+.25*np.exp(-((u-.30)/.20)**2))
    # A short, damped switch transient carries the edge through the engine sound.
    click=np.sin(2*np.pi*980*t)*np.exp(-t/.0049)
    click+=.31*np.sin(2*np.pi*1690*t)*np.exp(-t/.0031)
    y=hiss*envelope
    y *= (.089 if tail else .081)/max(np.sqrt(np.mean(y*y)),1e-6)
    return (.46*np.tanh((y+.155*click)/.46)).astype("float32")

def write_wav(path: Path, x: np.ndarray) -> None:
    with wave.open(str(path),"wb") as w:
        w.setparams((1,2,RATE,0,"NONE","not compressed"))
        w.writeframes(np.round(np.clip(x,-.99,.99)*32767).astype("<i2").tobytes())


def is_radio(lines) -> bool:
    return lines[0][0] in (ENG, DRIVER)

def wordings(i: int):
    """Wording 1.. of cue i: text variants first, then the same base words at another pace."""
    out = [(lines, 1.) for lines in VARIANTS.get(i, [])]
    out += [(CUES[i], factor) for factor in SPEED_TAKES.get(i, [])]
    assert len(out) <= MAX_WORDINGS, (i, len(out))
    return out

def masks_for(lines):
    relevant = 0
    for role, _, _ in lines:
        relevant |= ROLE_BIT[role]
    return [mask for mask in range(4) if not mask & ~relevant]

def crews_for(lines):
    return range(len(CREWS)) if is_radio(lines) else range(1)

def clip_count() -> int:
    """Number of WAVs the bank holds."""
    n = sum(len(masks_for(lines)) for lines in CUES[:31])
    assert n == BASE_CLIPS, n
    n = 0
    for i, lines in enumerate(CUES):
        if i in UNVOICED:
            continue
        takes = 1 + len(wordings(i))
        n += takes * len(masks_for(lines)) * len(crews_for(lines))
    n += 2 * len(NUMBER_WORDS) + 2 * len(POOL)
    n += sum(len(r) for r in REPLIES.values()) * 2 * len(CREWS)
    n += NUMBER_SLOTS * 2 * len(CREWS)
    n += CAST_SLOTS * 2
    n += len(bio_parts())
    return n

def check_roster() -> None:
    """NATIONS and TEAMS must match RaceRoster.h (the slots are looked up by nation code and car id)."""
    import re
    header = Path(__file__).resolve().parents[2] / "ue/Source/RaceSpectator/RaceRoster.h"
    if not header.is_file():
        return
    text = header.read_text(encoding="utf-8")
    pool = re.findall(r'\{TEXT\("[^"]+"\),\s*TEXT\("[^"]+"\),\s*TEXT\("[^"]+"\),\s*TEXT\("[^"]+"\),\s*&Nations::(\w+)\}', text)
    assert len(pool) == len(POOL), len(pool)
    assert sorted(set(pool)) == sorted(code for code, _, _ in NATIONS), (sorted(set(pool)), NATIONS)
    assert pool == POOL_NATION, pool
    teams = re.search(r"Teams\[\]\s*=\s*\{(.*?)\};", text, re.S)[1]
    assert re.findall(r'TEXT\("([^"]+)"\)', teams) == TEAMS
    formula = (header.parent / "FormulaRoster.h").read_text(encoding="utf-8")
    assert re.findall(r'\{TEXT\("([^"]+)"\),TEXT\("', formula) == FORMULA_TEAMS


def bio_parts():
    """(file, role, english, japanese, manifest fields, longest allowed seconds) for every backstory part, both genders."""
    out = []
    ranks = driver_bios.pool_ranks(POOL_NATION)
    for pool, ((last, last_ja), (n, r)) in enumerate(zip(POOL, ranks), start=1):
        for kind in range(driver_bios.KINDS):
            en, ja = driver_bios.presenter_line(n, r, kind, last, last_ja)
            for female in (0, 1):
                out.append((f"bio-{pool}-{kind}{'-f' if female else ''}.wav", CAST, en, ja,
                            dict(bio_pool=pool, bio_kind=kind, bio_option=driver_bios.option_for(n, r, kind)),
                            driver_bios.MAX_PRESENTER_S, female))
    for kind in range(driver_bios.KINDS):
        for option in range(driver_bios.OPTIONS):
            for wording in (1, 2):
                en, ja = driver_bios.note_line(kind, option, wording)
                for female in (0, 1):
                    out.append((f"bioa-{kind}-{option}-{wording}{'-f' if female else ''}.wav", ANALYST, en, ja,
                                dict(bio_note_kind=kind, bio_note_option=option, bio_note_wording=wording),
                                driver_bios.MAX_ANALYST_S, female))
    return out


def check_tables() -> None:
    driver_bios.check(BANNED, POOL, POOL_NATION)
    # 16 nations x 4 common surnames: no nation is favored in the per-race draw.
    assert len(NUMBER_WORDS) == 24 and len(POOL) == 64
    assert len(number_pieces()) == NUMBER_SLOTS
    pieces = cast_pieces()
    assert len(pieces) == CAST_SLOTS and len({name for name, _, _, _ in pieces}) == CAST_SLOTS
    assert [pieces[i][0] for i in (CAST_FIRST_SECONDS, CAST_FIRST_LAPTIME, CAST_FIRST_NATION, CAST_FIRST_TEAM)] == \
        ["s10", "lm1", "njpn", "k1"]
    assert len(NATIONS) == 16 and len(TEAMS) == 24
    check_roster()
    for i in range(LIVELY_FIRST, len(CUES)):
        for take in [CUES[i]] + [take for take, _ in wordings(i)]:
            for _, english, _ in take:
                plain = english.lower().replace("checkered flag", "")
                allowed = BANNED_ALLOWED.get(CUE_NAMES[i], ())
                assert not [w for w in BANNED if w in plain and w not in allowed], (i, english)
    for i, lines in enumerate(CUES):
        roles = [role for role, _, _ in lines]
        assert len({is_radio([line]) for line in lines}) == 1, i
        for k, (variant, _) in enumerate(wordings(i), start=1):
            assert {role for role, _, _ in variant} == set(roles), (i, k)
            if i in COMBINE:
                assert [role for role, _, _ in variant] == roles, (i, k)
        if i in COMBINE:
            assert not is_radio(lines) and len(lines) == 2 and lines[0][0] == CAST, i
        for text in [t for _, t, j in lines] + [j for _, t, j in lines]:
            assert text.strip(), i
    for i, replies in REPLIES.items():
        assert len(replies) <= MAX_REPLIES, i
        assert len(CUES[i]) == 1 and CUES[i][0][0] == ENG, i  # replies follow a one-line engineer call
    for i in OPEN_ENDED:
        # The number piece follows: every wording is a single engineer opener (or, for RADIO_ASK, the driver's
        # question then the engineer's opener), and no reply can follow it.
        roles = [DRIVER, ENG] if i in RADIO_ASK else [ENG]
        assert [role for role, _, _ in CUES[i]] == roles and i not in REPLIES, i
        for take, _ in wordings(i):
            assert [role for role, _, _ in take] == roles, i

def gap(seconds: float) -> np.ndarray:
    return np.zeros(round(seconds*RATE),dtype="float32")


for cue, takes in enumerate(OPENING_DECK, start=OPENING_FIRST):
    VARIANTS[cue] = [takes[1]]


def main():
    check_tables()
    p=argparse.ArgumentParser()
    p.add_argument("--model-dir", type=Path)
    p.add_argument("--out", type=Path)
    p.add_argument("--reuse", type=Path, help="Reuse matching local neural speech takes, never copy reference recordings")
    p.add_argument("--opening-overlay",action="store_true",
                   help="Render only the 64 new opening WAVs and a merged manifest against --reuse")
    p.add_argument("--cast-overlay",action="store_true",
                   help="Copy the --reuse bank and render only the cast slots it lacks")
    p.add_argument("--steward-only",action="store_true",help="Render only cues 202-206 and their standalone manifest; no old bank copied")
    p.add_argument("--strategy-only",action="store_true",help="Render only cues 207-210 into a standalone overlay; no old bank copied")
    p.add_argument("--ability-only",action="store_true",help="Render only cues 211-217 into a standalone overlay; no old bank copied")
    p.add_argument("--threads",type=int,default=2)
    p.add_argument("--count", action="store_true", help="Print the number of clips the bank holds and exit")
    a=p.parse_args()
    expected=clip_count()
    if a.count:
        print(expected)
        return
    if a.model_dir is None or a.out is None:
        p.error("--model-dir and --out are required")
    standalone = a.steward_only + a.strategy_only + a.ability_only
    if standalone and (standalone > 1 or a.opening_overlay or a.cast_overlay or a.reuse):
        p.error("standalone cue overlays cannot be combined with opening overlay, reuse or each other")
    content_lock.require(a.out)
    import onnxruntime as ort
    from kokoro_onnx import Kokoro
    a.out.mkdir(parents=True,exist_ok=True)
    options=ort.SessionOptions()
    options.intra_op_num_threads=max(1,min(a.threads,os.cpu_count() or 1))
    options.inter_op_num_threads=1
    sess=ort.InferenceSession(str(a.model_dir/"kokoro-fp32.onnx"),sess_options=options,providers=["CPUExecutionProvider"])
    class RateCompatibleSession:
        # kokoro-onnx 0.5.0 assumes int32 speed for input_ids exports.
        # Read the FP32 graph's actual schema so per-role pace is not truncated.
        def __init__(self, base):
            self.base=base
            self.float_speed=any(i.name=="speed" and i.type=="tensor(float)" for i in base.get_inputs())
        def __getattr__(self, key):
            return getattr(self.base,key)
        def run(self, output_names, inputs):
            if self.float_speed:
                inputs=dict(inputs,speed=np.asarray([self.speed],dtype=np.float32))
            return self.base.run(output_names,inputs)
    provider=RateCompatibleSession(sess)
    k=Kokoro.from_session(provider, str(a.model_dir/"voices.bin"))
    cache={}
    reuse_manifest=a.reuse/"speech-manifest.json" if a.reuse is not None else None
    prior_bank=json.loads(reuse_manifest.read_text(encoding="utf-8-sig")) if reuse_manifest and reuse_manifest.is_file() else []
    if a.opening_overlay and (len(prior_bank)!=1136 or any(row.get("cue",-1)>=OPENING_FIRST for row in prior_bank)):
        p.error("--opening-overlay requires --reuse with the complete legacy 1136-clip bank")
    if not a.opening_overlay:
        for prior in prior_bank:
            f=a.reuse/(prior.get("file") or f"voice-{prior['cue']}.wav")
            with wave.open(str(f),"rb") as w:
                pcm=np.frombuffer(w.readframes(w.getnframes()),"<i2").astype(np.float32)/32767.
            for prev in prior["lines"]:
                # Older manifests carry no speed: their takes only stand in for a cue's normal pace.
                speed=prev.get("speed")
                key=(prev["role"],prev.get("say",prev["text"]),prev["voice"],round(speed,4) if speed else "base")
                cache[key]=pcm[prev["start"]:prev["end"]].copy()
    manifest=[]

    def synth(role, text, voice, lang, speed, base=True):
        key=(role,text,voice,round(speed,4))
        if key not in cache and base and (role,text,voice,"base") in cache:
            cache[key]=cache[(role,text,voice,"base")]
        if key not in cache:
            provider.speed=speed
            samples,sr=k.create(text,voice=voice,lang=lang,speed=speed)
            cache[key]=filtered(np.asarray(samples,dtype="<f4").tobytes(),sr,role)
        return cache[key]

    def voice_of(role, female, crew):
        if role in CREWS[crew]:
            return CREWS[crew][role][female]
        return (VOICE[role][0],VOICE[role][1]) if not female else FEMALE_VOICE[role]

    def suffix(crew):
        return f"-c{crew}" if crew else ""

    def render(i, lines, variant=0, scale=1., crew=0):
        radio=is_radio(lines)
        is_opening=OPENING_FIRST<=i<OPENING_FIRST+len(OPENING_DECK)
        takes={}
        for j,(role,text,ja) in enumerate(lines):
            default_speed=VOICE[role][2]
            speed=PACE.get(i,(default_speed,)*len(lines))[j] if j<len(PACE.get(i,())) else default_speed
            if is_opening:
                speed=(1.10, .94)[j] if variant==0 else (1.06, .97)[j]
            speed*=scale
            say=text
            if is_opening:
                for shown, spoken in (("GT3s","gee tee threes"),("GT3","gee tee three"),
                                      ("M2","em two"),("718","seven eighteen")):
                    say=say.replace(shown,spoken)
            for female in (0,1):
                voice,lang=voice_of(role,female,crew)
                takes[(j,female)]=(synth(role,say,voice,lang,speed,scale==1.),voice,speed,say)
        for mask in masks_for(lines):
            chunks=[]
            records=[]
            n=0
            # Identical switch noises across cast variants of the same event.
            rng=np.random.default_rng(813901+i)
            for j,(role,text,ja) in enumerate(lines):
                if j:
                    handoff=(.27 if variant==0 else .37) if is_opening else REPLY_PAUSE.get(i,.22 if radio else .27)
                    chunks.append(gap(handoff))
                    n+=len(chunks[-1])
                kind=int(bool(mask&ROLE_BIT[role]))
                x,voice,speed,say=takes[(j,kind)]
                if radio:
                    chunks.extend([squelch(rng,.046+(.007*(i%3)),False),gap(.012)])
                    n+=len(chunks[-2])+len(chunks[-1])
                records.append(dict(role=role,text=text,ja=ja,voice=voice,female=bool(kind),speed=round(speed,4),start=n,end=n+len(x)))
                if say!=text:
                    records[-1]["say"]=say
                chunks.append(x)
                n+=len(x)
                last=j==len(lines)-1
                if radio and not (last and i in OPEN_ENDED):
                    chunks.extend([gap(.009),squelch(rng,.062+(.009*((i+j)%3)),True)])
                    n+=len(chunks[-2])+len(chunks[-1])
                elif radio:
                    chunks.append(gap(.02))  # the number piece brings the closing squelch
                    n+=len(chunks[-1])
            x=np.concatenate(chunks)
            assert .3<float(len(x))/RATE<9.8, (i,variant,mask,len(x)/RATE)
            stem=f"voice-{i}" if variant==0 else f"voice-{i}-v{variant}"
            stem+=suffix(crew)
            file=f"{stem}.wav" if mask==0 else f"{stem}-m{mask}.wav"
            write_wav(a.out/file,x)
            entry=dict(cue=i,mask=mask,file=file,radio=radio,frames=len(x),rate=RATE,lines=records)
            if variant:
                entry["variant"]=variant
            if scale!=1.:
                entry["speed"]=scale
            if crew:
                entry["crew"]=crew
            if i in COMBINE:
                entry["combine"]=True
            if i in OPEN_ENDED:
                entry["open"]=True
            manifest.append(entry)
            print(f"{i:2}/{variant}/{crew}/{mask} {len(x)/RATE:.2f}s {', '.join(v['voice'] for v in records)}",flush=True)

    def piece(file, role, say, text, ja, voice, lang, speed, seed, lead, entry):
        """A single line with its own squelch: a driver reply (both ends) or a number piece (closing only)."""
        rng=np.random.default_rng(seed)
        x=synth(role,say,voice,lang,speed)
        chunks=[]
        n=0
        if lead:
            chunks.extend([squelch(rng,.05,False),gap(.012)])
            n=len(chunks[0])+len(chunks[1])
        chunks.extend([x,gap(.009),squelch(rng,.068,True)])
        y=np.concatenate(chunks)
        write_wav(a.out/file,y)
        line=dict(role=role,text=text,ja=ja,voice=voice,female=entry["female"],speed=speed,start=n,end=n+len(x))
        if say!=text:
            line["say"]=say
        manifest.append(dict(entry,file=file,radio=True,frames=len(y),rate=RATE,lines=[line]))
        print(f"{file} {len(y)/RATE:.2f}s {voice}",flush=True)

    if a.steward_only:
        for i in range(STEWARD_FIRST, STRATEGY_FIRST):
            render(i, CUES[i])
            for variant, (take, scale) in enumerate(wordings(i), start=1):
                render(i, take, variant, scale)
        assert len(manifest)==30
        (a.out/"speech-manifest.json").write_text(json.dumps(manifest,ensure_ascii=False,indent=2),encoding="utf-8")
        return

    if a.ability_only:
        for i in range(ABILITY_FIRST, CALL_COUNT):
            render(i, CUES[i])
        assert len(manifest)==14
        (a.out/"speech-manifest.json").write_text(json.dumps(manifest,ensure_ascii=False,indent=2),encoding="utf-8")
        return

    if a.strategy_only:
        for i in range(STRATEGY_FIRST, ABILITY_FIRST):
            render(i, CUES[i])
        assert len(manifest)==8
        (a.out/"speech-manifest.json").write_text(json.dumps(manifest,ensure_ascii=False,indent=2),encoding="utf-8")
        return

    def cast(pieces, first=0):
        for slot,(name,say,text,ja) in enumerate(pieces, start=first):
            for female,(voice,lang) in enumerate(((VOICE[CAST][0],VOICE[CAST][1]),FEMALE_VOICE[CAST])):
                x=synth(CAST,say,voice,lang,CAST_SPEED)
                file=f"castnum-{name}-f.wav" if female else f"castnum-{name}.wav"
                write_wav(a.out/file,x)
                manifest.append(dict(cast_slot=slot,female=bool(female),file=file,radio=False,frames=len(x),rate=RATE,
                    lines=[dict(role=CAST,text=text,say=say,ja=ja,voice=voice,female=bool(female),speed=CAST_SPEED,start=0,end=len(x))]))
                print(f"{file} {len(x)/RATE:.2f}s {voice}",flush=True)

    if a.cast_overlay:
        # The bank as it is, byte for byte, plus the cast slots added after it was rendered.
        first=1+max(row.get("cast_slot",-1) for row in prior_bank)
        assert a.out.resolve()!=a.reuse.resolve()
        for row in prior_bank:
            shutil.copy2(a.reuse/row["file"], a.out/row["file"])
        cast(cast_pieces()[first:], first)
        assert len(prior_bank)+len(manifest) in (expected, expected-8), (len(prior_bank),len(manifest),expected)
        (a.out/"speech-manifest.json").write_text(json.dumps(prior_bank+manifest,ensure_ascii=False,indent=2),encoding="utf-8")
        return

    if a.opening_overlay:
        for i, lines in enumerate(CUES[OPENING_FIRST:OPENING_FIRST+len(OPENING_DECK)],start=OPENING_FIRST):
            render(i,lines)
            for variant,(take,scale) in enumerate(wordings(i),start=1):
                render(i,take,variant,scale)
        assert len(manifest)==64 and len(prior_bank)+len(manifest)==expected
        (a.out/"speech-manifest.json").write_text(json.dumps(prior_bank+manifest,ensure_ascii=False,indent=2),encoding="utf-8")
        return

    # Base cues first (crew 0), so the 80 clips of the older layout come out in their old order.
    for i, lines in enumerate(CUES[:31]):
        render(i, lines)
    assert len(manifest)==BASE_CLIPS
    for i, lines in enumerate(CUES):
        if i in UNVOICED:
            continue
        for crew in crews_for(lines):
            if i>=31 or crew:
                render(i, lines, 0, 1., crew)
            for v,(variant,scale) in enumerate(wordings(i), start=1):
                render(i, variant, v, scale, crew)
    for number in range(1,25):
        text=f"Car {NUMBER_WORDS[number-1]},"
        ja=f"{number}号車、"
        for female,(voice,lang) in enumerate(((VOICE[CAST][0],VOICE[CAST][1]),FEMALE_VOICE[CAST])):
            x=synth(CAST,text,voice,lang,CALLOUT_SPEED)
            file=f"calloutnum-{number}.wav" if not female else f"calloutnum-{number}-f.wav"
            write_wav(a.out/file,x)
            manifest.append(dict(callout_number=number,female=bool(female),file=file,radio=False,frames=len(x),rate=RATE,
                lines=[dict(role=CAST,text=text,ja=ja,voice=voice,female=bool(female),speed=CALLOUT_SPEED,start=0,end=len(x))]))
            print(f"calloutnum {number:2}/{female} {len(x)/RATE:.2f}s {voice}",flush=True)
    for pool,(last,last_ja) in enumerate(POOL, start=1):
        text=f"{last}."
        ja=f"{last_ja}。"
        for female,(voice,lang) in enumerate(((VOICE[CAST][0],VOICE[CAST][1]),FEMALE_VOICE[CAST])):
            x=synth(CAST,text,voice,lang,CALLOUT_SPEED)
            file=f"calloutsur-{pool}.wav" if not female else f"calloutsur-{pool}-f.wav"
            write_wav(a.out/file,x)
            manifest.append(dict(callout_surname=pool,female=bool(female),file=file,radio=False,frames=len(x),rate=RATE,
                lines=[dict(role=CAST,text=text,ja=ja,voice=voice,female=bool(female),speed=CALLOUT_SPEED,start=0,end=len(x))]))
            print(f"calloutsur {pool:2}/{female} {len(x)/RATE:.2f}s {voice}",flush=True)
    for i, replies in sorted(REPLIES.items()):
        for r,(text,ja) in enumerate(replies, start=1):
            for crew in range(len(CREWS)):
                for female in (0,1):
                    voice,lang=voice_of(DRIVER,female,crew)
                    file=f"reply-{i}-{r}{suffix(crew)}{'-f' if female else ''}.wav"
                    piece(file,DRIVER,text,text,ja,voice,lang,VOICE[DRIVER][2],913771+i*7+r,True,
                          dict(reply=r,cue=i,crew=crew,female=bool(female)))
    for slot,(name,say,text,ja) in enumerate(number_pieces()):
        for crew in range(len(CREWS)):
            for female in (0,1):
                voice,lang=voice_of(ENG,female,crew)
                file=f"num-{name}{suffix(crew)}{'-f' if female else ''}.wav"
                piece(file,ENG,say,text,ja,voice,lang,NUMBER_SPEED,977003+slot,False,
                      dict(number=name,slot=slot,crew=crew,female=bool(female)))
    cast(cast_pieces())
    for file,role,en,ja,fields,longest,female in bio_parts():
        voice,lang=((VOICE[role][0],VOICE[role][1]) if not female else FEMALE_VOICE[role])
        speed=CAST_SPEED if role==CAST else VOICE[role][2]
        x=synth(role,en,voice,lang,speed)
        assert len(x)/RATE<=longest,(file,en,len(x)/RATE,longest)
        write_wav(a.out/file,x)
        manifest.append(dict(fields,female=bool(female),file=file,radio=False,frames=len(x),rate=RATE,
            lines=[dict(role=role,text=en,ja=ja,voice=voice,female=bool(female),speed=speed,start=0,end=len(x))]))
        print(f"{file} {len(x)/RATE:.2f}s {voice}",flush=True)
    assert len(manifest)==expected, (len(manifest),expected)
    (a.out/"speech-manifest.json").write_text(json.dumps(manifest,ensure_ascii=False,indent=2),encoding="utf-8")

if __name__=="__main__":
    main()
