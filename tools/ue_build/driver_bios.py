"""Fictional driver backstories (docs/driver-backstories.md). Pure Python, no NumPy.

A backstory depends only on the driver's pool index (RaceRoster.h POOL), never on the seat, team, gender or car number,
so every line can be pre-rendered. The C++ mirror is ue/Source/RaceSpectator/DriverBios.h; both carry the same
self-test vectors.
"""
from __future__ import annotations
import re

NATION_ORDER = ["JPN", "USA", "DEU", "FRA", "ITA", "ESP", "NOR", "SWE", "DNK", "FIN", "NLD", "POL", "POR", "KOR", "IND", "IRL"]
MASK64 = (1 << 64) - 1
KINDS = 3
OPTIONS = 8

# (english, japanese). HOME completes "grew up ___"; START completes "started racing ___".
HOME = [("in a harbour town", "港町"), ("in the capital", "首都"), ("on a family farm", "農家"),
        ("in an industrial city", "工業都市"), ("in a lakeside town", "湖畔の町"), ("in a university town", "大学町"),
        ("in a quiet suburb", "静かな郊外"), ("in a country town", "地方の小さな町")]
START = [("in karts at seven", "7歳でカートからレースを始めました。"),
         ("late, at sixteen", "16歳と遅めにレースを始めました。"),
         ("online, on a simulator", "オンラインのシミュレーターからレースを始めました。"),
         ("on rental karts", "レンタルカートからレースを始めました。"),
         ("in motocross", "モトクロスからレースを始めました。"),
         ("at a karting club", "カートクラブでレースを始めました。"),
         ("in school karting", "学校のカート教室でレースを始めました。"),
         ("in hill climbs", "ヒルクライムでレースを始めました。")]
RESULT = [("won a national karting title at fifteen.", "15歳で国内カート選手権のタイトルを獲得しています。"),
          ("was runner-up in a junior single-seater series.", "ジュニアのフォーミュラシリーズでランキング2位になりました。"),
          ("spent three seasons in endurance racing.", "耐久レースで3シーズンを戦いました。"),
          ("came to circuit racing from rallying.", "ラリーからサーキットに転向しました。"),
          ("won a scholarship shootout as a teenager.", "10代でスカラシップ選考会を勝ち抜きました。"),
          ("has won races in a national touring car series.", "国内ツーリングカーシリーズで優勝経験があります。"),
          ("worked as a test and development driver.", "テスト兼開発ドライバーを務めていました。"),
          ("won a regional title in a borrowed car.", "借りた車で地方選手権のタイトルを取りました。")]
QUIRK = [("is a keen road cyclist.", "熱心なロードサイクリストです。"),
         ("studies mathematics part time.", "仕事と並行して数学を学んでいます。"),
         ("coaches young karters.", "若いカートドライバーを指導しています。"),
         ("keeps a notebook on every circuit.", "サーキットごとにノートをつけています。"),
         ("plays drums in a band.", "バンドでドラムを叩いています。"),
         ("was a competitive swimmer.", "競泳の選手でした。"),
         ("restores old motorbikes.", "古いオートバイをレストアしています。"),
         ("speaks four languages.", "4か国語を話します。")]

