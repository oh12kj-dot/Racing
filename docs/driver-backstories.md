# Driver backstories（ドライバー経歴の実況）— design contract

Opus, 2026-12-18。ユーザー要求（決定済み）: 各 AI ドライバーに**架空の**経歴を持たせ、中継の実況・解説がそれを語る（解説する）。
前提: `docs/commentary-common-gaps.md`（item 9 = 背景情報 cue 120-122）と `docs/screen-match.md` の規則は、ここで変えない限りすべて有効。
変更しない: `crates/**`（特に凍結の `sim-vehicle` / `sim-driver`）、`RaceDirector*`、`RaceRoster.h` の抽選。実況はシミュレーションへ一切戻らない（FRaceAudio は表示層のみ）。

推奨: Sonnet `medium`。音声バンクの永続形式（manifest・ファイル族）を増やすため、実装・自動検証後に **1回の bounded Opus audit 必須**。

---

## 0. 事実確認（設計の根拠）

- ドライバーは `RaceRoster::Build(seed)` が 64 人の POOL から 24 人を抽選。**pool index が人物の同一性**。国籍は pool 固定、チームは car 固定（毎レース別の人物が座る）、名（given name）は座る car で男女が変わる（`DriverVoiceFemale`）。→ 経歴は **pool index だけ**から決め、**性別・名・チーム・car 番号に触れない**。
- 能力値（`DriverModel` の aggression / consistency / tyre_management など）は `sim-session` 内で seed ごとに jitter・並べ替え（`seeded_field`）され car に付く。FFI（`SimCarStatus`）・記録・UE 側のどこにも出ていない（UE ソースに該当フィールドなし）。しかも能力は pool の人物ではなく「その seed の car」に付くので、同じ人物でもレースごとに性格が変わる。
  → **走りの特徴（攻撃的・タイヤに優しい等）を経歴として語らない。** 解説は経歴そのものの意味づけに限定し、今日の走り・能力順位・結果を主張しない。能力値の公開は本契約の範囲外（§7 Q1）。
- 既存の機構: 背景情報 `DispatchBackground`（on-air の主 car、green+60 s 以降、1 car 1 回、1 レース 4 回まで、quiet fill 扱い）、cast slot（presenter のみの部品 `castnum-*`）、`PlayComposed`/`FParts`、`Compose`（部品ごとの字幕行を連結）、screen-match の gate（0.4 s 定着）と lock（最長 8 s）、`ResetBroadcastHistory`（seek で履歴リセット）。
- 音声は事前生成（Kokoro → 放送音声は Chatterbox で再録）。`render_broadcast_intonation.py` は放送 entry の `delivery_of` で `entry["cue"]` を参照するため、新ファイル族には分岐追加が必要。take キャッシュ（`<out>/_takes`、文面ハッシュ）で既存行は再生成しない。

---

## 1. データモデル（決定的）

### 1.1 人物ごとの選択肢（pool 固定、レースに依存しない）

`n` = 国の index（`NATIONS` 順: JPN0 USA1 DEU2 FRA3 ITA4 ESP5 NOR6 SWE7 DNK8 FIN9 NLD10 POL11 POR12 KOR13 IND14 IRL15）、
`r` = その国の中での順位（pool 順に 0..3）。

```
val(n, r, k, j, bit) = 2*((r + k*n + j*(n>>2)) % 4) + ((n>>bit) & 1)      // 0..7
home   = val(n, r, 2, 2, 3)
start  = val(n, r, 0, 0, 0)
result = val(n, r, 1, 0, 2)
quirk  = val(n, r, 0, 1, 1)
```

性質（実測で確認済み、`check()` で assert）: 同じ国の 4 人は各カテゴリで全員異なる／各選択肢は 64 人中ちょうど 8 人／(start, result, quirk) の組は 64 人全員で異なる／`start==1`（16歳開始）と `result==0`（15歳でカート王座）の矛盾組は生じない。

全 64 人の符号（pool 1 始まり: home start result quirk）:
`1:0000 2:2222 3:4444 4:4120 5:6342 6:0564 7:2706 8:0041 9:2263 10:4405 11:6627 12:4161 13:6303 14:0525 15:2747 16:4012 17:6234 18:0456 19:2670 20:0132 21:2354 22:4576 23:6710 24:4053 25:6275 26:0417 27:0173 28:2315 29:4537 30:1004 31:3226 32:5440 33:5124 34:7346 35:1560 36:1045 37:3267 38:5401 39:5165 40:7307 41:1521 42:5016 43:7230 44:1452 45:1136 46:3350 47:5572 48:5057 49:7271 50:1413 51:1177 52:3311 53:5533 54:6666 55:2631 56:6751 57:7662 58:3702 59:7623 60:3743 61:3674 62:7714 63:3635 64:7755`
（実装はこの表を持たず式で計算する。表は回帰テストの期待値として `driver_bios.py` の check に入れる。）

