# 接触の判定とペナルティを入れるプロンプト（ぶつけた側に 5 秒加算などを付け、順位表と実況に出す）

2026-12-26 作成。KJ の依頼「2,3,4のプロンプトを作成して」のうち 3（「接触の判定とペナルティ: ぶつけた側に 5 秒加算などを付け、順位表と実況にも出す」）を受けて書いた。Claude Code、Codex、そのほかのコーディング用 AI のどれに貼っても同じように動く共通版（ツールごとの版は作らない）。このプロンプト自体はまだ実行していない。

同じ日に頼まれた 2（セーフティカーと黄旗）と 4（タイヤと燃料の作戦）は別のプロンプトにする。2 とは「接触などの出来事の記録」を 1 つだけ作って共有する（下の「共有する出来事の記録」）。

## これは何か
今の Racing は、車どうしが当たると物理で押し合うが、**どの 2 台が当たったかをレースの計算のどこにも残していない**。接触の計算（`crates/sim-core/src/contact.rs` の `compute_external_forces_observed`）の中には、当たった 2 台の番号、押し合う力、近づく速さ、当たった点、向きがあるが、外へ出るのは「車ごとの、その tick でいちばん強い力」（`World::last_vehicle_contact`）だけになる。UE の実況は、相手の車を「8 m 以内・横 3.5 m 以内でいちばん近い車」と推測している（`RaceSpectatorGameMode.cpp` の `NoteContactsAndYellows`）。実況の決まり（docs/commentary/design-contract-2.md、docs/commentary-common-gaps.md）は「原因、責任、ペナルティは言わない」と決めていて、HANDOFF.md にも「ペナルティと SC はシミュレーター側の対応が先」と書いてある。

このプロンプトは、KJPC の AI に次を作らせる。

1. 今の接触の記録と、レースの結果・順位表・実況の流れを全部数え、今の接触の数をすでにあるログと短い場面から測る（何も変えない）。→ 止まる
2. 設計: 出来事の記録の形、責任の決め方（決まった規則で、乱数を使わない）、ペナルティの種類と重さ、いつ決めるか、どう消化するか、結果の順位の決め方、画面と実況での見せ方、合格の基準。独立した点検を受ける。→ 止まる
3. 出来事の記録: 接触した 2 台を記録する（物理は 1 ビットも変えない）。セーフティカーの作業と共有する。→ 止まる
4. 審判: 記録から責任と重さを決め、ペナルティを付け、加算後の正式な結果を出す（スイッチの後ろ）。UE が読む関数。判定の一覧を KJ が見られる形にする。→ 止まる
5. 画面: 順位表の印（審議中、+5s）、帯の表示、結果の画面とシリーズの点、リプレイの字幕。→ 止まる
6. 実況: 審議中と決定の一言（記録に決定があるときだけ）。→ 止まる
7. 全体の確認を 1 回（差分が触れたものだけ。10 分を超える確認は、見込みの時間を書いて KJ の「はい」のあと）。製品の設定で有効にするのは KJ が言ってから。→ 止まる

push、PR、マージ、配布版の更新は KJ が言うまでしない。

## 走っている作業との関係と、貼る時期
- **走行ロジック（PR #87 のプロンプト、KJPC で作業中）**: `crates/sim-core/src/world.rs`、`crates/sim-driver/src/rejoin.rs`、接触の強さの基準（score が基準の 1.2 倍以内）を扱う。このプロンプトも `world.rs` に小さな読み出しを 1 つ足し、接触の数え方と判定の基準は走り方で大きく変わる。だから **走行の作業が master に入ってから貼る** のがよい（走行のスイッチが製品で切れたままでも構わない。判定の基準は走行のスイッチ on と off の両方で測る）。早く貼った場合は、AI が準備で気づき、第0段と第1段（読むだけと文書だけ）まで進めて止まって聞く。
- **セーフティカーと黄旗（下書き PR #95、ブランチ `safety-car-prompt-2026-12-26`）**: 止まった車、リタイア、スピンの記録を使う。記録はそのプロンプトが決めた `crates/sim-session/src/incidents.rs` の `IncidentLog` 1 つだけにし、このプロンプトも同じ名前を使う。3 つ（セーフティカー、このプロンプト、タイヤと燃料の作戦）のうち先に KJPC で実行されたものが作り、後のものは種類を足すだけにする（今ある種類と順番は変えない）。接触の種類はこのプロンプトの持ち分。詳しくは下の「共有する出来事の記録」。
- **最適化（PR #88、KJPC で作業中）**: `RaceSpectatorGameMode.cpp` を分け、CI に構造の確認を足す。このプロンプトの第4段（画面）と第5段（実況）は、最適化が master に入ってから行う。速さを測っている最中に UE のビルドやレースを回さない（その測定が汚れる）。
- **順位表の下のパネルの作り直し（PR #92）**: `RaceHud.cpp`、GameMode の HUD の埋め込み、`SimWorker`、`SimRecording` を変える。このプロンプトの第4段も順位表（タワー）の行と `RaceHud` を変えるので、**第4段はパネルの作業が master に入ってから**。
- **車の音（PR #85、KJPC で作業中）**: `RaceAudio.*` を変える。このプロンプトの第5段（実況）も同じファイルを変えるので、**第5段は音の作業が master に入ってから**。入っていなければ文の表と音声の生成までにして止まる。
- **ドライバーの個性（PR #93）**: `crates/sim-session/src/lib.rs`、`crates/sim-ffi` の ABI の版、`RaceAudio` を変える。どちらが先でもよいが、ABI の版はそのときの origin/master の値に 1 足す（両方が「5 にする」と決め打ちしない）。個性の「荒削り」とペナルティの数は関係しうるが、どちらもお互いを前提にしない。
- **途中から再開する仕組み（PR #91）**: `sim-session` と `world.rs` を変える。先に master に入っていれば、このプロンプトが足す状態（続いている接触、決定待ちの審議、付いたペナルティ）を保存と復元にも入れる。後になる場合は、再開の作業が拾えるよう、足した状態の一覧を結果の文書に書く。master に入っていれば、短い場面の測定に使う。
- **タイヤと燃料の作戦（同じ日の別のプロンプト）**: 既定ではペナルティをピットで消化しないので、ぶつからない。KJ が「ピットで消化」を選んだときだけ、ピットの時間の扱いが重なる。
- **F1（PR #71）**: 車の見た目だけなので、ぶつからない。
- **CI を緑にする作業（クラウドで作業中）**: 既知の 2 件の扱いだけなので、ぶつからない。

おすすめの順: 走行の作業が master に入ったら第0段〜第3段。最適化とパネルが入ったら第4段。音が入ったら第5段。

## このプロンプトが触るファイル
- 変える: `crates/sim-core/src/contact.rs`（当たった 2 台の組を、物理の計算と同じ所から読み出し専用で外へ渡す。力の式・当たり判定の箱・順番は変えない）、`crates/sim-core/src/world.rs`（その組を tick ごとに持ち、読み出す関数を 1 つ足すだけ）、新しく `crates/sim-session/src/incidents.rs`（出来事の記録）と `crates/sim-session/src/stewards.rs`（審判。名前は Contract で決める）、`crates/sim-session/src/lib.rs`（つなぎ込み、Pb2Config のスイッチ、加算後の正式な結果）、`crates/sim-ffi/src/lib.rs` と `crates/sim-ffi/include/sim_ffi.h`（新しい関数だけ。今ある関数と構造体の形は変えない）、`crates/sim-wasm`（ネイティブと同じ記録が出ることを確かめるのに要るときだけ）、新しい道具 `crates/sim-session/examples/penalty_review.rs` と `penalty_rejudge.rs`、UE の `SimWorker.*`、`SimRecording.*`（要るときだけ）、`RaceSpectatorGameMode*.cpp`（順位表の埋め込み、帯、結果。最適化のあとの分け方に合わせる）、`RaceHud.*`、`FieldFinish.h`、`RaceSpectatorGameModeSeries.cpp`、`BroadcastReplay.cpp`、`RaceAudio.*`・`CommentaryMemory.h`（第5段）、`tools/ue_build/`（文の表、`render_race_speech.py` の `BANNED_ALLOWED`、`check_voice_semantics.py`、`distribution.py`）、`docs/commentary/design-contract-2.md` と `docs/commentary-common-gaps.md`（「ペナルティは言わない」を「記録にある決定だけは言う」に変える所だけ）、`docs/simapp-options.md`、`tools/list_simapp_options.py`、`DECISIONS.md`（ADR 1 つ）、`docs/penalty/`、試験。`CLAUDE.md` 5 節 7 に一文を書き足す（KJ が 2026-12-26 に良いとした。下の「KJ が決めること」の 9）。
- 触らない: `crates/sim-driver/**`・`crates/sim-vehicle/**`（凍結）、接触の力の式と定数（`PENALTY_STIFFNESS_N_PER_M` など）、当たり判定の箱（KJ の決定）、車の諸元、コース、走行ライン、ドライバーの判断。ペナルティを受けた車の走りを変える仕組み（ドライブスルーなど）は既定では作らない。

