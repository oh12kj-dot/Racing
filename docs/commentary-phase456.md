# 実況 Phase 4・5・6（コーナー表と「なぜ」、話す量、リプレイ実況）— 設計契約

Opus、2026-12-18。元の計画: `target/commentary-sample/broadcast-parity-plan.md` の Phase 4・5・6。
前提の契約（`docs/broadcast-liveliness.md`、`docs/screen-match.md`、`docs/commentary-common-gaps.md`、
`docs/driver-backstories.md`）の規則は、ここで変えると書いたもの以外すべて有効。

## 0. 境界（変えないもの）
- `crates/**` は変えない。UE 側で既存の記録（`FSimFrame`: `Status[].s/t/speed_mps/laps/position`、`Pedals[].brake/throttle`）と
  `FTrackGeometry::Stations[].Curvature` を読むだけ。`RaceDirector*` も変えない。
- 音声は事前生成のみ（実行時合成なし、`docs/runtime-tts-verification.md`）。バンク変更は**1回**にまとめる（§4）。
- 決定性: 選択は記録・シード・フレームのハッシュだけで決まる。1x 以外は話さない。シーク・一時停止後に遡って話さない。
- 名前を言う文は、その車が画面に映っているときだけ（screen-match のゲートをそのまま使う）。
- 記録で裏付けられないことは言わない。「なぜ」は §2.3 の条件がすべてそろったときだけ。
- 座標: `+t` は左、曲率は左カーブが正（CLAUDE.md §6）。順位比較は `(laps, s)` の辞書順。

## 1. 現状（2026-12-17 の 8 レース、スクリプト実行）
発話率 35-43%、最長無音 12.5-23 s、8 周で約 66 発話、72% が名前の呼び出しで始まる。
コード上の事実（実装前に §6 S0 で計測して確認する）:
- 埋め草は「前の文が終わって 12 s」かつ段階別間隔 28/24/16 s（`DispatchQuiet`）。これが最長無音の下限を作っている。
- 優先度 2 以下の放送は前の発話の**開始**から 9 s のクールダウン（`PlaySpeech`）。
- リプレイ中は `bOnAir=false` で放送音声が止まる。さらに `Update` は映像時刻（巻き戻った時刻）を受け取るため、
  `I+SimFrameHz<LatestSpeechFrame` が成立して `ResetBroadcastHistory()` が走る見込み。そうなるとレースに1回の文
  （経歴、背景、質問、`BroadcastTakeUse`、`RecentBroadcastLines`、フル呼び出しの記録）がリプレイのたびに解除される。
  スクリプト実行ではインスタントリプレイが無効（`bInstantReplayEnabled`）なので、これまでの計測には出ていない。
- `FParts::Follow`（文の後の解説）は今は無線の差し込み（`bInsert`）専用。

## 2. Phase 4 — コーナー表と、追い抜きの場所・内外・理由

### 2.1 コーナー表（新規 `ue/Source/RaceSpectator/CornerTable.h/.cpp`、純粋関数、UE 依存は FTrackGeometry のみ）
アルゴリズム（パラメータは固定値。トラックごとの調整はしない）:
1. 曲率を s に沿って 40 m の箱型平均（周回を考慮）。
2. |κ| ≥ 1/250 m⁻¹ で区間開始、|κ| < 0.6/250 で終了（ヒステリシス）。同じ符号で 40 m 未満の隙間はつなぐ。
3. 向きの変化 `turn = ∫κ ds` が 25° 未満の区間は「キンク」とし、番号を振らず直線として扱う。
4. 頂点 `apex` = 区間内の |κ| 最大点。スタートラインからの apex の順に T1, T2… を振る（最大 10）。
5. 種類: `turn ≥ 150°` → Hairpin。逆向きの番号付き区間が 60 m 以内に続く2つ → 両方 Esses。
   最小半径 ≥ 100 m → Fast。それ以外 → Medium。
6. 区域: 進入 `[s0-150 m, apex]`、立ち上がり `(apex, s1+150 m]`。重なりは apex が近いほう（同距離なら番号が小さいほう）。
   どれにも入らない点は直線。

Aoyama Ring の参照表（frames.json の曲率から作成。S1 で上から見た図を描き、目で確認して `tools/ue_build/corner_reference.json` に確定）:

| T | s0-s1 [m] | 向き | turn | 最小R | 種類 |
|---|---|---|---|---|---|
| T1 | 0-240 | 左 | 105° | 124 m | Fast |
| T2 | 960-1140 | 左 | 45° | 142 m | Fast |
| T3 | 1440-1570 | 左 | 73° | 59 m | Medium |
| T4 | 1800-1950 | 左 | 87° | 55 m | Esses |
| T5 | 1980-2050 | 右 | 48° | 49 m | Esses |
| T6 | 3300-3365 | 左 | 170° | 18 m | Hairpin |
| T7 | 3540-3620 | 右 | 69° | 43 m | Medium |

キンク（番号なし）: s≈2340-2460（バンク付き、21°）、2820-2890（18°）、3960-4020（16°）。メインストレートは T7 出口から T1 まで。
コーナー名は T 番号だけ（架空の固有名は付けない。§8 注記1）。

トレース（`FRaceAudio::Init` で1回）: `voice_corner id=3 s0=1440.0 s1=1570.0 apex=1512.0 dir=1 turn_deg=73.2 min_r=59 kind=2`
（kind: 0 Fast, 1 Medium, 2 Hairpin, 3 Esses）。

### 2.2 追い抜きの証拠（`FPassEvidence`、記録から後ろ向きに最大 12 s 走査）
追い抜きの放送（pass 系）を出すときに、抜いた車 C と抜かれた車 O について計算する:
- `swap_tick`: C が O より `(laps, s)` で前に出た最後のフレーム。12 s 以内に見つからなければ証拠なし（場所も言わない）。
- `zone`: swap 時の C の s が入る区域（コーナー id と進入/立ち上がり、または直線）。
- `side`（コーナー区域のときだけ）: `d = (t_C - t_O) * sign(κ_corner)`。d ≥ 0.8 m → inside、d ≤ -0.8 m → outside、それ以外は none。
- `brake_C_s`, `brake_O_s`: その周の進入窓 `[s0-300 m, apex]` で `Pedals.brake ≥ 0.3` になった最初のフレームの s（各車）。
- `exit_dv`: 直前のコーナーの s1 を各車が通過したときの速度差 `v_C - v_O`（前後フレームで補間）。
- `tow_gap`: 直前のコーナーの s1 での時間差（O が通過してから C が通過するまで）。

### 2.3 「なぜ」の判定（上から順に最初に満たしたもの。どれも満たさなければ「なぜ」は言わない）
- **Brake（遅いブレーキ）**: zone が進入、両車の brake_s があり、`Delta(brake_O_s, brake_C_s) ≥ 8 m`（C のほうが奥）。
- **Exit（立ち上がり）**: zone が立ち上がり、または直線で直前コーナーの s1 から 400 m 以内。`exit_dv ≥ 1.5 m/s`。
- **Tow（スリップストリーム）**: zone が直線、`tow_gap ≤ 0.6 s`、`exit_dv < 1.5 m/s`、swap 前 2 s の両車 `throttle ≥ 0.95`、
  swap の 1 s 以上前に `|t_C - t_O| < 1.2 m`（真後ろにいた）。シミュレーターの空力ウェイク（既定で有効）が裏付け。
- 言わないこと: 相手のミス（BANNED の「mistake」に当たり、根拠も弱い）、ドライバーの意図、タイヤの状態。

トレース（pass 系の放送を試みるたび。話さなくても出す）:
`voice_where tick= car= opp= swap_tick= swap_s= corner= part= side= d_m= brake_c= brake_o= exit_dv= tow_gap= thr_ok= inline= why=`
（part: 0 直線, 1 進入, 2 立ち上がり。side: 0 none, 1 inside, 2 outside。why: 0 なし, 1 Brake, 2 Exit, 3 Tow。欠けた値は -1）。

### 2.4 話し方
- **CastPassWhere**（プレゼンター、名前付き、CastPass と同じ画面条件）: `[呼び出し] + 文 + [内外の札] + [場所の札]`。
  例 "Smith. Gets the job done, on the inside, into Turn three."。証拠があれば CastPass・CastPassFront・CastUpInto の代わりに使う。
  ホットな文（LeadChangeHot、CastPassFrontHot）と LeadChange は叫びを優先して置き換えない。