### 1.2 話（story kind）は 3 種、各レースで 1 人 1 種

| kind | 内容 | presenter 英文テンプレート | 日本語テンプレート | 解説の鍵 |
|---|---|---|---|---|
| 0 origin | 出身地＋始めたきっかけ | `{Last} grew up {HOME}, and started racing {START}.` | `{LastJa}選手は{HOME_JA}育ち。{START_JA}` | start |
| 1 career | 架空の過去の戦績 | `{Last} {RESULT}` | `{LastJa}選手は{RESULT_JA}` | result |
| 2 person | レース外の人物像 | `Away from racing, {Last} {QUIRK}` | `レース以外では、{LastJa}選手は{QUIRK_JA}` | quirk |

レースごとの kind（pool は 0 始まり、race seed = `VoiceSeed`）:
```
Z = (Seed ^ 0x42494F5F4B494E44) + (Pool0+1) * 0x9E3779B97F4A7C15   // "BIO_KIND", mod 2^64
Z = (Z ^ (Z>>30)) * 0xBF58476D1CE4E5B9;  Z = (Z ^ (Z>>27)) * 0x94D049BB133111EB;  Z ^= Z>>31
Kind = Z % 3
```
テストベクタ（pool 1 始まり → kind）: seed 1812594824: 1→2, 4→1, 8→2, 16→0, 24→0, 36→0, 45→2, 51→0。seed 1: 1→0, 4→2, 8→2, 16→0, 24→1, 36→0, 45→0, 51→1。
C++（`DriverBios.h`）と Python（`driver_bios.py`）の両方に同じベクタの自己検査を置く。

### 1.3 選択肢の表（英文 / 日本語字幕）

HOME（`grew up ___`）: 0 `in a harbour town` 港町 / 1 `in the capital` 首都 / 2 `on a family farm` 農家 / 3 `in an industrial city` 工業都市 / 4 `in a lakeside town` 湖畔の町 / 5 `in a university town` 大学町 / 6 `in a quiet suburb` 静かな郊外 / 7 `in a country town` 地方の小さな町

START（`started racing ___`）:
0 `in karts at seven` 「7歳でカートからレースを始めました。」/ 1 `late, at sixteen` 「16歳と遅めにレースを始めました。」/ 2 `online, on a simulator` 「オンラインのシミュレーターからレースを始めました。」/ 3 `on rental karts` 「レンタルカートからレースを始めました。」/ 4 `in motocross` 「モトクロスからレースを始めました。」/ 5 `at a karting club` 「カートクラブでレースを始めました。」/ 6 `in school karting` 「学校のカート教室でレースを始めました。」/ 7 `in hill climbs` 「ヒルクライムでレースを始めました。」

RESULT:
0 `won a national karting title at fifteen.` 「15歳で国内カート選手権のタイトルを獲得しています。」/ 1 `was runner-up in a junior single-seater series.` 「ジュニアのフォーミュラシリーズでランキング2位になりました。」/ 2 `spent three seasons in endurance racing.` 「耐久レースで3シーズンを戦いました。」/ 3 `came to circuit racing from rallying.` 「ラリーからサーキットに転向しました。」/ 4 `won a scholarship shootout as a teenager.` 「10代でスカラシップ選考会を勝ち抜きました。」/ 5 `has won races in a national touring car series.` 「国内ツーリングカーシリーズで優勝経験があります。」/ 6 `worked as a test and development driver.` 「テスト兼開発ドライバーを務めていました。」/ 7 `won a regional title in a borrowed car.` 「借りた車で地方選手権のタイトルを取りました。」

QUIRK:
0 `is a keen road cyclist.` 熱心なロードサイクリストです。/ 1 `studies mathematics part time.` 仕事と並行して数学を学んでいます。/ 2 `coaches young karters.` 若いカートドライバーを指導しています。/ 3 `keeps a notebook on every circuit.` サーキットごとにノートをつけています。/ 4 `plays drums in a band.` バンドでドラムを叩いています。/ 5 `was a competitive swimmer.` 競泳の選手でした。/ 6 `restores old motorbikes.` 古いオートバイをレストアしています。/ 7 `speaks four languages.` 4か国語を話します。

### 1.4 解説（analyst）— 選択肢ごとに 2 wording、全ドライバーで共有

