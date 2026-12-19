"""Lines of docs/commentary-phase456.md section 5 (cues 124-145 and cast slots 210-232).

Each wording is (english, japanese). The presenter's lines are CAST, the analyst's ANALYST (set by render_race_speech).
No personal pronouns; no claims about the race in progress except where the contract allows (the game only plays a line
when the recording backs it).
"""
from __future__ import annotations

# 124: "<callout> <sentence> <side slot> <place slot>". A sentence that ends with a comma leads into the slots.
PASS_WHERE = [
    ("That's a clean pass,", "きれいに抜きました、"),
    ("Takes the place,", "順位を奪いました、"),
    ("Makes the move stick,", "抜いて決めました、"),
    ("Gets the move done,", "パスを決めました、"),
]

# 125-127: the analyst's reason, after a pass. Only said when the evidence is in the trace.
WHY_BRAKE = [
    ("Braked later into the corner. That's what made the difference.", "ブレーキングを遅らせたのが決め手です。"),
    ("The later braking point gave them the place.", "遅いブレーキングポイントが順位を分けました。"),
    ("Out-braked into the corner. That's where this one was won.", "ブレーキングで上回りました。勝負はここで決まりました。"),
]
WHY_EXIT = [
    ("A better exit from the corner, and that carried them past.", "コーナーの立ち上がりが良く、そのまま前に出ました。"),
    ("The stronger drive out of the turn made the pass.", "立ち上がりの加速が抜く力になりました。"),
    ("They got the better run out of the corner.", "コーナー出口でより良い加速を得ました。"),
]
WHY_TOW = [
    ("Used the tow down the straight.", "ストレートでスリップストリームを使いました。"),
    ("Pulled out of the slipstream and went by.", "スリップから出て前に出ました。"),
    ("A good tow, and the speed to use it.", "いいスリップストリームで、速度も十分でした。"),
]

# 128-132: a word about the corner on screen. General, no claim about the race in progress.
CORNER_HAIRPIN = [
    ("The hairpin is where places are won and lost. Everything is about the entry.", "ヘアピンは順位が動く場所。すべては進入で決まります。"),
    ("The slowest corner on the lap. A big stop, then a patient exit.", "1周で最も遅いコーナー。しっかり止まって、丁寧に立ち上がります。"),
    ("Turn in too early here and the exit is gone.", "ここは曲がり始めが早すぎると、出口で失速します。"),
    ("The hairpin turns the whole circuit around. A real overtaking place.", "ヘアピンでコースは折り返します。追い抜きの本命ポイントです。"),
]
CORNER_ESSES = [
    ("The esses ask for quick direction changes. A slip in the first turn costs the second.", "切り返しの連続。最初のコーナーが次を左右します。"),
    ("Rhythm is everything through the esses.", "S字はリズムがすべてです。"),
    ("Hard to pass through the esses. The place is usually settled before or after.", "S字の中での追い抜きは難しく、勝負はその前後になります。"),
    ("Two linked corners here, and the exit of the second matters most.", "つながった2つのコーナー。大事なのは2つ目の出口です。"),
]
CORNER_FAST = [
    ("A fast corner. Confidence matters more than anything here.", "高速コーナー。ここでは度胸がものを言います。"),
    ("Hardly any slowing here, so the line has to be exact.", "ほとんど減速しないので、ラインの正確さが求められます。"),
    ("The speed through here carries onto the next straight.", "ここでの速度が次のストレートまで続きます。"),
    ("Smooth hands in a fast corner like this.", "こうした高速コーナーでは滑らかな操作が大切です。"),
]
CORNER_MEDIUM = [
    ("A medium-speed corner. Get the entry right and the exit follows.", "中速コーナー。進入が決まれば出口もついてきます。"),
    ("Not the hardest corner, but the exit sets up what comes next.", "難しいコーナーではありませんが、出口が次の区間を決めます。"),
    ("A corner that rewards a clean line.", "きれいなラインが報われるコーナーです。"),
    ("The drive out of here counts for a lot.", "ここからの立ち上がりが大きく効きます。"),
]
CORNER_STRAIGHT = [
    ("A long run here. The tow can decide a lot on this stretch.", "長い直線。スリップストリームが大きく効く区間です。"),
    ("Down the straight, and the next corner is where the places change.", "ストレートの先のコーナーで順位が動きます。"),
    ("Top speed here, and the cars close up behind each other.", "最高速の区間で、前後の差が詰まります。"),
    ("The longest stretch of the lap. Everyone is waiting for the corner.", "1周で最も長い直線。誰もが次のコーナーを待っています。"),
]