- **「なぜ」の後続**: CastWhyBrake / CastWhyExit / CastWhyTow（解説、名前なし）を、pass 系の文の後に 0.45 s あけて続ける。
  `FParts::Follow` を放送の合成文にも使えるようにする（今は無線差し込み専用）。ホットな文にも付けてよい。
- 札がないバンク・区域外のコーナー番号（T11 以上）では場所の札を省く。札が1つもなければ CastPassWhere は出さず元の文。

## 3. Phase 5 — 話す量（話題の在庫と予定表）

### 3.1 埋め草の発火条件（`DispatchQuiet` の入口を置き換える）
- 「前の文が終わってから」**4.5 s**（Early/Middle）、**3.5 s**（Closing）で埋め草を試す。12 s 条件と段階別の 28/24/16 s 間隔は廃止。
- 埋め草は 9 s クールダウン（前の発話開始から）の対象外。ただし前の文の終了から上の秒数は必ず空ける。
- 今の阻止条件（話し中、待っている追い抜き・事故・最速ラップ・ピット、急ぎの要求）はそのまま。
- グリーン後 30 s までは今どおり埋め草なし。チェッカー後は今どおりまとめ（wrap-up）のみ。

### 3.2 話題の在庫（優先順。同じ種類は 90 s 以上あける。同じ文は1レース1回。使い切ったら次の種類）
| 種類 | 条件（すべて記録・名簿・コーナー表から） | 名前 |
|---|---|---|
| 既存: バトルの質問・差、終盤の質問、首位との差、残り周回、最速ラップ、最大の上昇、経歴/背景、タイヤの質問、静かな一言 | 今の条件のまま（間隔規則だけ本表の 90 s に統一。残り周回と最速は今の規則も残す） | 今どおり |
| GapDown / GapUp（新） | 画面の2台が連続順位で、前回のライン通過時の差と比べて 0.3 s 以上縮んだ（差 < 2.0 s）/ 広がった（差 < 3.0 s）。札は今の差 | 後ろの車、2台とも画面 |
| RecallPass（新、「さっき」） | 画面の車が、60 s 以上前に自分が抜いた（`voice_where` を記録した）コーナーの進入区域にいる | その車 |
| PassTally（新） | グリーン後に記録した追い抜きで、場所が最も多いコーナーが1つに決まり、その数が 2 以上。1レース1回、3周目以降 | なし（場所の札） |
| CornerTalk（新、種類ごとに別の話題: Hairpin / Esses / Fast / Medium / Straight） | 発話開始時に画面の主車の s がそのコーナーの区域（直線はメインストレート）にある。オンボード・ピットのショットでは出さない | なし |
| TalkCraft / TalkTyres / TalkTrack（新、一般論） | いつでも。特定の車・今の状態を主張しない一般論だけ。TalkTrack は Aoyama Ring の説明（長い直線、バンク、S字、ヘアピン、20 m の高低差）の事実だけで、Aoyama のときだけ使う | なし |

### 3.3 譲る規則
- Phase 5 の埋め草として始まった文は「譲れる文」。pass 系・事故・接触の文が出せる状態になったら、その場で既存のフェード
  （≤150 ms）で切って譲る。新しい文は今の規則（画面条件など）を満たしていること。
- 譲れる文以外を切ってはいけない規則（validate_broadcast「new call cut a clip」）はそのまま。

### 3.4 トレース
- `voice_cast` に `yield=0/1`（譲れる文か）と `topic=<種類番号>` を追加。
- `voice_yield tick= cut_cue= by_cue= cut_after_s=`。
- `voice_topic tick= topic= corner= air_car= air_s=`（CornerTalk、RecallPass、PassTally の根拠）。
- `voice_silence start= end= busy= pass= incident= pit= urgent= cooldown= no_topic=`（6 s を超えた無音ごとに、その間に
  それぞれの阻止理由が成り立っていたフレーム数）。最長無音が基準を超えたときは、修正の前にこれで原因を割り当てる。

## 4. Phase 6 — リプレイに実況をつける

### 4.1 仕組み
- GameMode は毎フレーム `Update` の前に `RaceAudio.SetReplay(const FBroadcastReplay::FClip* Clip, double LiveSeconds, bool bRecap)` を渡す
  （リプレイでなければ nullptr）。`FBroadcastReplay` 自体は変えない。