START_NOTES:
- 0 w1 `Seven is young, even for this sport.` 「この競技でも7歳はかなり早いスタートです。」 w2 `Years of racing before most people learn to drive.` 「普通の人が運転を覚える前から、何年もレースをしてきました。」
- 1 w1 `A late start. Catching up takes real work.` 「遅いスタートです。追いつくには相当な努力が要ります。」 w2 `Sixteen is late. Plenty would have given up on the idea.` 「16歳は遅いほうです。多くの人なら諦めていたでしょう。」
- 2 w1 `More come that way now. A real car is about feel.` 「最近はこの道も増えました。実車では体で感じる部分が大きいです。」 w2 `A simulator teaches the tracks. A real car adds the forces.` 「シミュレーターでコースは覚えられます。実車ではそこに体にかかる力が加わります。」
- 3 w1 `Nothing handed over there. Every session was paid for.` 「恵まれたスタートではありません。走るたびに自分で払っていました。」 w2 `Rental karts are identical. Only the driver makes the difference.` 「レンタルカートは性能が同じ。差をつけるのはドライバーだけです。」
- 4 w1 `Bikes teach you to feel grip through the seat.` 「バイクではシートからグリップを感じ取ることを覚えます。」 w2 `Quite a few have made that switch from two wheels.` 「二輪から転向したドライバーは少なくありません。」
- 5 w1 `Club racing at weekends, with the family in the paddock.` 「週末はクラブレース、パドックには家族の姿。」 w2 `That's how many start. A club, a kart, many weekends.` 「多くの人がそうして始めます。クラブとカート、そしてたくさんの週末です。」
- 6 w1 `Schemes like that open the sport to new families.` 「こうした取り組みが、新しい家庭にこの競技への道を開きます。」 w2 `Not every driver comes from a racing family.` 「すべてのドライバーがレース一家の出身というわけではありません。」
- 7 w1 `Hill climbs are one run against the clock. No second chances.` 「ヒルクライムは時計との1本勝負。やり直しはききません。」 w2 `Road cars on a hill. A very honest place to learn.` 「市販車で山を駆け上がる。ごまかしのきかない修業の場です。」

RESULT_NOTES:
- 0 w1 `A national karting title gets you noticed.` 「国内カートのタイトルは注目を集めます。」 w2 `Karting titles are hard won. The grids are huge.` 「カートのタイトルは簡単ではありません。参加台数が多いですから。」
- 1 w1 `Second over a full season is a strong record.` 「1シーズンを通しての2位は立派な成績です。」 w2 `Single-seaters reward a precise, tidy lap.` 「フォーミュラカーでは、正確できれいな周回が報われます。」
- 2 w1 `Endurance means sharing a car with other drivers.` 「耐久レースでは、ほかのドライバーと1台の車を共有します。」 w2 `Long stints, often at night. A different kind of racing.` 「夜間も含む長いスティント。別の種類のレースです。」
- 3 w1 `On a rally stage the grip changes all the time.` 「ラリーのステージでは、グリップが絶えず変わります。」 w2 `On a circuit, at least the corners come round again.` 「サーキットなら、少なくとも同じコーナーがまた来ます。」
- 4 w1 `Shootouts are tough. A few laps, and one place on offer.` 「選考会は厳しいものです。数周の走りで、枠は一つだけ。」 w2 `That's how many young drivers find a way in.` 「多くの若手がそうやってチャンスをつかみます。」
- 5 w1 `Touring cars race close, door to door, every lap.` 「ツーリングカーは毎周ドアを並べる接近戦です。」 w2 `Heavy cars and short races. Good practice for starts.` 「重い車に短いレース。スタートを磨くには良い場です。」
- 6 w1 `Test work means thousands of laps, and a lot of feedback.` 「テストでは何千周も走り、多くのフィードバックを返します。」 w2 `Not much glory in that job, but plenty of mileage.` 「華やかさはありませんが、走行距離は膨大です。」
- 7 w1 `In a borrowed car, there's little time to adapt.` 「借り物の車では、慣れる時間がほとんどありません。」 w2 `Doing a lot with very little. That's a useful habit.` 「少ない条件で多くを成し遂げる。役に立つ習慣です。」

QUIRK_NOTES:
- 0 w1 `Lots of drivers ride for fitness. Cockpits get very hot.` 「体力づくりに自転車に乗るドライバーは多いです。コックピットはとても暑いですから。」 w2 `Hours on the bike. The fitness side is often underrated.` 「自転車で何時間も。体力面は見過ごされがちです。」
- 1 w1 `Data is a big part of the job now.` 「今はデータが仕事の大きな部分を占めます。」 w2 `Handy in the debrief, when the numbers come out.` 「走行後の振り返りで数字が出てくるときに役立ちます。」
- 2 w1 `Teaching makes you put what you do into words.` 「人に教えるには、自分のしていることを言葉にする必要があります。」 w2 `Giving something back. The grassroots need that.` 「恩返しですね。草の根には欠かせません。」
- 3 w1 `Old school, but it works. Lines, kerbs, grip, all written down.` 「昔ながらですが効果的。ライン、縁石、グリップを全部書き留めます。」 w2 `The small details add up over a season.` 「細かな積み重ねが、シーズンを通して効いてきます。」
- 4 w1 `Rhythm matters in a car too. Same timing, lap after lap.` 「車でもリズムは大事です。毎周同じタイミングで。」 w2 `A good way to switch off between race weekends.` 「レースの合間に気持ちを切り替えるには良さそうです。」
- 5 w1 `Swimmers know about early mornings and hard training.` 「水泳選手は早朝の厳しい練習をよく知っています。」 w2 `Breathing and calm under load. Useful in a race car.` 「負荷の中での呼吸と落ち着き。レースカーでも役立ちます。」
- 6 w1 `Hands-on with machines. That helps in set-up talks.` 「機械いじりが好き。セッティングの話し合いで役立ちます。」 w2 `A patient hobby. Weeks of work on one bike.` 「根気のいる趣味です。1台に何週間もかけます。」
- 7 w1 `Useful in a paddock this international.` 「これだけ国際的なパドックでは役立ちます。」 w2 `Handy when every weekend is in another country.` 「毎週末違う国にいるなら便利です。」