# 133, 134: the pass tally ("... have come" + a Turn slot) and the reminder of a pass made earlier on the same corner.
PASS_TALLY = [
    ("Most of the passes so far have come", "ここまでの追い抜きの多くは"),
    ("The most passes in this race have come", "このレースで一番追い抜きが多いのは"),
]
RECALL_PASS = [
    ("Made a pass around here earlier.", "さっきもこのあたりで抜いていました。"),
    ("This is where that earlier move was made.", "先ほどの追い抜きはここでした。"),
    ("Remember the pass around here a little while ago.", "少し前にこのあたりで抜いたのを思い出します。"),
]

# 135, 136: the gap, with a time slot after the line.
GAP_DOWN = [
    ("Closing now, the gap is", "差が詰まってきました、"),
    ("The gap is coming down,", "差が縮まっています、"),
    ("Getting closer, the gap is", "近づいています、差は"),
]
GAP_UP = [
    ("Pulling away now, the gap is", "引き離しています、差は"),
    ("The gap is growing,", "差が広がっています、"),
    ("Edging clear, the gap is", "少しずつ離れて、差は"),
]

# 137-139: general talk. No claim about this race, no names.
TALK_CRAFT = [
    ("Getting the car turned early and the power down early is the whole game.", "早く向きを変えて、早くパワーをかける。それがすべてです。"),
    ("Smooth inputs keep the car settled. Fast drivers look slow.", "滑らかな操作が車を安定させます。速い人ほど静かに見えます。"),
    ("Every lap is a series of small decisions at over a hundred miles an hour.", "1周は、時速160キロ以上での小さな判断の連続です。"),
    ("The line through a corner is a compromise between entry and exit.", "コーナーのラインは、進入と出口の折り合いです。"),
    ("Racing close is hard on the car behind. The air is never clean.", "接近戦は後ろの車に厳しい。空気がきれいに当たりません。"),
    ("Patience pays. The best passes are the ones set up laps earlier.", "辛抱が実ります。最高の追い抜きは、何周も前から準備されています。"),
    ("A good start is worth a lot, but the race is long.", "スタートは大事ですが、レースは長い。"),
]
TALK_TYRES = [
    ("Looking after the tyres early pays back later in the race.", "序盤にタイヤをいたわると、後半に効いてきます。"),
    ("Tyres only work well in a narrow window of temperature.", "タイヤは狭い温度の範囲でだけ本領を発揮します。"),
    ("Sliding costs grip, and grip costs time.", "滑らせるとグリップを失い、グリップを失うとタイムを失います。"),
    ("A careful drive in the early laps can decide how the end of the race looks.", "序盤の慎重な走りが、終盤の展開を左右します。"),
    ("Pushing too hard too soon, and the tyres will remember it.", "早くから攻めすぎると、タイヤがその代償を払います。"),
    ("The tyres are the only thing connecting the car to the road.", "タイヤだけが車と路面をつないでいます。"),
    ("Nothing is more important than getting the tyres to work.", "タイヤを機能させることほど大事なことはありません。"),
]
TALK_TRACK = [
    ("A long main straight, then a banked sweeper, esses and a tight hairpin. A circuit with real variety.", "長いメインストレート、バンクのある高速区間、S字、そして鋭いヘアピン。変化に富んだコースです。"),
    ("About twenty metres of height change around this circuit. The cars feel every one of them.", "コースの高低差はおよそ20メートル。車はそのすべてを感じ取ります。"),
    ("The main straight is the place to follow closely and look for the tow.", "メインストレートは、後ろに付いてスリップを狙う場所です。"),
    ("The hairpin at the far end is the big overtaking opportunity.", "コースの端にあるヘアピンが、追い抜きの最大のチャンスです。"),
    ("The banked section keeps the speed high before the esses.", "バンクのある区間は、S字の手前で速度を保ちます。"),
    ("From the hairpin, a long run back to the start line.", "ヘアピンを抜けると、スタートラインまで長い道のりです。"),
    ("A circuit that asks for both bravery and patience.", "度胸と辛抱の両方を求められるコースです。"),
]