- リプレイ中（Clip あり、bRecap=false、通常 TV）: 生中継の発話処理・要求・ロックは止める（今どおり）。
  巻き戻し判定は `LiveSeconds` で行い、**リプレイでは `ResetBroadcastHistory()` を呼ばない**。ミキサーのリセット（Discontinuity）は今どおり。
- リプレイの文は**解説だけ、名前なし**（画面条件を使わない。映像は2台を写す `AimInstantReplay`）。字幕は既存の「REPLAY」バナーと一緒に出る。
- 生中継に戻ったら今どおり再開。リプレイ中の出来事は遡って話さない。終了後のまとめ（RACE RECAP、bRecap=true）には付けない。

### 4.2 文の選び方（リプレイ開始の最初のフレームで1回決める）
- 証拠は §2.2 と同じ関数で、swap は `Clip.Pass.SwapT` のフレームを使う（自前で求めた swap との差もトレースに出す）。
- why=Brake → CastReplayBrake、Exit → CastReplayExit、Tow → CastReplayTow、why なしで side=inside → CastReplayInside、
  outside → CastReplayOutside、どれもなし → CastReplayPlain。
- 時刻（映像秒）: アンカー `A = SwapT`、文の長さ D。開始 `v0 = clamp(A + 0.8 - D, Start + 0.4, End - 0.2 - D)`。
  `End - 0.2 - D < Start + 0.4` なら同じ文の短い言い回し、次に CastReplayPlain の最短の言い回しを試し、だめなら話さない。
- 映像時刻が v0 に達したら再生。途中で生中継に戻されたら（`bImmediateLive` による中断）今のフェードで切る。

### 4.3 トレース
`voice_replay live_tick= start= end= swap= swap_own= car= opp= why= side= cue= wording= v0= v1= outcome=`
（outcome: 0 話した, 1 合う長さなし, 2 中断で切れた, 3 bank に文なし）。`voice_cast` には `replay=1`。
`voice_history_reset tick= reason=`（reason: 1 本当の巻き戻し, 2 リプレイ）— S0 で入れ、修正後は reason=2 が 0 になる。

## 5. バンク（1回だけ作り直す）
新しい cue は 124 番から末尾に追加（既存の番号は変えない）。`CALL_COUNT`・`ECall::Count` = **146**。古いバンクでは新しい文が欠けて
（drop reason 1）今までどおり話す。

| # | cue | 声 | 言い回し数 | 本数 |
|---|---|---|---|---|
| 124 | CastPassWhere | プレゼンター | 4 | 8 |
| 125-127 | CastWhyBrake / CastWhyExit / CastWhyTow | 解説 | 各3 | 18 |
| 128-132 | CastCornerHairpin / Esses / Fast / Medium / Straight | 解説 | 各4 | 40 |
| 133 | CastPassTally | プレゼンター | 2 | 4 |
| 134 | CastRecallPass | プレゼンター | 3 | 6 |
| 135-136 | CastGapDown / CastGapUp | プレゼンター | 各3 | 12 |
| 137-139 | CastTalkCraft / CastTalkTyres / CastTalkTrack | 解説 | 各7 | 42 |
| 140-144 | CastReplayBrake / Exit / Tow / Inside / Outside | 解説 | 各3 | 30 |
| 145 | CastReplayPlain | 解説 | 7 | 14 |

札（cast slot、210 番から追加、男女2本ずつ）: 210-219 "into Turn one." … "into Turn ten."、220-229 "out of Turn one." …、
230 "on the inside,"、231 "around the outside,"、232 "down the straight."。`CastSlotCount` = **233**（46 本）。

合計 **+220 本、バンク 3000 本**（`render_race_speech.py --count` = 3000 を正とする。数が合わなければ表を直してから描画）。
本数は「言い回し数 × 性別2」（1役の cue）。生成は既存の手順: Kokoro を `--reuse bank-2780` で `bank-3000` へ、Chatterbox の
`_takes` を写してから `render_broadcast_intonation.py`（新規 220 本だけ）、`master_broadcast.py`。

文の規則（`check_tables()` で検査）:
- BANNED は維持。"brake" は CastWhyBrake・CastReplayBrake だけで許可（`BANNED_ALLOWED`）。"braking" は元から該当しない。
- 新しい文に人称代名詞（he/she/his/her）を入れない。名前は札と呼び出しだけ。
- 長さ: Why・Replay は 4.5 s 以下（Replay は 5-8 s の映像に収めるため）、埋め草の話題は 3.5-7.0 s、札は 1.2 s 以下。
- CastTalk* は一般論だけ（「今」「この車」の状態を言わない）。TalkTrack は Aoyama の説明文にある事実だけ。