## 共有する出来事の記録（セーフティカーのプロンプト PR #95 と同じもの）
- 名前と置き場所はセーフティカーのプロンプトが決めたもの: `crates/sim-session/src/incidents.rs` の `IncidentLog`（読むだけの記録。tick ごとの出来事に tick、車、s、t を付ける。World に書き戻さない）。先に実行されたプロンプトが作り、後のものは種類を足すだけ（今ある種類と順番は変えない、別の判定を二重に作らない）。そのうち 2 台の接触の種類はこのプロンプトの持ち分で、下の `ContactPair` がその材料になる。
- `crates/sim-core`: 接触の計算の中で、力が 0 より大きかった組ごとに `ContactPair { a, b, force_n, closing_mps, depth_m, point, normal }`（a < b の番号）を、今の計算と同じ順に並べて残す。`World::last_contact_pairs() -> &[ContactPair]` で前の物理の tick の分を読む。物理には一切戻さない（力・順番・浮動小数の計算はそのまま）。スイッチが off なら何も確保しない。
- `crates/sim-session/src/incidents.rs` の `IncidentLog`: `RaceSession::incidents()` で読む（1 件は `IncidentEvent`。セーフティカーの作業が先に別の名前の読み出しを作っていれば、そちらに合わせる）。1 件は、tick（始まり）、終わりの tick、種類（`Contact { a, b, peak_force_n, max_closing_mps }`、`Spin`、`Off`（4 輪がコース外）、`Stopped`（コース上で止まった）、`Retired`）、場所（s、t、周回）、そのときの両方の車の状態の要約。同じ 2 台が 1 秒以内に続けて触れたものは 1 件にまとめる。記録は読み出し専用で、`passes()` と同じく tick の順に足すだけ。
- Pb2Config のスイッチ `incident_log`（既定 off。セーフティカーの作業が先に別のスイッチを作っていれば、そちらを使う）。off のとき今と 1 ビットも違わない。on でも物理は 1 ビットも違わない（記録するだけ）。
- FFI: `sim_race_incidents(race, out, cap, written)`（`sim_race_passes` と同じ形）と `SimIncidentEvent`。ABI の版をそのときの値から 1 上げる。古い DLL では UE が今の推測に戻る。
- 先に作る方は、この形を ADR に書く。後の方は、足りない種類や項目を「足すだけ」で使う（今ある項目の意味を変えない）。

## 段の一覧
- 準備: 作業フォルダ `build\wt-penalty-YYYYMMDD` とブランチ `penalty-YYYYMMDD` を origin/master から作り、ほかの作業を調べる（本体のフォルダは変えない）
- 第0段: 棚卸しと、今の接触の数え（何も変えない） → **止まる**
- 第1段: Design Contract と ADR、独立した点検 → **止まる**
- 第2段: 出来事の記録（物理は変えない） → **止まる**
- 第3段: 審判と正式な結果（スイッチの後ろ） → **止まる**（KJ が判定の一覧を見る）
- 第4段: 画面 → **止まる**
- 第5段: 実況 → **止まる**
- 第6段: 全体の確認 1 回 → **止まる**（製品で有効にするのは KJ が言ってから）

## 渡し方
1. KJPC で、使うコーディング用 AI を Racing の作業フォルダ（いつものもの、`C:\AI\App_Dev\Racing`）で起動する。AI は自分で作業フォルダ `build\wt-penalty-YYYYMMDD` を作り、そこで作業する（本体のフォルダのブランチは切り替えない）。
2. 下の「プロンプト」の節の中身（```text から ``` の間）を、最初のメッセージとしてそのまま貼る。貼り付け用のファイル（PENALTY-prompt.txt）は同じ中身。
3. 各段のあとで止まって報告するので、読んで「続けて」と答える。止まらずに進めたいときは、貼るときに「止まらずに最後まで」と書き足す（ほかの作業とぶつかる所と、第3段の判定の一覧では、それでも止まる）。
4. 第4段から第6段は UE のビルドと音声の生成が要るので、GPU と UE が使える KJPC で行う。

## 渡す前に KJ が決めること（決めなければ下の既定で進む）
1. **ペナルティの種類**: 既定は 3 つ。「警告」（記録と表示だけ）、「5 秒加算」、「10 秒加算」。ドライブスルー（ピットレーンを通らせる）とストップ・アンド・ゴーは既定では作らない（車の走りを変え、ピットの仕組みに大きく手を入れるため）。欲しいときは「ドライブスルーも」と書き足す（最後の段のあとに別の段として足す）。
2. **調べる接触**: 既定は、1 件の接触（同じ 2 台が 1 秒以内に続けて触れたものは 1 件）のうち、力の最大が 30 kN 以上か、近づく速さの最大が 3 m/s 以上のもの。これより弱いものは「軽い接触」として記録だけ残す。値は第0段で測った分布から第1段で決め直してよい。
3. **責任の決め方（乱数を使わない決まった規則）**: 既定は次の順に当てはめ、最初に当たったもので決める。
   - コースに戻る途中の車（4 輪がコース外から戻る、またはスピンからの立て直し中）がコース上の車に当たった → 戻った車。
   - 自分のミスで制御を失った車（当たる前 2 秒以内に単独でスピンかコース外）が当たった → 責任なし（レーシングインシデント）。
   - 追突: 後ろの車の前の部分が前の車の後ろの部分に当たり、後ろの車が 3 m/s 以上の速さで近づいていた → 後ろの車。ただし前の車が当たる前 1 秒以内にコース上でふつうより強く減速していた（第1段で値を決める）ときは責任なし。
   - 横の接触: 当たる前 1 秒の間に相手の方へ 0.5 m 以上寄った車があり、相手は 0.2 m 以下しか寄っていない → 寄った車。ただし寄った車が前にいて、相手が当たる 0.5 秒より前から半車身以上並んでいなかったときは、前の車は自分のラインを走ってよいので責任なし。両方寄った、どちらも寄っていないときは責任なし。
   - 青旗で譲っている最中の周回遅れの車に後ろから当たった → 後ろの車。
   - 1 周目の最初のコーナーを出るまでは、相手がスピン・コース外・リタイアになったときだけ責任を問う（それ以外は責任なし）。
   - 当てはまらないもの → 責任なし。