# 140-145: the analyst over a replay. No names; the reason only when the evidence is in the trace.
REPLAY_BRAKE = [
    ("There it is. The later braking point decides it.", "ここです。遅いブレーキングが決め手です。"),
    ("Watch the braking. That's where the place is taken.", "ブレーキングに注目。順位を奪ったのはここです。"),
    ("Later on the brakes, and the move is made.", "ブレーキを遅らせて、パスが決まりました。"),
]
REPLAY_EXIT = [
    ("Look at the exit. The better drive out of the corner does it.", "立ち上がりに注目。出口の加速で決まりました。"),
    ("A strong exit, and they're alongside.", "強い立ち上がりで、並びました。"),
    ("The run out of the corner makes the pass.", "コーナー出口の加速が追い抜きを生みました。"),
]
REPLAY_TOW = [
    ("Tucked in behind, and the tow does the rest.", "後ろに付き、スリップストリームが仕上げました。"),
    ("Out of the slipstream and past.", "スリップから出て、前に出ました。"),
    ("The tow brings them alongside down the straight.", "ストレートでスリップが並ぶ力になりました。"),
]
REPLAY_INSIDE = [
    ("The inside line is the way through here.", "ここはインから行きました。"),
    ("Takes the inside, and holds it.", "インを取って、守り切りました。"),
    ("Down the inside, and the place is taken.", "インから、順位を奪いました。"),
]
REPLAY_OUTSIDE = [
    ("Around the outside, and it works.", "アウトから行って、決まりました。"),
    ("The long way around, and it holds.", "外側を回って、守りました。"),
    ("Takes the outside line and makes it count.", "アウトのラインで、効かせました。"),
]
REPLAY_PLAIN = [
    ("And there's the move. Worth another look.", "これが追い抜きの場面。もう一度見てみましょう。"),
    ("A good move, and it's done.", "いい動きで、決まりました。"),
    ("That's the pass, from another angle.", "別の角度から見た追い抜きです。"),
    ("Clean and decisive.", "きれいで、迷いのない動きです。"),
    ("And through they go.", "そして前に出ました。"),
    ("The place changes hands.", "順位が入れ替わりました。"),
    ("That's how the pass was made.", "追い抜きはこうして決まりました。"),
]

# Cast slots 210-232 (docs/commentary-phase456.md 5): (name, said, caption, caption_ja). Numbers as words.
WORDS = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"]


def slots():
    out = []
    for n in range(1, 11):
        out.append((f"ti{n}", f"into Turn {WORDS[n]}.", f"into T{n}.", f"T{n}の進入で。"))
    for n in range(1, 11):
        out.append((f"to{n}", f"out of Turn {WORDS[n]}.", f"out of T{n}.", f"T{n}の立ち上がりで。"))
    out.append(("sin", "on the inside,", "on the inside,", "インから、"))
    out.append(("sout", "around the outside,", "around the outside,", "アウトから、"))
    out.append(("sst", "down the straight.", "down the straight.", "ストレートで。"))
    return out