# The analyst's word on the fact: two wordings per option, shared by every driver with that option.
START_NOTES = [
    [("Seven is young, even for this sport.", "この競技でも7歳はかなり早いスタートです。"),
     ("Years of racing before most people learn to drive.", "普通の人が運転を覚える前から、何年もレースをしてきました。")],
    [("A late start. Catching up takes real work.", "遅いスタートです。追いつくには相当な努力が要ります。"),
     ("Sixteen is late. Plenty would have given up on the idea.", "16歳は遅いほうです。多くの人なら諦めていたでしょう。")],
    [("More come that way now. A real car is about feel.", "最近はこの道も増えました。実車では体で感じる部分が大きいです。"),
     ("A simulator teaches the tracks. A real car adds the forces.", "シミュレーターでコースは覚えられます。実車ではそこに体にかかる力が加わります。")],
    [("Nothing handed over there. Every session was paid for.", "恵まれたスタートではありません。走るたびに自分で払っていました。"),
     ("Rental karts are identical. Only the driver makes the difference.", "レンタルカートは性能が同じ。差をつけるのはドライバーだけです。")],
    [("Bikes teach you to feel grip through the seat.", "バイクではシートからグリップを感じ取ることを覚えます。"),
     ("Quite a few have made that switch from two wheels.", "二輪から転向したドライバーは少なくありません。")],
    [("Club racing at weekends, with the family in the paddock.", "週末はクラブレース、パドックには家族の姿。"),
     ("That's how many start. A club, a kart, many weekends.", "多くの人がそうして始めます。クラブとカート、そしてたくさんの週末です。")],
    [("Schemes like that open the sport to new families.", "こうした取り組みが、新しい家庭にこの競技への道を開きます。"),
     ("Not every driver comes from a racing family.", "すべてのドライバーがレース一家の出身というわけではありません。")],
    [("Hill climbs are one run against the clock. No second chances.", "ヒルクライムは時計との1本勝負。やり直しはききません。"),
     ("Road cars on a hill. A very honest place to learn.", "市販車で山を駆け上がる。ごまかしのきかない修業の場です。")],
]
RESULT_NOTES = [
    [("A national karting title gets you noticed.", "国内カートのタイトルは注目を集めます。"),
     ("Karting titles are hard won. The grids are huge.", "カートのタイトルは簡単ではありません。参加台数が多いですから。")],
    [("Second over a full season is a strong record.", "1シーズンを通しての2位は立派な成績です。"),
     ("Single-seaters reward a precise, tidy lap.", "フォーミュラカーでは、正確できれいな周回が報われます。")],
    [("Endurance means sharing a car with other drivers.", "耐久レースでは、ほかのドライバーと1台の車を共有します。"),
     ("Long stints, often at night. A different kind of racing.", "夜間も含む長いスティント。別の種類のレースです。")],
    [("On a rally stage the grip changes all the time.", "ラリーのステージでは、グリップが絶えず変わります。"),
     ("On a circuit, at least the corners come round again.", "サーキットなら、少なくとも同じコーナーがまた来ます。")],
    [("Shootouts are tough. A few laps, and one place on offer.", "選考会は厳しいものです。数周の走りで、枠は一つだけ。"),
     ("That's how many young drivers find a way in.", "多くの若手がそうやってチャンスをつかみます。")],
    [("Touring cars race close, door to door, every lap.", "ツーリングカーは毎周ドアを並べる接近戦です。"),
     ("Heavy cars and short races. Good practice for starts.", "重い車に短いレース。スタートを磨くには良い場です。")],
    [("Test work means thousands of laps, and a lot of feedback.", "テストでは何千周も走り、多くのフィードバックを返します。"),
     ("Not much glory in that job, but plenty of mileage.", "華やかさはありませんが、走行距離は膨大です。")],
    [("In a borrowed car, there's little time to adapt.", "借り物の車では、慣れる時間がほとんどありません。"),
     ("Doing a lot with very little. That's a useful habit.", "少ない条件で多くを成し遂げる。役に立つ習慣です。")],
]
QUIRK_NOTES = [
    [("Lots of drivers ride for fitness. Cockpits get very hot.", "体力づくりに自転車に乗るドライバーは多いです。コックピットはとても暑いですから。"),
     ("Hours on the bike. The fitness side is often underrated.", "自転車で何時間も。体力面は見過ごされがちです。")],
    [("Data is a big part of the job now.", "今はデータが仕事の大きな部分を占めます。"),
     ("Handy in the debrief, when the numbers come out.", "走行後の振り返りで数字が出てくるときに役立ちます。")],
    [("Teaching makes you put what you do into words.", "人に教えるには、自分のしていることを言葉にする必要があります。"),
     ("Giving something back. The grassroots need that.", "恩返しですね。草の根には欠かせません。")],
    [("Old school, but it works. Lines, kerbs, grip, all written down.", "昔ながらですが効果的。ライン、縁石、グリップを全部書き留めます。"),
     ("The small details add up over a season.", "細かな積み重ねが、シーズンを通して効いてきます。")],
    [("Rhythm matters in a car too. Same timing, lap after lap.", "車でもリズムは大事です。毎周同じタイミングで。"),
     ("A good way to switch off between race weekends.", "レースの合間に気持ちを切り替えるには良さそうです。")],
    [("Swimmers know about early mornings and hard training.", "水泳選手は早朝の厳しい練習をよく知っています。"),
     ("Breathing and calm under load. Useful in a race car.", "負荷の中での呼吸と落ち着き。レースカーでも役立ちます。")],
    [("Hands-on with machines. That helps in set-up talks.", "機械いじりが好き。セッティングの話し合いで役立ちます。"),
     ("A patient hobby. Weeks of work on one bike.", "根気のいる趣味です。1台に何週間もかけます。")],
    [("Useful in a paddock this international.", "これだけ国際的なパドックでは役立ちます。"),
     ("Handy when every weekend is in another country.", "毎週末違う国にいるなら便利です。")],
]
NOTES = [START_NOTES, RESULT_NOTES, QUIRK_NOTES]  # indexed by kind: 0 origin, 1 career, 2 person
LEADS = [("A bit of background.", "少し経歴を紹介しましょう。"), ("Some history here.", "ここで少しプロフィールを。"),
         ("A quick story now.", "ちょっとしたエピソードを。"), ("Now, some background.", "では、少し経歴を。")]