4. **重さ**: 既定は、当たってから 10 秒の間の相手への結果で決める。結果なし → 警告。相手がスピン、コース外、2 つ以上順位を落とした → 5 秒。相手がリタイア → 10 秒。同じ人の警告が 3 回たまったら 5 秒。
5. **いつ決めるか**: 既定は、当たってすぐ「審議中」とし、当たってから 10 秒後（結果を見てから）に決める。決定はレースの計算の時計で決まり、毎回同じ。
6. **消化のしかた**: 既定は「ゴールしたタイムに足す」（走りは変わらない。加算後の正式な結果だけが変わる）。別の案は「次のピットで止まる時間に足し、ピットがなければゴール後に足す」（走りが変わり、作戦の作業と重なる）。
7. **1 レースの量の目安**: 既定は、24 台の 5 周のレースで、5 秒以上が平均 0〜3 件、警告が平均 6 件以下。外れたら第3段で規則の値を直す（2 回まで）。値を目安に合わせるためだけに規則の形を変えない。
8. **見せる場所**: 既定は、順位表（タワー）の行の印（審議中は「INV」/「審議」、決定後は「+5s」「+10s」「警告」は 1 回目だけ短く出して消す）、画面上の帯（「#7 H. TAKAHASHI  5 秒加算  接触を起こしたため」の形、英語字幕 / 日本語字幕の設定に合わせる）、結果の画面（加算後の順位、元のゴール順、加算の秒）、シリーズの点（加算後の順位で付ける）、リプレイの字幕（審議中の接触のリプレイに「審議中」）。`-SimAppNoPenalties` で画面と実況のペナルティを全部消す。場内放送は既定では使わない。
9. **順位の決まり（CLAUDE.md 5 節 7）**: 今の規則は「順位は (完了周回, s) の辞書順のみで決める」。既定では、走っている間の順位はこのまま変えず、チェッカーのあとの「正式な結果」だけを「周回数が多い順、同じ周回ならゴールのタイム＋加算の秒が短い順」にする（今もチェッカーのあとはゴールの tick で並べている）。KJ は 2026-12-26 に、CLAUDE.md 5 節 7 に次の一文を書き足すことを良いとした（このプロンプトの第3段で書き足す）: 「チェッカーのあとは、これとは別に、ペナルティの秒を足した正式な結果（周回数が多い順、同じ周回ならゴールのタイム＋加算の秒が短い順）を出してよい。走っている間の順位はこの規則のまま。」 正式な結果は別の関数として出し、今の `classification()` は変えない。
10. **ピットの違反**: 既定は対象外。今も記録だけはある（`PitViolation` の速度違反、危ない発進など）。同じ仕組みに後で乗せられる形にするだけ。
11. **クラスごとの値**: 既定は Formula・GT3・Road で同じ規則、値（力のしきい値など）だけ第0段の分布から決めてよい。
12. **実況**: 既定は、1 レースに審議中の一言が最大 2 回、決定の一言が最大 4 回。決定が記録にあり、その車が映っているときだけ話す。決定のない接触で責任を語らない（今の決まりを残す）。英語の声と日本語字幕。日本語の声は実況の作業の決定に合わせる（まだ決まっていなければ作らない）。
13. **止まる所**: 既定は各段のあと（7 回）。
14. **製品で有効にする時期**: 既定は、走行の作業の新しい走りが製品で有効になったあと、KJ が言ったとき。それまではスイッチを切ったまま master に入れられる形にする（ダイジェストは変わらない）。

## リポジトリで確かめた前提（2026-12-26、origin/master `8b4b8918`）
- **接触の計算**: `crates/sim-core/src/contact.rs`。`s` で並べた近い車だけを候補にし（sweep-and-prune）、水平面の箱どうしの重なり（SAT）で判定し、バネとダンパの力で押し返す。候補の組は `(小さい番号, 大きい番号)` に直して並べてから力を足す（決定性のため）。組ごとの深さ・法線・接触点・近づく速さ・力は関数の中にあるが、返すのは車ごとの力の一覧（`Vec<Vec<ContactWrench>>`）だけで、相手の番号は消える。`World::last_vehicle_contact(id)` は車ごとのいちばん強い 1 件、`World::diagnostic_car_contact_force` は計算し直した読み出し。接触による出力の低下（`set_contact_consequence`、100 kN 以上・8 m/s 以上など）が同じ所にある。
- **レースの記録**: `crates/sim-session/src/lib.rs` の `RaceSession`。追い抜きは `observe_passes` が読み出し専用で `passes()` に足し、FFI の `sim_race_passes` で UE に渡る（同じ形を出来事の記録に使う）。コース上の止まった・スピンした車は `track_incidents()`（APP1 fix I、`incident_flags`）。チェッカーの結果は `results.order`（周回数とゴールの tick）、表示順は `classification()`（チェッカーのあとは周回数とゴールの tick、まだの車は今の走りの順）。`car_status()` が `CarStatus`（順位、差、間隔、直近の周のタイムなど）を出し、FFI の `SimCarStatus` と 1 対 1。
- **レースの管理**: `crates/sim-race/src/state.rs` の `RaceState` に `SafetyCar` と `RedFlag` があるが、どこからも入らない（定義だけ）。ピットの違反は `crates/sim-race/src/pit.rs` の `PitViolation`（Speeding、MissedWindow、UnsafeRelease、StoppedOutsideBox、StopUnserved）として記録されるが、ペナルティにはならない（MissedWindow がリタイアになる道だけがある）。
- **UE の接触の推測**: `RaceSpectatorGameMode.cpp` の `NoteContactsAndYellows`。車ごとの「これまででいちばん強い接触」（`FSimGrime` の Scuff と接触点）が変わったら新しい接触とみなし、相手は 8 m 以内・横 3.5 m 以内のいちばん近い車と推測する。同じ組は 10 秒に 1 回。`FRaceIncidentNote`（`RaceAudio.h`、Spin・Off・Slow・Retired・End・Turned・Contact・Yellow）に足し、実況とリプレイ（`BroadcastReplay`、`FReplayIncident::Contact`）が使う。HANDOFF.md に「物理がいちばん強い接触だけを残すので、後からの弱い接触は検出しない」とある。黄旗は `RaceYellowFlags.cpp` が UE の中で止まった車を調べて出す。
- **順位表と結果**: 順位表は `RaceHud.h` の `FTowerRow`（Pos、Num、Gap、Interval、State は ""・PIT・DNF・FIN、Lap、LapTime、SpeedKmh、PosDelta、bClose）で、GameMode が記録のフレームから埋める。チェッカーの判定は UE の `FieldFinish.h` が自分でも行う。シリーズ（5 戦、25-18-15-12-10-8-6-4-2-1 点）は `RaceSpectatorGameModeSeries.cpp` と `SeriesStore.h`。
- **実況の決まり**: docs/commentary/design-contract-2.md の「言わないこと: 原因、責任、ミス、故障、損傷、ペナルティ、セーフティカー」、docs/commentary-common-gaps.md の 3 番（接触と黄旗は言う、ペナルティと SC はシミュレーター側が先）と「文は損傷・責任・ペナルティを言わない」、`tools/ue_build/render_race_speech.py` の `BANNED_ALLOWED` による禁止語の確認、`check_voice_semantics.py` の記録との照合。話題は話す価値で選ばれる（`FRaceAudio::DispatchScored`、`CommentaryMemory.h`）。名前を呼ぶのは映っている車だけ（docs/screen-match.md）。
- **FFI**: `SIM_FFI_ABI_VERSION` は 4。
- **測る道具**: `crates/sim-session/examples/drive_review.rs`（hit、hitTicks、hard、peak、score）、`collision_eval.rs`（接触は 1000 N 以上、強い接触は 100 kN 以上）、`incident_eval.rs`、`diag_lap1_contacts.rs`、`passes.rs`、`tickrate.rs`。
- **CI**: master は既知の 2 件（`paired_handover_keeps_a_real_shoulder_open`、`formula_narrow_outward_wall_can_recover_when_clear`）で赤。新しい失敗が無いことで判定する。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）に、車どうしの接触の判定とペナルティを入れてください。ぶつけた側に 5 秒加算などを付け、順位表、結果、実況に出します。この KJPC で作業し、対象は今の origin/master です。

今のコードでは、車どうしが当たると物理で押し合いますが、どの 2 台が当たったかはレースの計算のどこにも残っていません。crates/sim-core/src/contact.rs の compute_external_forces_observed の中には、当たった 2 台の番号、力、近づく速さ、接触点、法線がありますが、外に出るのは車ごとのいちばん強い力（World::last_vehicle_contact）だけです。UE の実況は相手を近さで推測しています（RaceSpectatorGameMode.cpp の NoteContactsAndYellows）。実況の決まり（docs/commentary/design-contract-2.md）は「責任とペナルティは言わない」と決めています。この作業では、まず接触した 2 台をレースの計算の側で記録し（物理は 1 ビットも変えない）、その記録から決まった規則で責任と重さを決め、ペナルティを付け、加算後の正式な結果を出し、画面と実況で見せます。