### 1.5 文面規則（`driver_bios.check()` で assert）

- `BANNED`（render_race_speech.py）に含まれる語を部分一致で含まない（例: "engineering" は "engine" を含むので不可）。`BANNED_ALLOWED` の例外は適用しない。
- 代名詞禁止: 英文 `\b(he|she|him|her|his|hers|himself|herself)\b`、日本語「彼」「彼女」。人物は姓（字幕は「◯◯選手」）で呼ぶ。名・性別・チーム・car 番号・順位・今日のレース内容に触れない。
- 実在の人物・チーム・シリーズ名・大会名・地名（都市名）を出さない。年号を出さない（年齢は可）。
- 語数: presenter 行 ≤ 15 語（姓を含む）、analyst 行 ≤ 11 語、lead ≤ 4 語。すべての行に空でない `ja`。

---

## 2. 行の在庫と件数

### 2.1 新 cue: `CastBio` = **123**（`ECall::Count` = 124、`CALL_COUNT` = 124）
presenter のみ（Roles=1、masks 0/1）、4 take（base + `VARIANTS` 3）。導入の一言で、経歴部品の前に流れる:
- base `A bit of background.` 「少し経歴を紹介しましょう。」
- v1 `Some history here.` 「ここで少しプロフィールを。」
- v2 `A quick story now.` 「ちょっとしたエピソードを。」
- v3 `Now, some background.` 「では、少し経歴を。」

### 2.2 新ファイル族（cue を持たない部品、`castnum-*` と同じ扱い）

| 族 | ファイル名 | 役割・声 | manifest フィールド | 件数 |
|---|---|---|---|---|
| presenter 経歴 | `bio-<pool1..64>-<kind0..2>(-f).wav` | CAST（男 / `-f` 女） | `bio_pool`(1..64), `bio_kind`, `bio_option`, `female` | 64×3×2 = **384** |
| analyst 解説 | `bioa-<kind0..2>-<option0..7>-<w1..2>(-f).wav` | ANALYST（男 / `-f` 女） | `bio_note_kind`, `bio_note_option`, `bio_note_wording`, `female` | 3×8×2×2 = **96** |

共通: `radio: false`, `frames`, `rate: 48000`, `lines: [{role, text, ja, voice, female, speed, start, end}]`（1 行）。
フィールド名は既存の `cue`/`slot`/`cast_slot`/`callout_*`/`reply`/`mask` と衝突させない。旧ゲームは `cue` を持たない未知 entry として読み飛ばす。
速度: presenter `CAST_SPEED`(1.04)、analyst `VOICE[ANALYST]` の既定。

### 2.3 総数
新規 **488**（384 + 96 + CastBio 8）。**バンク総数 2292 → 2780**。

### 2.4 長さ上限（Kokoro 時点で render が assert、Chatterbox 再録も同じ絶対上限）
lead ≤ 1.2 s、presenter 経歴 ≤ 5.0 s、analyst 解説 ≤ 4.0 s。ゲーム側の安全弁: 読み込み時に presenter > 5.4 s / analyst > 4.4 s の部品は捨てる（`voice_extra` に `bio_long=` で数える）。

### 2.5 作例（8 人、完成形）