## 6. 実装の順番（どの段階も単独でビルド・コミットできる）
- **S0 計測**（バンクなし）: `voice_history_reset` を追加。`-SimAppEnableInstantReplay` 付きで1レース（seed 1、5周）を走らせ、
  リプレイ開始のたびに reason=2 の解除が出るかを確認する。出なければ §4.1 の「解除しない」修正は不要として外す。
- **S1 コーナー表**（バンクなし）: CornerTable、UE セルフテスト（合成ステーション: ヘアピン・S字・キンク・周回またぎ）、
  `voice_corner`、上から見た図（PNG、scratch）と `corner_reference.json`、チェッカーの B4-1。
- **S2 証拠のトレースだけ**（バンクなし、話し方は変えない）: FPassEvidence と `voice_where`、S0 の修正（必要なら）と `SetReplay`。
  8 レースを走らせ、why の出現数と側の判定を見てから文の表を確定する（しきい値はここで変えてよい。変えたら本契約に記録）。
- **S3 バンク**: §5 の表と札、`--count` = 3000、描画・抑揚・マスタリングを1回。`build/race-speech-generated` に反映。
- **S4 Phase 4 の話し方**: CastPassWhere、放送の Follow、チェッカー B4-2〜B4-4。
- **S5 Phase 5**: 発火条件、話題の在庫、譲る規則、`voice_topic`・`voice_yield`・`voice_silence`、チェッカー B5。
- **S6 Phase 6**: リプレイの文、`voice_replay`、チェッカー B6（validate_broadcast は `replay=1` を生中継の規則と無音の計算から除く）。
- **S7 検証**: 8 レース（seed 1812594824, 1, 2, 3 × 5・8 周、スクリプト実行）と、リプレイ有効の 4 レース
  （seed 1812594824, 1 × 5・8 周）。`cargo test --release`（crate は変えていないことの確認）、Editor/Shipping ビルド、
  Opus の監査1回（§7 の基準と差分、トレース一式を渡す）。

ビルド・レースの回数を減らすため、S1 と S2 は1回のビルドとレースにまとめてよい。S4〜S6 も同様（レースは S7 で1回）。

## 7. 合格基準（事前登録。数値はチェッカーが出す）
共通（全レース）: validate_broadcast の不変条件 OK、screen match ≥ 90%、ディレクターの hitch 0、同じシードの2回の実行で
`voice_cast`・`voice_where`・`voice_topic` が一致（リプレイの開始時刻は実時間で決まるので、`voice_replay` は「同じクリップなら同じ cue・言い回し」を見る）。

**Phase 4**
- B4-1 コーナー表が参照表と一致: 7/7 の T について s0・s1・apex が ±20 m、向き・種類が同じ。1 m 刻みの区域ラベル一致率 ≥ 95%。
- B4-2 CastPassWhere のすべてに同じ tick の `voice_where` があり、話した札（内外・場所）がチェッカーの再計算と一致（違反 0）。
- B4-3 Why の後続はすべて、`voice_where` の値が §2.3 の条件を満たす（違反 0）。why=0 の追い抜きに Why の文 0。
- B4-4 pass 系の文（CastPass, CastPassFront, CastUpInto, CastPassWhere, LeadChange*, CastPassFrontHot, CastLeadPit）のうち
  CastPassWhere の割合が 8 レース合計で ≥ 50%。
- B4-5 pass 系の文の数が、前回の結果と比べて 8 レース合計で −3 以内（場所の計算が追い抜きの実況を減らしていない）。
- 反証条件: 8 レースで why≠0 が 0 件なら、しきい値を変える前に `voice_where` の値の分布を出して原因を示す。