進め方は次のとおりです。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。各段の終わりで報告を書いて止まり、KJ が「続けて」と言ったら次の段へ進みます。KJ が「止まらずに最後まで」と言ったら、第6段の報告まで続けます（止まる条件に当たったら、そこで止まります。第3段の判定の一覧では必ず止まります）。
- 準備: 作業フォルダとブランチを作り、走っているほかの作業を調べる（本体のフォルダは何も変えない）。
- 第0段: 棚卸しと、今の接触の数え（何も変えない）。→ 止まる
- 第1段: 設計（Design Contract）と独立した点検。→ 止まる
- 第2段: 出来事の記録（接触した 2 台、スピン、コース外、止まった車）。物理は変えない。→ 止まる
- 第3段: 審判（責任と重さ、ペナルティ、加算後の正式な結果、UE が読む関数）。→ 止まる
- 第4段: 画面（順位表の印、帯、結果の画面とシリーズの点、リプレイの字幕）。→ 止まる
- 第5段: 実況（審議中と決定の一言）。→ 止まる
- 第6段: 全体の確認を 1 回（差分が触れたものだけ。10 分を超える確認は、見込みの時間を書いて KJ の「はい」のあと）。→ 止まる

## KJ が決めること（既定値。KJ が書き換えていなければこのとおりに進める）
1. ペナルティの種類は 3 つ。「警告」（記録と表示だけ）、「5 秒加算」、「10 秒加算」。ドライブスルーとストップ・アンド・ゴーは作らない。
2. 調べる接触は、1 件の接触（同じ 2 台が 1 秒以内に続けて触れたものは 1 件）のうち、力の最大が 30 kN 以上か、近づく速さの最大が 3 m/s 以上のもの。弱いものは「軽い接触」として記録だけ残す。第0段の分布から第1段で値を決め直してよい（決め直した値と理由を Contract に書く）。
3. 責任は、乱数を使わない決まった規則で、次の順に当てはめて最初に当たったもので決める。
   a. コースに戻る途中の車（4 輪がコース外から戻る、またはスピンからの立て直し中。sim-driver の rejoin の状態を読むだけ）がコース上の車に当たった → 戻った車。
   b. 当たる前 2 秒以内に単独でスピンかコース外になり、制御を失っていた車が当たった → 責任なし。
   c. 追突: 後ろの車の前の部分が前の車の後ろの部分に当たり、後ろの車が 3 m/s 以上の速さで近づいていた → 後ろの車。ただし前の車が当たる前 1 秒以内にコース上でふつうより強く減速していた（値は第1段で決める）ときは責任なし。
   d. 横の接触: 当たる前 1 秒の間に相手の方へ 0.5 m 以上寄った車があり、相手は 0.2 m 以下しか寄っていない → 寄った車。ただし寄った車が前にいて、相手が当たる 0.5 秒より前から半車身以上並んでいなかったときは責任なし。両方寄った、どちらも寄っていないときは責任なし。
   e. 青旗で譲っている最中の周回遅れの車に後ろから当たった → 後ろの車。
   f. 1 周目の最初のコーナーを出るまでは、相手がスピン・コース外・リタイアになったときだけ責任を問う。
   g. 当てはまらないもの → 責任なし。
   「前の部分」「後ろの部分」は接触点が車のどこにあるか（当たり判定の箱の前後 1/3）、「寄った」はコース座標 t の変化で測る。値と細かい決め方は第1段で Contract に書く。
4. 重さは、当たってから 10 秒の間の相手への結果で決める。結果なし → 警告。相手がスピン、コース外、2 つ以上順位を落とした → 5 秒。相手がリタイア → 10 秒。同じ人の警告が 3 回たまったら 5 秒。
5. 当たったらすぐ「審議中」にし、当たってから 10 秒後に決める。決める時刻はレースの計算の時計で決まり、毎回同じ。
6. 消化は「ゴールしたタイムに足す」。走りは変わらない。リタイアした車のペナルティは記録と表示だけ。
7. 1 レースの量の目安は、24 台の 5 周のレースで、5 秒以上が平均 0〜3 件、警告が平均 6 件以下。外れたら第3段で規則の値を直す（2 回まで）。目安に合わせるためだけに規則の形を変えない。
8. 見せる場所は、順位表（タワー）の行の印（審議中は「INV」/「審議」、決定後は「+5s」「+10s」。警告は決まったときだけ数秒出して消す）、画面上の帯（「#7 H. TAKAHASHI  5 秒加算  接触を起こしたため」の形）、結果の画面（加算後の順位、元のゴール順、加算の秒）、シリーズの点（加算後の順位）、リプレイの字幕（審議中の接触のリプレイに「審議中」）。言葉は字幕の設定（英語字幕 / 日本語字幕）に合わせる。起動オプション -SimAppNoPenalties で画面と実況のペナルティを全部消す。場内放送は使わない。
9. 走っている間の順位は CLAUDE.md 5 節 7 のとおり (完了周回, s) のまま変えない。チェッカーのあとの「正式な結果」だけを「周回数が多い順、同じ周回ならゴールのタイム＋加算の秒が短い順」にする。KJ は 2026-12-26 に、CLAUDE.md 5 節 7 に次の一文を書き足すことを良いとした。第3段で、正式な結果の関数と同じコミットで、5 節 7 の末尾にこのとおり書き足す: 「チェッカーのあとは、これとは別に、ペナルティの秒を足した正式な結果（周回数が多い順、同じ周回ならゴールのタイム＋加算の秒が短い順）を出してよい。走っている間の順位はこの規則のまま。」 正式な結果は新しい関数として出し、今の classification() と car_status() の意味は変えない。
10. ピットの違反（crates/sim-race/src/pit.rs の PitViolation）は対象外。同じ仕組みに後で乗せられる形にするだけ。
11. 規則は Formula・GT3・Road で同じ。値（力のしきい値など）だけクラスごとに第0段の分布から決めてよい。
12. 実況は、1 レースに審議中の一言が最大 2 回、決定の一言が最大 4 回。決定が記録にあり、その車が映っているときだけ話す。決定のない接触で責任を語らない。英語の声と日本語字幕。日本語の声は実況の作業の決定に合わせる（まだ決まっていなければ作らない）。
13. 製品のプリセット（Pb2Config::app、app_gt3、app_road、app_road_laps）でスイッチを on にするのは、第6段のあと KJ が言ったときだけ。それまではスイッチを切ったまま master に入れられる形にする。
14. 止まる所は各段のあと。

## 共有する出来事の記録（同じ日に書かれた「セーフティカーと黄旗」のプロンプト PR #95 と共有する）
出来事の記録は crates/sim-session/src/incidents.rs の IncidentLog 1 つだけにする（名前と置き場所はセーフティカーのプロンプトが決めたもの。「タイヤと燃料の作戦」のプロンプトも同じものを使う約束）。読むだけの記録で、World に書き戻さない。準備 4 で、origin/master と作業中のブランチに incidents.rs があるかを調べる。あれば作らずにそれを使い、足りない種類や項目を「足すだけ」にする（今ある種類と順番と項目の意味を変えない、別の判定を二重に作らない）。2 台の接触の種類はこの作業の持ち分。無ければ第2段で次の形で作り、ADR に書く。
- crates/sim-core: 接触の計算の中で、力が 0 より大きかった組ごとに ContactPair { a, b, force_n, closing_mps, depth_m, point, normal }（a < b）を、今の計算と同じ順に並べて残す。World::last_contact_pairs() -> &[ContactPair] で、前の物理の tick の分を読む。物理には一切戻さない。スイッチが off なら何も確保しない。
- crates/sim-session/src/incidents.rs の IncidentLog: RaceSession::incidents() で読む（1 件は IncidentEvent。先にできた読み出しの名前があればそれに合わせる）。1 件は、始まりの tick、終わりの tick、種類（Contact { a, b, peak_force_n, max_closing_mps }、Spin、Off（4 輪がコース外）、Stopped（コース上で止まった）、Retired）、場所（s、t、周回）、判定に要る両方の車の状態の要約。同じ 2 台が 1 秒以内に続けて触れたものは 1 件。tick の順に足すだけ（passes() と同じ）。
- Pb2Config のスイッチ incident_log（既定 off。先にできたスイッチがあればそれを使う）。
- FFI: sim_race_incidents(race, out, cap, written)（sim_race_passes と同じ形）と SimIncidentEvent。ABI の版は、そのときの origin/master の値に 1 足す。