# Length limits (seconds), docs/driver-backstories.md 2.4.
MAX_LEAD_S, MAX_PRESENTER_S, MAX_ANALYST_S = 1.2, 5.0, 4.0


def pool_ranks(pool_nation: list[str]) -> list[tuple[int, int]]:
    """(nation index, rank within the nation in pool order) for each pool entry."""
    seen: dict[str, int] = {}
    out = []
    for code in pool_nation:
        r = seen.get(code, 0)
        seen[code] = r + 1
        out.append((NATION_ORDER.index(code), r))
    return out


def val(n: int, r: int, k: int, j: int, bit: int) -> int:
    return 2 * ((r + k * n + j * (n >> 2)) % 4) + ((n >> bit) & 1)


def options(n: int, r: int) -> tuple[int, int, int, int]:
    """(home, start, result, quirk) for the driver of nation index n, rank r."""
    return val(n, r, 2, 2, 3), val(n, r, 0, 0, 0), val(n, r, 1, 0, 2), val(n, r, 0, 1, 1)


def option_for(n: int, r: int, kind: int) -> int:
    home, start, result, quirk = options(n, r)
    return (start, result, quirk)[kind]


def bio_kind(seed: int, pool0: int) -> int:
    z = ((seed ^ 0x42494F5F4B494E44) + (pool0 + 1) * 0x9E3779B97F4A7C15) & MASK64
    z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & MASK64
    z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & MASK64
    z ^= z >> 31
    return z % KINDS


def presenter_line(n: int, r: int, kind: int, last: str, last_ja: str) -> tuple[str, str]:
    home, start, result, quirk = options(n, r)
    if kind == 0:
        return (f"{last} grew up {HOME[home][0]}, and started racing {START[start][0]}.",
                f"{last_ja}選手は{HOME[home][1]}育ち。{START[start][1]}")
    if kind == 1:
        return f"{last} {RESULT[result][0]}", f"{last_ja}選手は{RESULT[result][1]}"
    return f"Away from racing, {last} {QUIRK[quirk][0]}", f"レース以外では、{last_ja}選手は{QUIRK[quirk][1]}"