| pool / 人物 | 符号 | kind | lead → presenter → analyst（英） | 字幕（日） |
|---|---|---|---|---|
| 1 Tanaka (JPN) | 0000 | 0 | A bit of background. / Tanaka grew up in a harbour town, and started racing in karts at seven. / Seven is young, even for this sport. | 少し経歴を紹介しましょう。／タナカ選手は港町育ち。7歳でカートからレースを始めました。／この競技でも7歳はかなり早いスタートです。 |
| 4 Smith (USA) | 4120 | 1 | Some history here. / Smith spent three seasons in endurance racing. / Endurance means sharing a car with other drivers. | ここで少しプロフィールを。／スミス選手は耐久レースで3シーズンを戦いました。／耐久レースでは、ほかのドライバーと1台の車を共有します。 |
| 2 Suzuki (JPN) | 2222 | 2 | A quick story now. / Away from racing, Suzuki coaches young karters. / Teaching makes you put what you do into words. | ちょっとしたエピソードを。／レース以外では、スズキ選手は若いカートドライバーを指導しています。／人に教えるには、自分のしていることを言葉にする必要があります。 |
| 10 Weber (DEU) | 4405 | 1 | Now, some background. / Weber won a national karting title at fifteen. / Karting titles are hard won. The grids are huge. | では、少し経歴を。／ヴェーバー選手は15歳で国内カート選手権のタイトルを獲得しています。／カートのタイトルは簡単ではありません。参加台数が多いですから。 |
| 21 Rodriguez (ESP) | 2354 | 0 | A bit of background. / Rodriguez grew up on a family farm, and started racing on rental karts. / Nothing handed over there. Every session was paid for. | 少し経歴を紹介しましょう。／ロドリゲス選手は農家育ち。レンタルカートからレースを始めました。／恵まれたスタートではありません。走るたびに自分で払っていました。 |
| 56 Larsson (SWE) | 6751 | 2 | Some history here. / Away from racing, Larsson studies mathematics part time. / Handy in the debrief, when the numbers come out. | ここで少しプロフィールを。／レース以外では、ラーション選手は仕事と並行して数学を学んでいます。／走行後の振り返りで数字が出てくるときに役立ちます。 |
| 62 Choi (KOR) | 7714 | 1 | A quick story now. / Choi was runner-up in a junior single-seater series. / Second over a full season is a strong record. | ちょっとしたエピソードを。／チェ選手はジュニアのフォーミュラシリーズでランキング2位になりました。／1シーズンを通しての2位は立派な成績です。 |
| 63 Sharma (IND) | 3635 | 0 | Now, some background. / Sharma grew up in an industrial city, and started racing in school karting. / Not every driver comes from a racing family. | では、少し経歴を。／シャルマ選手は工業都市育ち。学校のカート教室でレースを始めました。／すべてのドライバーがレース一家の出身というわけではありません。 |

（kind は説明用に選んだもの。実レースの kind は §1.2 の式で決まる。字幕では先頭行に既存のタグ「#N 姓｜」「N号車 カナ｜」が付く。）

---

## 3. 放送での発火（`DispatchBio`）

### 3.1 位置
`DispatchQuiet` の item 9（`DispatchBackground`）の位置を「人物の話」枠にする:
`if(SinceGreen>=60 s && (bLastWhoBio ? (DispatchBackground||DispatchBio) : (DispatchBio||DispatchBackground))) return;`
（背景情報と経歴を交互に優先。初期値 `bLastWhoBio=true` ＝背景情報が先。）DispatchQuiet の既存前提（Busy でない、pending pass/incident/fastest/pit なし、urgent want なし、前の clip 終了から 12 s、phase 別 fill 間隔）はそのまま効く。

### 3.2 条件（すべて満たすとき 1 回試す）
1. `RaceRoster::Enabled()`、`HasCue(CastBio, BroadcastMask)`、対象 car の presenter 部品が読み込み済み。
2. `RacePhase == Middle`（Early = 1 周目、Closing = 残り 2 周以内は不可）、green から 90 s 以上、`!bFinishHeard`。
3. 1 レースの上限 `BioCap = RaceLaps<=5 ? 3 : 4`、`BioCount < BioCap`。
4. 対象は `OnAir.Car`（主 car）のみ。`BioSaid` に未登録（**1 レース 1 人 1 回**）。走行中かつ `pit_phase==SIM_PIT_RACING`。
5. 間隔: 前の経歴から 90 s 以上。背景情報・経歴のどちらかから 45 s 以上（`LastWhoAt`）。同じ car の背景情報・経歴から 120 s 以上（`WhoSaidAt[car]`）。
6. 事故直後でない: `LastIncidentAt`、`LastKind[CastContact]`、`LastKind[CastYellow]` から 30 s 以上、`IncidentSpokenAt[car]` から 60 s 以上。`PendingContact` / `PendingYellow` / `PendingStop` / `PendingRadio` が空。
7. 接戦中でない: `OnAir.Car2` が有効で、2 台が隣接順位・両方走行中・`GapFact` < 1.0 s のときは不可（その場面は battle 系 fill の担当）。
8. 解説 wording: `w = 1 + (SpeechHash(Frame, 409+Car, VoiceSeed) & 1)`。その (kind, option, w) がこのレースで使用済みなら他方、両方使用済みなら今回は不可（false を返し、他の fill へ）。