**Phase 5**（無音の計算区間: グリーン +20 s からチェッカーの文まで。リプレイ区間は除く）
- B5-1 最長無音 ≤ 10.0 s（各レース）。目標 8 s は報告のみ。
- B5-2 発話率: 各レース ≥ 0.45、8 レース平均 ≥ 0.50。`worst_60s_share` ≤ 0.95（隙間なしの喋りっぱなしにしない）。
- B5-3 7 s を超える無音: 1分あたり 1 回以下（各レース）。
- B5-4 埋め草の話題で同じ（cue, 言い回し）は1レース1回、同じ種類の間隔 ≥ 90 s（違反 0）。
- B5-5 切られた文はすべて譲れる文で、切った文は pass 系・事故・接触（違反 0）。
- B5-6 CornerTalk・RecallPass は、`voice_topic` の air_s がそのコーナーの区域に入っている（違反 0）。
- 反証条件: B5-1 が不合格のレースでは、修正の前に `voice_silence` でその無音の阻止理由を割り当てて報告する。

**Phase 6**（リプレイ有効の 4 レース）
- B6-1 完了したリプレイ（中断を除く）の ≥ 80% に文がつく（合計）。すべてのリプレイに `voice_replay` が1行。
- B6-2 話した文はすべて `Start + 0.4 ≤ v0` かつ `v1 ≤ End - 0.2`（違反 0）。つまり生中継に戻る前に話し終える。
- B6-3 why・side と cue の対応が §4.2 どおり、値は §2.3 の条件を満たす（違反 0）。
- B6-4 `voice_history_reset reason=2` が 0。リプレイ有効のレースでも B5-4（同じ文は1回）が成り立つ。
- B6-5 リプレイ有効のレースでも共通基準（不変条件、screen match ≥ 90%）が成り立つ。

聞いて確かめること（合否には入れず、結果文書に書く）: ユーザーが S7 の録音を1本聞き、うるささ・札のつなぎ目の自然さを判断する。

## 8. リスク
- 証拠の誤り（ブレーキの開始を前の周と取り違える等）→ 両車とも同じ周の進入窓に限定。そろわなければ「なぜ」は言わない。
- 場所を言うのは抜いた後なので、映像はすでに次の区間にある。実際の中継も同じなので許容。B4-5 で追い抜き実況の減少を見張る。
- 埋め草が増えると、待っている追い抜きの文が遅れる → 譲る規則と B4-5、B5-5。
- 話題の在庫を 8 周より長いレースで使い切る → 使い切ったら無音を許す（繰り返さない）。長いレースは今回の基準に入れない。
- 札をつないだ文（"on the inside," + "into Turn three."）の抑揚が不自然 → Chatterbox 後に S3 で数本聞く。だめなら札を
  文ごとの言い回しに減らす（バンク作り直しになるので、S3 の段階で判断する）。
- リプレイの開始は実時間に依存し、ビット単位では再現しない → 選択だけを決定性の対象にする（§7）。
- 9 s クールダウンの例外が他の文の間隔を崩す → 例外は Phase 5 の埋め草だけ。validate_broadcast の既存の間隔規則はそのまま検査。

## 9. やらないこと
- スピン・接触のリプレイ（ディレクターとカメラの仕事が要る）、リプレイでの名前の呼び出し、終了後のまとめへの実況。
- 相手のミスによる追い抜きの説明、ドライバーの意図・チーム指示・タイヤの状態の断定。
- 架空のコーナー名、T11 以上の札、他のトラック用の TalkTrack。
- Phase 2（実行時合成）、Phase 3 の残り（v1 の文の作り直し、解説の応答率の基準）、Phase 7（抑揚の実験）、日本語音声。
- `crates/**`・`RaceDirector*`・`FBroadcastReplay` の変更。発話率 70-85% と最長無音 8 s 以下の達成（録音済み方式では §3 の
  クールダウンと文の長さから届かない見込み。計画の目標は方式 C が前提）。

## 10. 状態
**APPROVED WITH NOTES**（Opus、2026-12-18）。Sonnet の推論レベルは medium（S2・S6 は high 可）。完了前に Opus の監査1回が必要
（決定性・チェッカーの不変条件・リプレイの時間軸に触れるため）。

注記:
1. コーナーは T 番号だけにした（計画ではユーザー判断の項目）。架空の名前を付けるかは、ユーザーが後で決めてよい。札を足すだけで済む。
2. 発話率の目標を計画の 70-85% から「平均 0.50 以上」に、最長無音を 8 s から 10 s に下げている（録音済み方式の現実的な上限。
   §9 の理由）。これは計画の数値を緩めることになるので、結果の報告でユーザーに明示する。話す量の好みもユーザーが決める（計画の判断1）。