def note_line(kind: int, option: int, wording: int) -> tuple[str, str]:
    """wording is 1 or 2."""
    return NOTES[kind][option][wording - 1]


# Expected codes for pool entries 1..64 (home start result quirk), a regression table for the formula above.
CODES = ("0000 2222 4444 4120 6342 0564 2706 0041 2263 4405 6627 4161 6303 0525 2747 4012 6234 0456 2670 0132 "
         "2354 4576 6710 4053 6275 0417 0173 2315 4537 1004 3226 5440 5124 7346 1560 1045 3267 5401 5165 7307 "
         "1521 5016 7230 1452 1136 3350 5572 5057 7271 1413 1177 3311 5533 6666 2631 6751 7662 3702 7623 3743 "
         "3674 7714 3635 7755").split()
# kind vectors: (seed, {pool 1-based: kind})
KIND_VECTORS = [(1812594824, {1: 2, 4: 1, 8: 2, 16: 0, 24: 0, 36: 0, 45: 2, 51: 0}),
                (1, {1: 0, 4: 2, 8: 2, 16: 0, 24: 1, 36: 0, 45: 0, 51: 1})]
PRONOUNS = re.compile(r"\b(he|she|him|her|his|hers|himself|herself)\b", re.I)


def words(text: str) -> int:
    return len(text.replace("-", " ").split())


def check(banned, pool, pool_nation) -> None:
    """pool = [(surname, katakana)], pool_nation = nation code per pool entry, both in RaceRoster.h order."""
    assert len(pool) == len(pool_nation) == 64
    ranks = pool_ranks(pool_nation)
    codes = ["".join(map(str, options(n, r))) for n, r in ranks]
    assert codes == list(CODES), [(i + 1, a, b) for i, (a, b) in enumerate(zip(codes, CODES)) if a != b]
    for n in range(16):
        members = [r_ for n_, r_ in ranks if n_ == n]
        assert sorted(members) == [0, 1, 2, 3], (n, members)
        for c in range(4):
            assert len({options(n, r)[c] for r in range(4)}) == 4, (n, c)
    for c in range(4):
        counts = [0] * 8
        for n, r in ranks:
            counts[options(n, r)[c]] += 1
        assert counts == [8] * 8, (c, counts)
    assert len({options(n, r)[1:] for n, r in ranks}) == 64
    assert not [1 for n, r in ranks if options(n, r)[1] == 1 and options(n, r)[2] == 0]
    for seed, expected in KIND_VECTORS:
        for pool1, kind in expected.items():
            assert bio_kind(seed, pool1 - 1) == kind, (seed, pool1, bio_kind(seed, pool1 - 1), kind)
    texts = []
    for (last, last_ja), (n, r) in zip(pool, ranks):
        for kind in range(KINDS):
            en, ja = presenter_line(n, r, kind, last, last_ja)
            assert words(en) <= 15 and ja.strip(), (en, words(en))
            texts.append((en, ja))
    assert len(NOTES) == 3
    for table in NOTES:
        assert len(table) == OPTIONS
        for pair in table:
            assert len(pair) == 2
            for en, ja in pair:
                assert words(en) <= 11 and ja.strip(), (en, words(en))
                texts.append((en, ja))
    for en, ja in LEADS:
        assert words(en) <= 4 and ja.strip(), en
        texts.append((en, ja))
    for kind in range(KINDS):
        for en, ja in [h for h in (HOME if kind == 0 else [])] + [h for h in (START if kind == 0 else [])]:
            texts.append((en, ja))
    for en, ja in texts:
        low = en.lower()
        assert not [w for w in banned if w in low], (en, [w for w in banned if w in low])
        assert not PRONOUNS.search(en) and "彼" not in ja, (en, ja)
        assert not re.search(r"\b(1[89]|20)\d\d\b", en), en
    assert len(texts) > 200


if __name__ == "__main__":
    import sys
    from pathlib import Path
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import render_race_speech as r
    r.check_tables()
    print("driver_bios: OK")