### 3.3 再生と後処理
- `FParts{ BioCar=Car, BioWording=w, bNoCallout=true }` で `PlayComposed(ECall::CastBio, 1, Frame, Car, Parts)`。priority 1（他の quiet fill と同じ）。`NamesCar(CastBio)=true` なので screen-match の gate（0.4 s 定着）と lock がそのまま効く。cue 番号 ≥ CastContact なので clip を切らない（既存規則）。
- 構成: `[lead（CastBio の take）] +0.12 s [presenter 経歴] +0.35 s [analyst 解説]`。合計 > 10.0 s なら lead を省く（trace `lead=0`）。
- `bNoCallout`: 番号・姓の callout 部品を付けず、字幕タグ（`SpeechTagEn/Ja`、先頭行のみ）を出す。presenter 行の中で姓を言うので、成功時に `BroadcastLastName[Car]=Frame`（`BroadcastLastFull` は更新しない）。
- 成功時: `BioSaid|=bit`、`++BioCount`、`LastBioAt=LastFillAt=LastWhoAt=WhoSaidAt[Car]=Frame`、`bLastWhoBio=true`（背景情報の成功時は false、`LastWhoAt`/`WhoSaidAt` も更新）、解説使用ビットを立てる、trace:
  `voice_bio tick=%lld car=%d pool=%d kind=%d option=%d wording=%d lead=%d seed=%llu`
- 失敗時: `LastDropReason==1`（部品欠落）なら `BioSaid` に立てて以後試さない（`BioCount` は増やさない）。それ以外は次フレーム以降に再試行。
- `ResetBroadcastHistory`（seek 等）で `BioSaid / BioCount / LastBioAt / LastWhoAt / WhoSaidAt / BioNoteUsed / bLastWhoBio` を初期化（背景情報と同じ扱い。backfill はしない）。

### 3.4 cue 120-122 との関係
背景情報（国籍・チーム・グリッド）は従来どおり 1 レース 4 回まで、1 car 1 回。経歴とは別枠で、§3.1 の交互優先と §3.2-5 の間隔で同じ car に連続しない。「人物の話」の合計は最大 4+4 = 8 回だが、Middle 限定・90 s 間隔・fill 間隔により実際は 8 周レースで経歴 2-4 回程度を見込む（予測、未検証）。

---

## 4. 読み込み・字幕・互換性

- `LoadExtraSpeech`（`RaceRoster::SetSeed` は `RaceAudio.Init` より前に呼ばれていることを確認済み）: roster 有効時、24 台それぞれ `Pool0=PoolIndexOf(car)`, `Kind=BioKind(VoiceSeed,Pool0)`, `Option=BioOption(Pool0,Kind)` を記録し、`bio-<Pool0+1>-<Kind>` を presenter の性別（`BroadcastMask&1`）だけ読む（24 本）。その 24 台が必要とする (kind, option) の解説を両 wording、analyst の性別（`BroadcastMask&2`）だけ読む（最大 48 本）。すべて optional（無ければ空）。`voice_extra` に `bio=<presenter>/<analyst> bio_long=<n>` を追加し、`bytes=` に含める。見込み約 25 MB 増（上限 32 MB）。
- `LoadSubtitleTimings`: `bio_pool` / `bio_note_kind` の分岐を `cast_slot` 分岐の後、`cue` 判定の前に追加。読み込んだ部品と (pool, kind, female) / (kind, option, wording, female) が一致する entry だけに行を付け、既存の `Frames` 一致検査を通す。
- 旧バンク（voice-123 と bio 族なし）: `HasCue(CastBio)` が偽で `DispatchBio` は即 false。旧ゲーム＋新バンク: CallCount=123 なので voice-123 は読まず、bio entry は `cue` なしで読み飛ばす。
- 字幕: 各部品が自分の 1 行（英・日）を持ち、`Compose` がそのまま連結。先頭行（lead、lead 省略時は presenter 行）に car タグ。

---

## 5. 変更ファイルと Sonnet タスク（この順で）