## 検証の決まり（KJ の指示。どの段もこれに従う）
**2026-12-28 の改訂（KJ「変更していない部分については検証の必要はない」「検証なんか数分で終わらない？」。この文書のほかのどの行よりも優先する）:**
- 確かめるのは、変えた所だけ。走らせる前に `git diff --stat origin/master...HEAD` を見て、差分が触れたものの確認だけを選ぶ。変えていない部分（別の crate、UE、素材、音、画面）は確かめ直さない。前に合格して入力が変わっていないものも走らせない。
- 1 回の確認の目安は数分。上限は 10 分（KJ が 2026-12-28 に決めた）。超えそうな確認（フルレース、長い証明の組、`run_checks.py --level merge` の全部、画像の全部、速さの測定、受け入れの一式）は、走らせる前に止まり、何を・なぜ・見込みの時間を書いて KJ の「はい」を待つ。
- `cargo test --release` の全部、fmt、clippy は KJPC で回さない。push すると GitHub の CI が回す。KJPC では変えた crate の試験だけ（`cargo test --release -p <crate>`、関わる試験の名前で絞る）。
- この文書の「段の最後」「全体の確認」「基準の記録」に並べた確認も、その段の差分が触れたものだけを回す。基準の値は `tools/check/digests.json` と CI の結果にあるので、取り直さない。
- ゲートの基準は緩めない。差分がダイジェスト（レースの計算、assets）や見た目（描き方、素材）に触れたら、そのゲートを 1 回回す。触れていなければ回さない。
- 報告に、走らせた確認とそれぞれの時間、走らせなかった確認と理由を書く。
CLAUDE.md の 9 節（AGENTS.md も同じ中身）を全部守る。要点:
1. 走らせる前に、何をどの値で確かめるか、どの長さで足りるかをメモに書く。決めずに走らせない。
2. 走らせた回は target\penalty-YYYYMMDD\runs\<連番>_<名前>\ に、引数、コミット、ログ、接触の一覧の CSV（1 件ごとに、判定に使う特徴量をすべて）、判定の一覧の CSV を残し、runs\index.csv に 1 行足す。
3. 審判は「記録した特徴量だけを入力とする純粋な関数」にする。規則の値を直したら、レースを走らせ直さず、残した接触の一覧の CSV に新しい規則を当て直して数え直す（examples/penalty_rejudge.rs。レースの中と同じ関数を呼ぶ）。走らせ直すのは、記録する特徴量そのものを変えたときだけ。
4. 接触は 1 周目に多いので、まず短い場面で測る（スタートから最初の 2 コーナーまで、2 台の追い抜きの場面、周回遅れの場面）。途中から再開する仕組み（PR #91）が master に入っていれば、それで場面の少し前から始める。フルレースの一括の測定は、全部の段が終わって master に入れる前に 1 回だけ。長いので、見込みの時間を書いて KJ の「はい」のあと。
5. 測っている値が外れたら、その時点で打ち切る。残りは走らせない。
6. 製品プリセットのダイジェスト 7 種（下の「言葉の意味」）は、その段の差分がレースの計算か assets に触れたときだけ、段の終わりに 1 回。cargo test --release の全部は KJPC で回さず、CI に任せる。
7. ゲートは緩めない。ダイジェストの完全一致、見た目の確認、耳での確認を省かない。
8. 報告に、走らせた回数と時間（フルレース、打ち切り、ログで済ませた回数）を書く。

## 言葉の意味
- 接触（1 件）: 同じ 2 台の組が力 0 より大きく触れた tick の続き。1 秒（60 tick）より長く離れたら別の件。
- 調べる接触: 「KJ が決めること」の 2 のしきい値を超えた接触。
- 責任なし: レーシングインシデント。記録には残すが、ペナルティも警告も付けない。
- 正式な結果: チェッカーのあと、加算の秒を足して並べ直した順位。走っている間の順位とは別。
- 製品プリセットのダイジェスト 7 種: master にある docs/audit/2026-12-21/audit_digest.rs.txt を crates/sim-session/examples/audit_digest.rs に一時的に写し、`cargo run --release -p sim-session --example audit_digest -- <case> <ticks>` を app5 30000、gt3_5 30000、gt3_5_rain 30000、gt3_8 48000、legacy 9000、road 30000、road_rain 30000 で取ったもの。基準のコミットと各段の最後で取る。スイッチが off の間は 1 ビットも違わないこと。スイッチが on でも、消化が「ゴールしたタイムに足す」の間は物理が変わらないので、同じ 7 種が 1 ビットも違わないこと（on で取った値も報告に書く）。写したファイルは終わったら消し、コミットしない。
- 判定の一覧: 1 レースの調べる接触すべてについて、tick、周回、場所、2 台、力、近づく速さ、当てはまった規則（a〜g）、責任の車、相手への結果、ペナルティ、その理由の 1 行。