3. §1 のリプレイによる履歴の解除は、コードを読んで立てた仮説。S0 のトレースで確認してから直す（確認できなければ外す）。
4. S2 でしきい値（0.8 m、8 m、1.5 m/s、0.6 s）を変えた場合は、本契約の値を書き換えてからレースを走らせる（後から合わせない）。

## 11. 結果（2026-12-19、S7）

### 11.1 実装と検証の範囲
- S0〜S6 を実装。バンクは 3000 本（Kokoro → Chatterbox → マスタリング `bank-3000-mx`）。cue 124〜145 と札 210〜232。
- 走らせたレース（スクリプト、同じシード 1812594824 / 1 / 2 / 3）: 8 周 4 本（`h1`）、5 周 4 本（`h2`）、リプレイ有効 4 本（`h4`、5 周 2 本と 8 周 2 本）。
  修正後の最終ビルドでは `r3`（8 周リプレイ）・`a8`・`r2` を再実行（`h5`）。`cargo test --release`: crate は変更なし（`git diff master -- crates` が空）。
- 注意: 同時実行のレースが多いと `bWaiting` が往復して放送モードが 1 フレームごとに切り替わり、トレースが無効になる
  （`speech_mode` が 1 行でないレースは無効として捨て、同じシードを少ない並列数で走らせ直した）。製品の挙動ではなく負荷の影響。

### 11.2 合格基準の判定（最終コード）
| 基準 | 結果 | 数値 |
|---|---|---|
| 共通: 不変条件 | 合格 | 8 周 4・5 周 4・リプレイ 4 本、すべて OK |
| 共通: screen match ≥ 90% | 合格 | 最低 0.918（a8）、他は 0.94〜1.0 |
| 共通: 同シード 2 回の一致 | 合格（1 本） | a8 を 2 回走らせ `voice_cast` の cue・tick・車が一致（別ビルド） |
| 共通: ディレクターの hitch 0 | 未測定 | この実行ではディレクターのレポートを出していない（ディレクター・カメラのコードは変更なし） |
| B4-1 コーナー表 | 合格 | `voice_corner` が参照表と一致（S2） |
| B4-2 場所の札 | 合格 | チェッカーが `voice_where` と札を照合、違反 0 |
| B4-3 「なぜ」 | 合格（Brake を再計算） | Brake は `brake_c − brake_o ≥ 8` をチェッカーが再計算。Exit・Tow は値の再計算なし |
| B4-4 CastPassWhere ≥ 50% | 合格 | 8 本合計 37/59 = 63%（CastLeadPit 10 件を分母に含む） |
| B4-5 pass 系の文の数 | 合格 | 8 周 4 本の合計 38（S4 の同シード 34） |
| B5-1 最長無音 ≤ 10 s | **不合格** | 8.1〜23.0 s。10 s 以下は b5 の 1 本だけ |
| B5-2 発話率 各 ≥ 0.45、平均 ≥ 0.50 | **平均が不合格** | 各 0.466〜0.537（合格）、平均 0.496（0.004 足りない）。`worst_60s_share` ≤ 0.95 は合格 |
| B5-3 7 s 超の無音 | 未測定 | |
| B5-4 同じ文は 1 回、同じ種類は 90 s | 合格 | チェッカー `validate_topics`、違反 0（r3 の GapDown 重複は修正済み: 使用回数 ≤ 言い回し数） |
| B5-5 切られた文は譲れる文、切る文は pass・事故・接触 | 合格 | チェッカーが切る側の種類も検査 |
| B5-6 CornerTalk・RecallPass の場所 | 未測定 | 監査者が g1 で再計算して合格、最終ビルドでは未再計算 |
| B6-1 完了したリプレイの ≥ 80% に文 | 合格 | 完了 7 本すべてに文（中断は別集計） |
| B6-2 v0・v1 が範囲内 | 合格（構成上） | `v0 = clamp(...)`、長さを収めた言い回しだけ選ぶ |
| B6-3 why・side と cue の対応 | 未測定（値） | 対応は §4.2 の実装どおり、値の再計算はチェッカーにない |
| B6-4 `reason=2` が 0 | 合格 | `reason=2` は出さない。`reason=1` が各リプレイ有効レースで 1 回あるのは終了後のまとめ（RACE RECAP）の巻き戻し |
| B6-5 リプレイ有効でも共通基準 | 合格 | r1〜r4 すべて不変条件 OK、screen match 0.94 以上 |