1. **新規 `tools/ue_build/driver_bios.py`**（NumPy 不要）: `NATION_ORDER`、`HOME/START/RESULT/QUIRK`（en, ja）、`START_NOTES/RESULT_NOTES/QUIRK_NOTES`（8×2×(en, ja)）、`LEADS`、`val()`、`options(pool0, pool_nation)`、`bio_kind(seed, pool0)`、`presenter_line(pool0, kind, last, last_ja)`、`note_line(kind, option, w)`、`check(banned, pool, pool_nation)`（§1.1 の性質と 64 人の符号表、§1.2 テストベクタ、§1.5 文面規則）。
2. **`render_race_speech.py`**: `POOL_NATION`（64 コード、POOL と同順）を追加し `check_roster` で RaceRoster.h と一致を assert。`LIVELY` に `("CastBio", [...4 takes...])`、`CALL_COUNT == 124`。`clip_count()` に `+ 2*3*len(POOL) + 2*3*8*2`（`--count` = **2780**）。cast slot の後に bio / bioa を描画（男女とも、§2.2 の manifest、§2.4 の長さ assert、`say` は不要）。`check_tables()` から `driver_bios.check(BANNED, POOL, POOL_NATION)`。`--reuse` で既存 take を再利用できること。
3. **`render_broadcast_intonation.py`**: `delivery_of` で `bio_pool`/`bio_note_kind` entry は `"calm"`。bio 族は Chatterbox take が §2.4 の絶対上限を超えたら不合格扱い（Kokoro を残し report に記録）。
4. **新規 `ue/Source/RaceSpectator/DriverBios.h`**: `NationIndex(code)`（`CastNationCodes` と同順）、`RankInNation(pool0)`、`Val()`、`Option(pool0, kind)`、`Kind(seed, pool0)`、`SelfTest()`（§1.2 ベクタと §2.5 の符号 8 人分。`LoadVoiceCast` で 1 回呼び、失敗時は `ensureMsgf` して bio を無効化）。
5. **`RaceAudio.h`**: `ECall::CastBio`（`CastStartedFrom` の後、`Count` の前）。`FParts` に `BioCar=INDEX_NONE, BioWording=0, bNoCallout=false`。メンバ: `FCastClip BioPresenter[24]`, `BioNote[3*8*2]`, `int8 BioKindOf[24], BioOptionOf[24]`, `uint32 BioSaid`, `int32 BioCount`, `int64 LastBioAt, LastWhoAt, WhoSaidAt[24]`, `uint64 BioNoteUsed`, `bool bLastWhoBio`、`bool DispatchBio(int64,const FSimFrame&,uint32 RaceLaps)`。
6. **`RaceAudio.cpp`**: `CueTable` に `{1,false,-1}`、`NamesCar` に CastBio、`LoadExtraSpeech` / `LoadSubtitleTimings`（§4）、`PlaySpeech`（bio 部品の欠落は `bMissingPart`、§3.3 の構成と 10 s 規則、`bNoCallout` でタグ経路）、`DispatchBio`（§3.2）と `DispatchQuiet` の順序（§3.1）、`DispatchBackground` 成功時の `LastWhoAt/WhoSaidAt/bLastWhoBio`、`ResetBroadcastHistory`、`voice_bio` trace。
7. **`check_voice_semantics.py`**: `read()` に `voice_bio`。`NAMED_CUES`・`QUIET_FILLS` に CastBio、`MATCH_CLASSES` に `"bio": ("CastBio",)`。`broadcast_metrics` に `bios`。`validate_broadcast` に §6 の B1-B8。`--self-test` に各規則の受理・拒否例。kind/option の再計算は `driver_bios` を import。
8. **`package_app.ps1`**: 正規表現に `|bio-\d+-[0-2](?:-f)?|bioa-[0-2]-[0-7]-[12](?:-f)?`、許容数に `2780`（コメント「2780 = 2292 plus driver backstories (docs/driver-backstories.md)」）。**`distribution.py`** の許容数とメッセージに 2780。`test_distribution.py` に該当があれば追随。**`README-speech.md`** に節を追加。
9. **バンク生成**: `render_race_speech.py --count` = 2780 → Kokoro を `--reuse C:\AI\tools\kokoro\bank-2292` で `C:\AI\tools\kokoro\bank-2780` へ。`C:\AI\tools\chatterbox\bank-2292-cb\_takes` を新出力先へコピーしてから `render_broadcast_intonation.py --bank ...\bank-2780 --out C:\AI\tools\chatterbox\bank-2780-cb`（新規 488 行だけ生成される）。`build/race-speech-generated` に反映。
10. **検証**（§6）→ 結果をこの文書末尾に追記 → Opus audit 依頼（evidence package: diff、本書、trace 指標、render report）。

---

## 6. 受け入れ基準と検証

**静的・生成**
- A1 `--count` = 2780、生成 manifest = 2780 entry、全 entry に英日字幕、ファイル名が package 正規表現に一致、package・distribution 検査が通る。
- A2 `driver_bios.check()` 合格（§1.1 性質、64 人符号表、テストベクタ、BANNED・代名詞・語数・空 ja なし）。C++ `SelfTest()` 合格（ログで確認）。
- A3 Kokoro 長さ上限（§2.4）すべて合格。Chatterbox report の bio 族 fallback 件数を記録（Kokoro が残るのは許容、件数を報告）。生成時間を記録（見込み: Kokoro 数分、Chatterbox 新規 488 行で約 20-30 分、RTX 4060 Ti。60 分超なら報告）。
- A4 `cargo test --release` 全合格（crate は変更しないが規則どおり実行）。Editor / Shipping ビルド成功。