## 絶対にしないこと（KJ が言うまで）
- GitHub への push、PR の作成・更新・マージ、ブランチの削除。ローカルの master を変えること。
- 配布版（dist\）、デスクトップのショートカット、reflect_to_desktop.ps1。package_app.ps1 は作業フォルダの検証用の出力（target\app1\package_*）にだけ使い、ショートカットを変えない。
- crates/sim-driver/**・crates/sim-vehicle/**（凍結クレート）の変更。接触の力の式と定数、当たり判定の箱、候補の組の並べ方の変更。ドライバーの判断を変えること（ペナルティを怖がって走りを変える、など）。要りそうなら案として報告に書く。
- 車の諸元（assets/vehicles/*.spec.json）、コース、走行ライン。
- FFI の今ある関数と構造体（SimRaceSetup、SimCarStatus ほか）の形を変えること。足すのは新しい関数だけ。
- 今の classification() と car_status() の意味を変えること。CLAUDE.md 5 節を、「KJ が決めること」の 9 の一文を書き足す以外に変えること。
- 乱数や、レースの計算の外の時刻で責任や重さを決めること。UE の側で責任を決めること（決めるのはレースの計算の側だけ。UE は読んで見せるだけ）。
- 実況で、記録に決定のない接触の責任を語ること。実在の審判団・規則書・人物を思わせる言葉。
- 準備で見つけた「ほかの走っている作業が変えているファイル」の変更（止まる条件を見る）。
- ほかのセッションの作業フォルダを消す・動かす・ブランチを切り替えること。本体のフォルダのブランチを切り替えること。KJ のコミットしていない変更の stash・破棄・コミット。
- 新しい外部のクレートやソフトを入れること。要るなら止まって聞く。
- 自分が起動していないプロセスを止めること。

## 止まる条件（止まって KJ に報告し、返事を待つ）
- コミットしていない変更が本体にある、作業フォルダが作れない、fetch が失敗した。
- 準備 4 で、走行ロジックの作業（driving-v2-* など）が origin/master にまだ入っておらず、crates/sim-core/src/world.rs か contact.rs か crates/sim-session/src/lib.rs を変えている。このときは第0段と第1段（読むだけと文書だけ）まで進めて止まり、「走行の作業が master に入ってから第2段に進むか、今の master で進めて後で取り込み直すか」を聞く。
- 準備 4 で、セーフティカーかタイヤと燃料の作戦の作業が incidents.rs を作りかけている（master の外）か、IncidentLog とは名前の違う似た記録が先にできている。どちらで作るかを聞く。
- 第4段の前に、最適化（optimize-*）か順位表の下のパネル（hud-*、panel-* など）の作業ブランチが、master に入らずに同じ UE のファイルを変えている。第5段の前に、車の音の作業（sound-*）が master に入らずに RaceAudio.* を変えている。
- 自分の変更で、製品プリセットのダイジェストが 1 つでも変わった（スイッチ off でも、消化が「ゴールしたタイムに足す」のまま on にしたときでも）。すぐ戻し、原因を記録してから止まる。
- 第2段で、記録した組の力と、物理が使った力（last_vehicle_contact）が 1 ビットでも合わない tick がある。
- 第3段の判定の一覧ができたとき（必ず止まる。KJ が見て、規則の値を直すかを決める）。
- 1 レースの量が目安から外れ、規則の値を 2 回直しても入らない。合格の基準を緩めたくなったときも止まる。
- 第1段の点検で REJECTED になり、直しても通らない。
- 外部のクレートやツールを入れないと続けられない。

## 準備（本体のフォルダは何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel`、`git remote -v` に github.com/oh12kj-dot/Racing）。CLAUDE.md の冒頭どおり `py -I tools/clean_workspaces.py check` を実行する。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧とブランチ名を報告する。
3. 次を記録する（最後に変わっていないことを確かめる）: 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`、`git fetch origin` のあとの `git rev-list --left-right --count master...origin/master`（差があれば一覧にする。直さない）、`dist\RaceSpectator\SOURCE_COMMIT.txt`、デスクトップのショートカットの TargetPath と Arguments（読むだけ）。
4. 走っているほかの作業を調べる。`git branch -a --no-merged origin/master` と `git worktree list` で、まだ master に入っていないブランチと作業ツリーを並べ、それぞれが origin/master から変えているファイルのうち、crates/sim-core/src/contact.rs・world.rs、crates/sim-session/、crates/sim-ffi/、ue/Source/RaceSpectator/ の SimWorker.*・SimRecording.*・RaceSpectatorGameMode*.cpp・RaceHud.*・FieldFinish.h・RaceSpectatorGameModeSeries.cpp・BroadcastReplay.cpp・RaceAudio.*・CommentaryMemory.h、tools/ue_build/ に入るものを一覧にする（`git diff --name-only origin/master...<ブランチ>`）。作業ツリーのコミットしていない変更も `git -C <作業ツリー> status --porcelain` で見る（読むだけ）。特に走行ロジック（driving-v2-*）、車の音（sound-*）、最適化（optimize-*）、途中から再開（snapshot-*）、順位表の下のパネル（hud-*、panel-* など）、ドライバーの個性（personality-*）、セーフティカー（safety-*、sc-*、flag-* など）、タイヤと燃料の作戦（strategy-* など）。それぞれが master に入っているかを、`git log origin/master --oneline` と HANDOFF.md で確かめて記録する。出来事の記録（ContactPair、incidents、sim_race_incidents、または同じ役の別の名前）がどこかにすでにあるかを grep で調べる。今の ABI の版を記録する。結果は docs/penalty/YYYY-MM-DD/00-inventory.md の最初の節に書く。ここで止まる条件に当たったら、決められた所まで進めて止まる。
5. 作業フォルダとブランチを作る。本体のフォルダのブランチは切り替えない（ほかのセッションが同じフォルダを使っていることがある）。
   - tools/worktree/ に作業フォルダを作るスクリプト（最適化の作業 PR #88 が作る予定のもの）が origin/master にあれば、それで作る。無ければ `git worktree add build\wt-penalty-YYYYMMDD -b penalty-YYYYMMDD origin/master`（YYYYMMDD は今日。同じ名前があれば -2 などを付ける）。
   - 第4段からは UE を使うので、ue\Content は複製せず、`New-Item -ItemType Junction -Path build\wt-penalty-YYYYMMDD\ue\Content -Target <本体の ue\Content>` でつなぐ。どちらの ue\Content をつなぐか（本体か build\release-trunk か）は HANDOFF.md の記述で決め、理由を書く。build\distribution と build\race-speech-generated も、要るならジャンクションでつなぐ。素材を書き換えるのは第5段の音声の生成だけで、そのときは最適化の作業が決めた素材の印（build\locks\ など。あれば）に従う。
   - 続けて `git fetch origin penalty-prompt-2026-12-26` と `git checkout origin/penalty-prompt-2026-12-26 -- docs/penalty/` で、このプロンプトを作業ブランチに取り込み、最初のコミットにする。
   - 以後の作業はこの作業フォルダで行う。`git rev-parse HEAD` を「基準のコミット」として記録する。
   - tools/clean_workspaces.py が消す対象にならないよう、build\.keep-workspaces.json の書き方（docs/retention.md）に合わせて印を付ける（既存の印は消さない）。
   - cargo の target は作業フォルダの中にする（ほかのセッションのビルドとロックを取り合わないため）。
6. ほかのセッションとの重なり: KJPC で最適化の作業が速さを測っている間に cargo や UE を回すと、その測定が汚れる。長く回す前に `Get-Process` で UnrealEditor・RaceSpectator・UnrealBuildTool・ShaderCompileWorker を見て、測定中らしければ 5 分待つか、短い作業を先に進める。ほかのセッションのプロセスは止めない。
7. 結果の置き場所: target\penalty-YYYYMMDD\（git の外。ログ、CSV、画像、音声の確認用の束）。文書は docs\penalty\YYYY-MM-DD\ に置き、作業ブランチにコミットする。

## 最初に読むもの
1. CLAUDE.md（2 節の Opus の判断が要るもの、5 節の不変条件、9 節の検証の進め方）、AGENTS.md、HANDOFF.md（とくに「実況の共通差異11項目」の接触の注記）、ARCHITECTURE.md、DECISIONS.md の ADR の書き方、TESTING.md、docs/product-preset.md、docs/simapp-options.md。
2. 接触: crates/sim-core/src/contact.rs 全部、docs/phase-3-contact.md、docs/contact-consequence.md、World の last_vehicle_contact・diagnostic_car_contact_force・set_contact_consequence と、物理の tick の中で接触を計算する所（world.rs）。
3. レースの記録と結果: crates/sim-session/src/lib.rs の observe_passes・passes、track_incidents・update_track_hazards、results（checker_crossing、compare）、classification、car_status、gap_s、Pb2Config とプリセット。crates/sim-race/src/state.rs、classification.rs、pit.rs の PitViolation、blue_flag.rs。
4. 判定に要る車の状態（読むだけ）: sim-driver の rejoin の状態（rejoin_status、beached）、engagement_status（decision_opponent など）、青旗の状態。凍結クレートなので、読み出しに今ある公開の関数だけを使う。足りなければ止まって聞く。
5. 測る道具: crates/sim-session/examples/drive_review.rs、collision_eval.rs、incident_eval.rs、diag_lap1_contacts.rs、passes.rs、tickrate.rs。
6. FFI と UE の受け取り: crates/sim-ffi/src/lib.rs（SIM_FFI_ABI_VERSION、SimCarStatus、sim_race_passes、sim_race_classification）、crates/sim-ffi/include/sim_ffi.h、UE の SimWorker.*、SimRecording.*、RaceSpectatorGameMode.cpp（NoteContactsAndYellows、順位表の埋め込み、ReplayIncidents）、RaceHud.*（FTowerRow）、FieldFinish.h、RaceSpectatorGameModeSeries.cpp、SeriesStore.h、BroadcastReplay.cpp、RaceYellowFlags.cpp、RaceSettings.cpp（字幕の言葉）。
7. 実況: RaceAudio.cpp・RaceAudio.h（FRaceIncidentNote、TakeIncidentNotes、DispatchScored、CastContact）、CommentaryMemory.h、docs/commentary/design-contract.md と design-contract-2.md、docs/commentary-common-gaps.md、docs/screen-match.md、tools/ue_build/README-speech.md、render_race_speech.py（BANNED_ALLOWED）、check_voice_semantics.py、distribution.py の SPEECH_BANK_SIZES。
8. 走行の作業が master に入っていれば: docs/driving/ の Design Contract と結果、そのスイッチ、接触の基準。

## 役割の読み替え（CLAUDE.md の Opus・Sonnet）
- 調べるのも直すのも、この作業をしている自分が行う。
- この作業は CLAUDE.md 2 節の「CRITICAL 原則に触れる変更」（5 節 7 の順位）と「複数サブシステムの契約を変える変更」（sim-core、sim-session、sim-ffi、UE の順位表と結果、実況の決まり）に当たるので、第1段の Design Contract を実装の前に独立した点検に回す。Claude Code なら Opus のサブエージェントに、Codex なら別のセッションかサブエージェントに、Contract と第0段の結果を渡して APPROVED / APPROVED WITH NOTES / REJECTED で答えてもらう。本当の Opus が使えないときはそう書く。第2段〜第5段の報告の前にも、同じ形で点検を受ける。
- 凍結範囲・不変条件・Contract の外に及ぶ変更は、自分で決めずに止まって KJ に聞く。
- コミットは小さく分ける。説明に、何を・なぜ・どう確かめたかを書く。

## 第0段: 棚卸しと、今の接触の数え（何も変えない）
結果は docs/penalty/YYYY-MM-DD/00-inventory.md と contacts-now.csv。数字はスクリプトで出し、出し方も書く。
1. 接触の流れを書く: 物理のどこで組が見つかり、何が残り、何が消えるか。UE がどこで接触を推測し、何に使うか（実況、リプレイ、衝撃の効果、汚れ）。止まった車・スピン・コース外がどこで決まるか（sim-session と UE の両方）。
2. 結果の流れを書く: チェッカーの判定（sim-session の results と UE の FieldFinish）、表示順、差と間隔、結果の画面、シリーズの点。ここで「加算後の正式な結果」をどこに差し込めばよいかの候補を書く。
3. 実況の決まりのうち、ペナルティと責任を禁じている所を全部並べる（文書、BANNED_ALLOWED、check_voice_semantics.py、文の表）。
4. 今の接触の数を、すでにあるログと短い場面から測る。走行の作業が master に入っていれば、その記録を使う。無ければ collision_eval（gt3、road、formula、決めた seed の範囲）を、決めた秒数までだけ走らせる。車ごとの力（last_vehicle_contact）と近さから組を推測した表（UE の推測と同じ方法。第2段の本当の組と比べるため）を作り、1 レースあたりの接触の件数、力の分布（1、10、30、100 kN）、1 周目とそれ以降、クラスごとを出す。この段では sim-core を変えないので、組は推測であることを書く。
5. 第1段で決めることの候補（しきい値、前と後ろの部分の決め方、「寄った」の測り方、ふつうより強い減速の値）と、気になる点を書く。
6. ここで報告して止まる。報告: 1 レースあたりの接触の数と強さ（数字つき）、組が今どこで消えているか、正式な結果を差し込む場所、実況の決まりのどこを変える必要があるか。

## 第1段: 設計（Design Contract）
docs/penalty/YYYY-MM-DD/DESIGN-CONTRACT.md に書き、DECISIONS.md に ADR を 1 つ足す。書いたら独立した点検を受け、報告して止まる。決めること:
1. 出来事の記録の形（「共有する出来事の記録」の形、またはすでにあるもの）。組を残しても物理が 1 ビットも変わらない理由（同じ値を読むだけ、並べ方を変えない、浮動小数の計算を足さない）。1 tick あたりの手間の上限（tickrate で +1% 以内）。
2. 接触 1 件の特徴量の一覧（審判の入力になるもの）: 2 台の番号、始まりと終わりの tick、力の最大、近づく速さの最大、接触点が各車の箱のどこか、当たる前 1 秒の各車の t の変化と減速、並んでいた長さ、どちらが前か（signed_delta_s）、各車が直前 2 秒にスピン・コース外・立て直し中だったか、青旗の状態、1 周目の最初のコーナーの中か、当たってから 10 秒の相手の結果（スピン、コース外、順位の変化、リタイア）。どれも記録から決まり、毎回同じになること。
3. 責任の規則（「KJ が決めること」の 3 の a〜g を、値と式まで書く）と、重さ（4）と、決める時刻（5）。規則ごとに、手で組んだ場面の試験を最低 2 つ（当たる例と当たらない例）。
4. ペナルティの記録の形: PenaltyEvent（決まった tick、車、相手、元の接触の件、種類、秒、当てはまった規則）と、審議中の印（始まりの tick と決まる tick）。RaceSession からの読み出し（例 penalties()、official_result()）と FFI（例 sim_race_penalties、sim_race_official_classification。名前と形はここで決める。今ある関数は変えない）。
5. 正式な結果の決め方（「KJ が決めること」の 9）: 周回数、ゴールのタイム＋加算、同着の扱い、リタイアの扱い、周回遅れの扱い。CLAUDE.md 5 節 7 に書き足す一文は「KJ が決めること」の 9 のとおり（KJ が良いとしたもの。言葉を変えない）。
6. スイッチ: Pb2Config に足す項目（例 incident_log と stewards。stewards は incident_log を要る）。off のとき今と 1 ビットも違わないこと。on でも物理は変わらないこと。製品のプリセットでは off のまま。
7. UE が記録と再生（SimRecording、seek）でずれない仕組み: 出来事とペナルティは tick つきの一覧で受け取り、画面には「見せているフレームの tick までに起きたもの」だけを出す。
8. 画面の形: 順位表の印、帯、結果の画面、シリーズの点、リプレイの字幕それぞれの文字の形、長さの上限、英語と日本語、色（車の色と紛れないこと）、-SimAppNoPenalties。
9. 実況の形: 審議中の文と決定の文（英語 3 通り以上ずつ、苗字の部品とつなぐ）、話す条件（決定が記録にある、映っている）、上限と間隔、接触の一言（CastContact）との関係（同じ接触について続けて言わない）。実況の決まりのうち変える所（「ペナルティは言わない」→「記録にある決定だけは言う」、「責任は言わない」→「決定の理由として記録にある規則だけは言う」）と変えない所（決定のない接触の責任、損傷、故障）。BANNED_ALLOWED と check_voice_semantics.py で確かめる項目。
10. 合格の基準（下の「合格の基準」を、第0段の数字から具体的な値にする）。測る場面と長さ（短い場面を先に）。結果を見てから基準を変えない。
11. 変えないもの: 凍結クレート、接触の力の式と当たり判定の箱、ドライバーの判断、FFI の今ある形、classification() と car_status() の意味、スイッチ off のときのダイジェスト。
12. ほかの作業とぶつかる所と順番（このプロンプトの「走っている作業との関係」を、準備 4 の結果で書き直す）。途中から再開の仕組みに入れる状態の一覧。

## 合格の基準（第1段で具体的な値にする。既定の考え方）
1. スイッチ off: 製品プリセットのダイジェスト 7 種が基準と 1 ビットも同じ。
2. スイッチ on（消化は「ゴールしたタイムに足す」）: 同じ 7 種が 1 ビットも同じ（物理が変わらない）。
3. 組の記録の正しさ: last_vehicle_contact が 0 でない tick のすべてで、その車を含む組が記録にある（100%）。組の力が、物理が使った力と 1 ビットも同じ。第0段の推測の組との違いを数えて書く（推測が間違えていた割合）。
4. 決定性: 同じ seed で 2 回走らせて、出来事の一覧とペナルティの一覧が同じ。ネイティブと WASM で同じ（WASM に出すなら。出さないならそう書く）。penalty_rejudge でログから当て直した結果が、レースの中の判定と全部同じ。
5. 規則の試験: 規則 a〜g と重さのそれぞれに、手で組んだ場面の試験が通る。追突された側（前の車）、横から寄られた側、ラインを守った前の車に、責任が付いた件が 0。
6. 量: Formula・GT3・Road の 5 周のレースで、5 秒以上が平均 0〜3 件、警告が平均 6 件以下（「KJ が決めること」の 7）。
7. 正式な結果: 加算で順位が入れ替わる場面、周回遅れ、リタイア、同着の試験が通る。シリーズの点が正式な結果に合う。
8. 速さ: tickrate で 1 tick の時間が +1% 以内。UE の HUD の p95 が +0.1 ms 以内。
9. 画面: 決めた seed で、順位表の印、帯、結果の画面、リプレイの字幕の画像（英語字幕と日本語字幕）で、文字が切れない・重ならない・記録と一致する（seek のあとも）。
10. 実況: check_voice_semantics.py で、決定の文の前に記録の決定がある（100%）、審議中の文の前に記録の審議がある（100%）、上限と間隔を守る、映っている車の話（screen-match）。決定のない接触で責任を言う文が 0。KJ が聞く確認の束。

## 第2段: 出来事の記録
1. 準備 4 の調べ直し（出来事の記録がほかの作業で master に入っていないか）。入っていれば、作らずに確かめて使い、足りない所だけ足す。
2. Contract のとおりに、crates/sim-core/src/contact.rs で組を残し、world.rs で持って読み出す。力の計算・並べ方・浮動小数の式は 1 文字も変えない。スイッチ off のときは今の道をそのまま通す。
3. crates/sim-session/src/incidents.rs に出来事の記録を作る（接触の件のまとめ、スピン、コース外、止まった、リタイア）。判定に要る特徴量を、1 件ごとに記録する（Contract の 2）。
4. sim-ffi に sim_race_incidents（名前は Contract で決める）を足し、crates/sim-ffi/include/sim_ffi.h も同じに直す。ABI の版を 1 上げる。今ある関数の形は変えない。
5. 道具 crates/sim-session/examples/penalty_review.rs: 決めた場面とレースを走らせ、接触の一覧の CSV（特徴量すべて）を target\penalty-YYYYMMDD\runs\ に書く。
6. 試験: 組の記録が物理の力と同じ、件のまとめ方、off のときの今との一致、on のときの物理の一致、決定性、FFI の関数。
7. 測る: 短い場面（スタートから最初の 2 コーナー、2 台の追い抜き）で合格の基準 3・4、最後に段の一括（Formula・GT3・Road の 5 周を各 4 seed、決めた秒数まで）を 1 回。第0段の推測の組と比べた表。
8. 段の最後（その段の差分が触れたものだけ。cargo test --release の全部・clippy・fmt は CI に任せる。上の「検証の決まり」の 2026-12-28 の改訂）: cargo test --release（既存の失敗は master と同じ 2 件だけ）、clippy、fmt、ダイジェスト 7 種（off と on）、tickrate。独立した点検を受け、報告して止まる。

## 第3段: 審判と正式な結果
1. Contract のとおりに、crates/sim-session/src/stewards.rs に、接触の件の特徴量だけを入力とする純粋な判定の関数（責任、重さ）と、それを時刻どおりに当てはめる部分（審議中、決定、警告の数、ペナルティの記録）を作る。
2. 正式な結果を新しい関数として出す（classification() と car_status() は変えない）。同じコミットで、CLAUDE.md 5 節 7 の末尾に「KJ が決めること」の 9 の一文をそのとおり書き足す（ほかの所は変えない）。sim-ffi に、ペナルティの一覧と正式な結果を返す関数を足す。
3. 道具 crates/sim-session/examples/penalty_rejudge.rs: 第2段の CSV を読み、同じ判定の関数を当て直して判定の一覧を出す。規則の値はここで直して数え直し、レースは走らせ直さない。
4. 試験: 規則 a〜g と重さの場面の試験、正式な結果の試験、off のときの一致、on のときの物理の一致、決定性、当て直しとレースの中の一致。
5. 測る: 第2段の一括のログに当て直して、量（合格の基準 6）と、ラインを守った側に責任が付いていないか（基準 5）を見る。外れたら規則の値を直して当て直す（2 回まで）。そのあと、段の一括（Formula・GT3・Road の 5 周を各 8 seed、決めた秒数まで）を 1 回走らせ、レースの中の判定を確かめる。
6. 判定の一覧を KJ が見られる形にする: target\penalty-YYYYMMDD\rulings\ に、レースごとの判定の一覧（CSV と読みやすい表）と、5 秒以上の件それぞれについて「どの seed・何 tick から何秒」を見ればよいかの表を置く（第4段で UE が使えるようになったら、その場面の短い動画を足す）。
7. 段の最後（その段の差分が触れたものだけ。cargo test --release の全部・clippy・fmt は CI に任せる。上の「検証の決まり」の 2026-12-28 の改訂）: cargo test --release、clippy、fmt、ダイジェスト 7 種（off と on）。独立した点検を受け、報告して止まる。報告に、クラスごとの件数の表（警告、5 秒、10 秒、責任なし）、規則ごとの件数、怪しい件の例を入れる。

## 第4段: 画面
1. 準備 4 の調べ直し（最適化とパネルの作業が、同じ UE のファイルを master の外で変えていないか）。変えていれば止まる。
2. SimWorker で、新しい DLL ならペナルティと出来事と正式な結果を読む（古い DLL なら今の推測のまま、ペナルティの表示なし）。記録と再生で、見せているフレームの tick までのものだけを使う。
3. 順位表の印、帯、結果の画面（加算後の順位、元のゴール順、加算の秒）、シリーズの点（正式な結果で付ける）、リプレイの字幕を作る。字幕の言葉の設定に合わせる。NoteContactsAndYellows は、新しい DLL のときは推測をやめ、記録の組を使う（実況とリプレイの接触の相手が正しくなる）。-SimAppNoPenalties と docs/simapp-options.md、tools/list_simapp_options.py。
4. 確かめ: UE のビルド、決めた seed（第3段で 5 秒以上が出た seed）で、各表示の画像（英語・日本語）、-SimAppScript でその場面を自動で撮る。seek して戻ったときに印が正しいこと。HUD の速さ。KJ が見る画像の束と、第3段の判定の一覧の 5 秒以上の件の短い動画を target\penalty-YYYYMMDD\screens\ と rulings\ に置く。
5. 独立した点検を受け、報告して止まる。

## 第5段: 実況
1. 準備 4 の調べ直し（車の音の作業が master に入ったか）。入っていなければ、文の表と音声の生成までにして、RaceAudio の変更の前で止まる。
2. 実況の決まりを Contract のとおりに直す（docs/commentary/design-contract-2.md、docs/commentary-common-gaps.md、render_race_speech.py の BANNED_ALLOWED は、ペナルティの文の種類だけに「penalty」などの語を許す）。
3. 文の表: 審議中の文と決定の文を、英語と日本語字幕で書く。架空の言葉だけを使い、責める言い方・からかう言い方は避ける。check_voice_semantics.py の自己試験に、合格と不合格の例を足す。
4. 音声を事前に作る（Kokoro → 放送の声は Chatterbox。文面のハッシュのキャッシュで既存の文は作り直さない）。distribution.py の SPEECH_BANK_SIZES を直す。素材の印があれば従う。
5. RaceAudio に、審議中と決定の話題を、話す価値で選ぶ仕組み（DispatchScored）の候補として足す。上限と間隔、接触の一言と続けない決まり、screen-match、-SimAppNoPenalties で消えることを Contract のとおりにする。
6. 確かめ: 決めた seed の 5 周レースを GT3 と Road で各 2 本だけ、ログ（voice_cast など）を残して走らせ、check_voice_semantics.py で合格の基準 10 を確かめる。KJ が聞く束（ペナルティの文が入った場面ごとの短い音声と字幕）を target\penalty-YYYYMMDD\listen\ に置く。
7. 独立した点検を受け、報告して止まる。

## 第6段: 全体の確認
1. このうち差分が触れたものだけ（cargo test --release の全部・clippy・fmt は CI）: ダイジェスト 7 種（off と on）、cargo test --release の全部、clippy、fmt、WASM とネイティブの一致（tools/race_digest_wasm.mjs と race_digest。できないときはそう書く）を 1 回。
2. スイッチ on（走行の作業のスイッチも on と off の両方）の一括の測定を 1 回: Formula・GT3・Road の 5 周を各 8 seed、GT3 と Road の 8 周を各 4 seed、雨を各 2 seed。量と規則ごとの件数の表。
3. UE のビルドと、作業フォルダ用のパッケージ（target\app1\package_*。ショートカットは変えない）で、決めた seed の 5 周を 1 本、画面と実況と結果の画面とシリーズの点が出ることを確かめる。
4. 結果の文書 docs/penalty/YYYY-MM-DD/RESULTS.md、HANDOFF.md の節（「ペナルティと SC はシミュレーター側の対応が先」の注記を、この作業でできた所に合わせて直す）、TODO.md（残り、KJ が決めること、途中から再開の仕組みに入れる状態）。
5. 報告して止まる。製品のプリセットで on にするかは KJ が決める。CLAUDE.md 5 節 7 に一文が書き足されていることを確かめて報告に書く。

## 各段の報告の書き方
- 最初に、その段で分かったこと・できたことを 2〜3 行。次に、合格の基準の表（値と合否）、走らせた回数と時間、変えたファイル、残りの気になる点、KJ に決めてほしいこと（あれば、選択肢と既定）。
- 不合格や緩めた基準があれば、はっきり書く。
- 報告は docs/penalty/YYYY-MM-DD/ の段ごとのファイルにも残し、作業ブランチにコミットする。
```

## 作ったときの調べ
- 調べたのは origin/master `8b4b8918`（2026-12-26）。接触の計算は `crates/sim-core/src/contact.rs`、レースの記録と結果は `crates/sim-session/src/lib.rs`、UE の接触の推測は `RaceSpectatorGameMode.cpp` の `NoteContactsAndYellows`、実況の決まりは docs/commentary/design-contract-2.md と docs/commentary-common-gaps.md。走行ロジックのプロンプトは `driving-prompt-2026-12-25` の docs/driving/REBUILD-PROMPT-DRIVING.md（接触の基準は score が基準の 1.2 倍以内）。
- セーフティカーと黄旗のプロンプト（下書き PR #95、`safety-car-prompt-2026-12-26` の docs/safety-car/SAFETY-CAR-PROMPT.md）が決めた出来事の記録（`crates/sim-session/src/incidents.rs` の `IncidentLog`）に名前を合わせた。接触の種類と、その材料の `ContactPair`（sim-core）と FFI の `sim_race_incidents` は、このプロンプトが足す分。