### 11.3 不合格・緩めた基準（ユーザーへの報告対象）
1. **B5-1（最長無音 10 s 以下）は 7/8 本で不合格**。`voice_silence` で原因を割り当てた結果、長い無音のほぼすべてが
   `no_topic`（その瞬間に話せる話題がない）で、早い時期の 16 s は `urgent`（ディレクターの急ぎの要求）。話題の在庫
   （CornerTalk 最大 20、一般論 21、差の変化・RecallPass・PassTally 各数回）は 8 周でほぼ使い切る。
   これ以上は話題の文を増やす（バンク作り直し）か、基準を緩める（監査者の提案は 12 s、または 90 s 間隔を 60 s）かのどちらか。
   どちらもユーザー判断。
2. **B5-2 の平均 0.496 は 0.50 に 0.004 足りない**（各レースの下限 0.45 は合格）。契約の注記 2 で目標を 70-85% → 平均 0.50 に
   すでに緩めている。
3. 契約からの変更（基準ではなく設計値。結果への影響が大きいので記録）:
   - 埋め草の間隔 4.5 s / 3.5 s → **2.5 s / 2.0 s**、開始をグリーン +20 s に。監査者の指摘（4.5 s の下限では最大でも 0.45 前後）による。
   - 待たされている文（追い抜き・事故・最速・ピット）が 3 s 以上待っているとき、名前を呼ばない話題だけを許可。
   - 話題の使用回数の上限 = 言い回しの数（差・RecallPass 3、一般論 7、コーナー種類ごと 4）。
   - GapDown / GapUp は「前回のライン通過時の差」（`LineCross`）との比較。
   - 話題の長さの下限 3.5 s は、コーナー・一般論の文の一部（1.8〜2.6 s）で満たしていない。上限は満たす。札 `ti2`・`ti5` は 1.3〜1.35 s（上限 1.2 s を僅かに超過）。
4. B4-4 の分母には契約どおり CastLeadPit を含めた。除いた場合は 37/49 = 76%。

### 11.4 Opus 監査（1 回）の判断台帳
| # | 指摘 | 判断 |
|---|---|---|
| 1 | Brake の符号が逆（`Delta(BrakeC,BrakeO)`） | **採用**。`Delta(BrakeO,BrakeC)` に修正。チェッカーに再計算を追加 |
| 2 | 証拠が呼び出しフレーム基準で、待たされた追い抜きは swap が 12 s の遡りから出る | **採用**。最初の試行で証拠を取ってキャッシュ。ブレーキ・立ち上がりの遡りは swap 基準 |
| 3 | 埋め草が 9 s クールダウンの対象のまま | **採用**。`bYield` の文は対象外 |
| 4 | 譲る規則で切る側が 4 s のクールダウンを待つ | **採用**。切るときは待たない |
| 5 | TopicGap が `int64(4.5)` で 4 s に切り捨てられる | **採用**（2.5/2.0 s の再設計で解消） |
| 6 | リプレイの言い回しが使用済みを避けない | **採用**。1 レース 1 回を優先 |
| 7 | チェッカーが証拠をトレースから読むだけ・B5-4/B5-5 未検査 | **採用**（Brake 再計算、`validate_topics`、切る側の種類） |
| 8 | GapDown/Up が契約とずれて発火しない | **採用**。ライン通過履歴から計算（発火を確認） |
| 9 | リプレイ連続時に境界がない | **却下（未再現）**。`FBroadcastReplay` が live を挟まずに次のクリップへ移ることは確認できず。見つかれば再検討 |
| 10 | リプレイ有効では 2 回の一致を取れない | **採用**。決定性の基準はスクリプト実行だけ（a8 で一致を確認） |
| C | 無音の原因、緩め方の提案 | `voice_silence` を実装して原因を割り当て、上記 11.3 のとおり報告 |

### 11.5 聞いて確かめること（未実施）
耳での確認はしていない。札をつないだ文（"on the inside," + "into Turn three."）の自然さ、リプレイの解説のタイミング（映像はスローで、
文は実時間）、話す量が多すぎないか。


2026-12 の commentary-variety で置き換え: §3.1 の埋め草の間隔と §3.2 の決まった順番は、`-SimAppNoTopicScore` のとき以外は点数で選ぶ仕組みに置き換えた（`docs/commentary/design-contract.md` 2節）。