**trace（seeds 1812594824, 1, 2, 3 × 5 周・8 周 = 8 レース、各 1 回通し、`dir_hitch` 0）** — `check_voice_semantics.py --broadcast`:
- B1 同じ car・同じ pool の `voice_bio` は 1 レース 1 回まで（24 台のどの人物も最大 1 回）。
- B2 CastBio の `voice_cast` と同 tick の `voice_bio` がちょうど 1 対 1。`option` / `kind` が `driver_bios` の再計算（`seed`, `pool`）と一致。
- B3 CastBio は on-air の主 car（`car == air_car`）。screen-match の bio クラスと全体の一致率がともに 90% 以上。
- B4 phase == 1（Middle）、green から 90 s 以上、旗の前。件数 ≤ `RaceLaps<=5 ? 3 : 4`。
- B5 経歴同士 90 s 以上。同じ car の背景情報（120-122）と経歴は 120 s 以上。背景情報・経歴のどれとも 45 s 以上。
- B6 事故系（incident cue、CastContact、CastYellow）の発話から 30 s 以上。clip を切らない（既存検査）。quiet fill 間隔（既存検査に含める）。
- B7 (kind, option, wording) の解説がレース内で重複しない。
- B8 既存の全不変条件（I1-I12、common gaps の検査）が 8 レースすべてで合格。
- 指標（報告、合否は次の 2 つ）: 8 周レースは各 1 回以上の経歴、8 レース合計 8 回以上。最長沈黙は各レース 24 s 以下（前回 15.3-22.8 s）。1 レースの発話数・composed clip 長（最大 10.0 s 以内）も記録。
- 決定性: seed 1812594824・8 周を 2 回走らせ `voice_bio` 行が完全一致（`dir_hitch` 0 の run に限る）。
- 互換: 2292 バンクで起動して 1 レース流し、CastBio が出ず他は従来どおり（`voice_extra bio=0/0`）。

**記録しないもの**: 人の耳での確認は自動化できない。未実施なら未実施と報告する。

---

## 7. リスクと未解決

- R1 lock（最長 8 s）より clip（最大 10 s）が長い。lock 中の 8 s は映り続けるので coverage ≥ 0.8 は保たれる計算だが、後半の解説中にカットされうる（解説は car を名指ししないので許容）。bio クラスの一致率が 90% 未満なら、次の修正は Opus が決める（lock 延長は incident 遅延とのトレードオフがあるため即採用しない）。
- R2 解説 48 行は 8 人ずつ共有。複数レースを見ると同じ解説を別人で聞く。B7 でレース内重複は防ぐ。
- R3 Kokoro / Chatterbox の固有名詞の読み（De Jong, Wisniewski, Jarvinen 等）。callout と同じ読みになる想定。Chatterbox の文字起こし判定で落ちた行は Kokoro に戻る（件数を報告）。
- R4 日本語「イ選手」（Lee）など、カナ表記は RaceRoster の `LastJa` に従う（変更しない）。
- R5 Middle phase がない 2-3 周レースでは経歴は出ない（仕様）。
- Q1（範囲外）: 能力値を FFI で公開し、解説を「今日の走り」に結びつけるか。sim-session / sim-ffi の契約変更で、能力は人物ではなく car・seed に付くため経歴との整合も要設計。ユーザーが望む場合に別契約とする。
- Q2（範囲外）: 日本語音声。

---

**判定: APPROVED WITH NOTES**（notes: R1 の lock 長と clip 長の差、走りの特徴は使えないため解説は経歴の意味づけに限定、耳での確認は自動化不可）

主要数値: cue `CastBio`=123（Count 124）／新規 488 clip（presenter 経歴 384 + analyst 解説 96 + lead 8）／**バンク総数 2780**／1 レース経歴 ≤ 3（5 周以下）・≤ 4（6 周以上）、1 人 1 回、Middle phase のみ、間隔 90 s／合成 clip ≤ 10.0 s／追加メモリ ≤ 32 MB／Chatterbox 新規 488 行（約 20-30 分見込み）。

## 実装結果（2026-12-18）

- バンク 2780（Kokoro 2780 クリップ、Chatterbox 再音声化 1494/1496 通過）。フォールバックは 2 行: 女声「Ireland.」と女声リード「Now, some background.」（ASR 不一致で Kokoro 版を採用）。
- 実測（Shipping、`-NullRHI`、8 レース: seed 1812594824/1/2/3 × 8 周、1812594824/1/2 × 5 周、＋1812594824×8 周の再実行）:
  - 経歴の発話: 2,1,2,1 (8周)、1,1,1 (5周)、再実行 2 → 計 11 回（基準 ≥8 合格、8 周レースすべて ≥1 合格）。
  - `check_voice_semantics.py --broadcast`: 8 レースとも invariants OK（B1–B8）。最長無音 12.5–23.1 s（基準 ≤24 s 合格）。
  - 画面一致: 全体 342/354 = 96.6%、bio クラス 8/8。レース単独の最低は 89.8%（seed 1812594824×8周、pass 6/8 の1件差。bio クラスは 2/2）。
  - 決定性: seed 1812594824×8 周の 2 回で `voice_bio` 行が完全一致。
- 初回測定（bio 先頭ではなく background 先頭の交代順）では 8 レースで計 6 回（基準 ≥8 不合格）。診断カウンタで、quiet fill の枠がレースあたり 5〜7 回しかなく、最初の枠が background に使われていたことを確認。交代の初期値を bio 先頭に変更して解消（診断コードは削除済み）。
- 耳での確認（音質・抑揚）は未実施。
