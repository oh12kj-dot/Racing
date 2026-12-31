# セーフティカーと黄旗のプロンプト（事故や止まった車で、追い越し禁止・速度制限・隊列走行に切り替える）

2026-12-26 作成。KJ の依頼「2,3,4のプロンプトを作成して」のうち 2（提案「セーフティカーと黄旗: 事故や止まった車があると、追い越し禁止や隊列走行に切り替わり、差が詰まって終盤が面白くなる」）。Claude Code、Codex、そのほかのコーディング用 AI のどれに貼っても同じように動く共通版（ツールごとの版は作らない）。このプロンプト自体はまだ実行していない。

同じ日に頼まれた 3（接触の判定とペナルティ）と 4（タイヤと燃料の作戦）は別のプロンプトになる。3 つが同じ「出来事の記録」を使えるよう、名前と置き場所をこのプロンプトで決めておく（下の「ほかのプロンプトと共有するもの」）。

## これは何か
今の Racing には、**その場所だけの黄旗（局所の黄旗）はもうある**。
- 走り: コースの上でリタイアした車（`sim-session` の hazard の旗）とスピンして戻ろうとしている車（`incident_flags`）があると、ほかの車はその前後で速度を落とし（区間の目安の速さの 0.85 倍）、その区間では抜かず、止まった車の横を通り抜ける（docs/stopped-car-on-track.md の契約と修正 1〜4）。止まった車は 120 秒後に撤去される。
- 画面: UE の `RaceYellowFlags` が、記録の中で止まっている車を見つけ、手前のマーシャルが黄旗を振り、順位表に YELLOW の帯を出す。これは**表示だけ**で、レースの計算とは別に自分で判定している。
- 実況: 止まった車ごとに 1 回、黄旗の一言（`CastYellow`）。

**コース全体を止める仕組み（フルコースイエローとセーフティカー）は無い。** `sim-race` の `RaceState` に `SafetyCar` と `RedFlag` の名前だけがあり、どこからも入れない。しかも名前だけの今の決まりでは、`SafetyCar` の間は**全車をその場で止める**（`is_held`）、**ピットの期限が止まる**（`race_runs`）。そのまま使うと壊れるので、設計で扱いを決める必要がある。

このプロンプトは、KJPC の AI に次を作らせる。

1. 今の黄旗・リタイア・撤去・ピット・青旗・画面・実況の仕組みを全部数え、今のレースで「コース全体を止めるべき出来事」がどれくらい起きているかを、残っているログから数える（何も変えない）。→ 止まる
2. 設計: どの出来事でフルコースイエロー（以下 FCY）かセーフティカー（以下 SC）か、その間の走り方（速度、追い越し禁止、隊列）、再開の仕方、SC の車をどう表すか、画面と実況、合格の基準。独立した点検を受ける（凍結クレート `sim-driver` を変えるので必須）。→ 止まる
3. レース管理: 出来事の記録と、FCY / SC の状態の切り替え。最初は「走りは変えず、出すべき時を記録するだけ」の形で、短い場面で確かめる。→ 止まる
4. 走り: FCY の速度制限と追い越し禁止、SC の後ろの隊列、再開（スイッチの後ろ。切れている間は製品プリセットのダイジェスト 7 種が 1 ビットも変わらない）。→ 止まる
5. 画面: SC の車、全部のマーシャルの黄旗、上の帯と順位表の印、カメラ。→ 止まる
6. 実況と場内放送: 「FCY です」「SC が入ります」「SC はこの周で戻ります」「レース再開」。→ 止まる
7. 全体の確認を 1 回（差分が触れたものだけ。10 分を超える確認は、見込みの時間を書いて KJ の「はい」のあと）。製品の設定で有効にするのは KJ が言ってから。→ 止まる

push、PR、マージ、配布版の更新は KJ が言うまでしない。

## 走っている作業との関係と、貼る時期
- **走行ロジック（PR #87 のプロンプト、KJPC で作業中）**: `crates/sim-driver/**`、`crates/sim-core/src/world.rs`、`rejoin.rs` を World のスイッチの後ろで変えている。このプロンプトの第3段は `sim-driver` に「コース全体の指示」を受け取る口を足し、`world.rs` からそれを渡すので、**同じファイルを触る**。だから **走行の作業が master に入ってから貼る** のがよい（製品でそのスイッチが切れたままでも構わない）。早く貼った場合は、AI が準備で気づき、第0段と第1段（読むだけと文書だけ）まで進めて止まって聞く。
- **途中から再開する仕組み（PR #91 のプロンプト、未実行）**: `sim-session` の `lib.rs`、`world.rs`、`drive_review` を変える。先に master に入っていれば、短い場面の測定に使う（事故の少し前から始められる）。その場合、FCY / SC の状態と出来事の記録も保存・復元の対象に入れる（第2段）。入っていなければ、今ある `schedule_retire`（決めた tick で車をリタイアさせる仕組み）で、事故の場面をレースの初めのほうに作って短く走らせる。**できればこちらを先に入れてから貼る**と、確かめが安く済む。
- **最適化（PR #88、KJPC で作業中）**: `RaceSpectatorGameMode` を分け、CI の点検を足す。第4段（画面）は、最適化が master に入ってから行う。入っていなければ止まって聞く。速さを測っている最中に UE のビルドやレースを回さない。
- **順位表の下のパネルの作り直し（PR #92）**: `RaceHud.*`、`SimWorker`、`SimRecording` を変える。第4段の前に入っていればそれに合わせ、入っていなければ同じ所を変える前に止まって聞く。
- **車の音（PR #85、KJPC で作業中）**: `RaceAudio.*` を変える。第5段（実況）は音の作業が master に入ってから行う。入っていなければ文の表と音声の生成までにして止まる。
- **ドライバーの個性（PR #93）**: `sim-session` の能力値を作る所と `RaceAudio` を変える。ぶつかる所は少ないが、準備で確かめる。
- **接触の判定とペナルティ、タイヤと燃料の作戦（同じ日に書かれている別のプロンプト）**: 下の「ほかのプロンプトと共有するもの」に従う。
- **F1（PR #71）**: 車の見た目だけなので、ぶつからない。

### ほかのプロンプトと共有するもの
- **出来事の記録**: `crates/sim-session/src/incidents.rs` に `IncidentLog`（読むだけの記録。tick ごとの出来事: コースの上で止まった・リタイアした、スピンして戻ろうとしている、コース外で動けない、2 台の接触。どれにも tick、車、s、t を付ける）。**3 つのプロンプトのうち先に KJPC で実行されたものが作り、あとのものは出来事の種類を足すだけ**にする（今ある種類と順番は変えない、別の判定を二重に作らない）。World に書き戻さないので、スイッチが切れている間のダイジェストは変わらない。このプロンプトが使うのは、止まった・リタイア・スピンの種類。接触の種類はペナルティのプロンプトの持ち分。
- **コース全体の状態**: 作戦の側（`StrategyAi`）には、読むだけの入力として「今 FCY / SC か」を渡す口だけを作る。作戦の判断（SC の間に安くピットに入る、など）は変えない。それは作戦のプロンプトの持ち分。

## このプロンプトが触るファイル
- 変える:
  - `crates/sim-race/src/`（新しく `neutral.rs` などにコース全体の状態の切り替えを置く。`state.rs` の `SafetyCar` の扱いは Contract で決める。`pit.rs` と `blue_flag.rs` は FCY / SC の間の決まりだけ）
  - `crates/sim-session/src/lib.rs`（配線とスイッチ）、新しく `crates/sim-session/src/incidents.rs`（上の共有の記録）、`examples/`（短い場面の確認の道具）
  - `crates/sim-core/src/world.rs`（コース全体の指示を Driver に渡す口だけ。`set_track_hazards` と同じ形）
  - `crates/sim-driver/**`（**凍結クレート**。指示を受け取ったときだけ通る道。CLAUDE.md 2 節の独立した点検が要る）
  - `crates/sim-ffi/src/lib.rs` と `include/sim_ffi.h`（状態を返す関数を足すだけ。今ある関数と構造体の形は変えない）
  - UE: `SimWorker.*`、`SimRecording.*`（フレームごとに状態を残す）、新しく `RaceSafetyCar.*`（SC の車の表示）、`RaceYellowFlags.*`、`RaceHud.*`、`RaceSpectatorGameMode*`（最適化のあとの分け方に合わせる）、`RaceDirector*`（カメラ）、`RaceAudio.*`、`RaceVenuePA.*`
  - `tools/ue_build/`（`render_race_speech.py`、`render_venue_pa.py`、`check_voice_semantics.py`、`distribution.py`）、`docs/simapp-options.md`、`tools/list_simapp_options.py`、`DECISIONS.md`（ADR 1 つ）、`docs/safety-car/`、試験
- 触らない: `crates/sim-vehicle/**`、車の諸元（`assets/vehicles/*.spec.json`）、コースと走行ライン、当たり判定の箱、今の局所の黄旗の走り（docs/stopped-car-on-track.md の契約。読むだけで、使い回す）、FFI の今ある形。

## 段の一覧
- 準備: 作業フォルダ `build\wt-safety-car-YYYYMMDD` とブランチ `safety-car-YYYYMMDD` を origin/master から作り、ほかの作業を調べる（本体のフォルダは変えない）
- 第0段: 棚卸しと、今のレースで起きている出来事の数（何も変えない） → **止まる**
- 第1段: Design Contract と ADR、独立した点検 → **止まる**
- 第2段: レース管理（出来事の記録、状態の切り替え。走りはまだ変えない） → **止まる**
- 第3段: 走り（FCY、SC の隊列、再開） → **止まる**
- 第4段: 画面 → **止まる**
- 第5段: 実況と場内放送 → **止まる**
- 第6段: 全体の確認 1 回 → **止まる**（製品で有効にするのは KJ が言ってから）

## 渡し方
1. KJPC で、使うコーディング用 AI を Racing の作業フォルダ（いつものもの、`C:\AI\App_Dev\Racing`）で起動する。AI は自分で作業フォルダ `build\wt-safety-car-YYYYMMDD` を作り、そこで作業する（本体のフォルダのブランチは切り替えない）。
2. 下の「プロンプト」の節の中身（```text から ``` の間）を、最初のメッセージとしてそのまま貼る。貼り付け用のファイル（SAFETY-CAR-prompt.txt）は同じ中身。
3. 各段のあとで止まって報告するので、読んで「続けて」と答える。止まらずに進めたいときは、貼るときに「止まらずに最後まで」と書き足す（ほかの作業とぶつかる所では、それでも止まる）。
4. 第4段〜第6段は UE のビルドと音声の生成が要るので、GPU と UE が使える KJPC で行う。

## 渡す前に KJ が決めること（決めなければ下の既定で進む）
既定は、このリポジトリが実際の基準にしている GT ワールドチャレンジ・スプリント（`pb2_acceptance.rs` の出典）に近い形にしている。
1. **使う仕組み**: 既定は 3 段。局所の黄旗（今のまま）、FCY（コース全体で 80 km/h の上限と追い越し禁止）、SC（SC の車の後ろに隊列）。バーチャルセーフティカー（区間ごとの基準タイムを守る方式）は使わない。赤旗（レースを止める）も作らない。
2. **出す条件**:
   - 局所の黄旗のまま: スピンして戻ろうとしている車、コースの外（グラベルなど）で止まった車。今と同じ。
   - FCY: 1 台がコースの中（走行ラインの通れる幅の中）でリタイアして止まり、撤去が要るとき。止まってから 3 秒で出す。撤去が終わったら解除。
   - SC: 撤去が要る車が同時に 2 台以上のとき、または止まった車の体が走行ラインの上にかかっているとき（走行ラインから車幅の半分 + 1 m 以内）、または FCY の間にもう 1 台止まったとき。
   - 出さないとき: 首位が最終周に入ったあと（局所の黄旗だけにする）、スタートから 10 秒の間（グリッドの発進は出来事にしない。表示と同じ）。
3. **FCY の走り方**: 出す 5 秒前に予告（画面と実況）、その間に減速して、予告が終わったら 80 km/h を上限にする（ピットレーンはピットの制限速度のまま）。予告の時点から追い越し禁止（ピットに入る車、リタイアした車、遅い車を局所の黄旗の決まりで抜くのは除く）。解除は全部同時に（「FCY 解除まで 5 秒」の予告のあと、全周で緑）。
4. **SC の走り方**: SC はピット出口から出て、首位の前に入る。首位が SC に追いつくまでの間は FCY と同じ決まり（速度の上限と追い越し禁止）。SC の速さは走行ラインの目安の速さの 60%、上限 160 km/h。各車は前の車から 10 台分以内につく。
5. **SC が戻る時期と再開**: 撤去が終わり、走っている車が全部隊列に入った周の終わりに戻る（その周の初めに「SC はこの周で戻ります」）。最低でも SC の後ろで 1 周。再開は走りながら（ローリング）: SC が最後のコーナーの手前でライトを消してピットに入り、首位がペースを決め、コントロールライン（S/F）を越えてから追い越しを許す。
6. **周回の数え方**: FCY と SC の間も周回は数える（レースを延ばさない）。そのまま最終周になれば、FCY / SC のままチェッカーを受ける。
7. **周回遅れの車**: 前に出してもらわない（その場で隊列に入る）。FCY / SC の間は青旗を出さない。
8. **ピット**: FCY / SC の間もピットレーンは開いている。ピットの期限（周回で決まる窓）も止めない（今の `SafetyCar` の「期限が止まる」決まりは使わない）。ピットから出た車は隊列の後ろにつく。SC の間に入るかどうかの作戦は変えない（作戦のプロンプトの持ち分）。
9. **SC の車**: レースの計算の中では「当たり判定の無い、決まった速さで進む先導の点」として表す（物理の車を 25 台目として足さない）。画面ではその点に車を描く。描く車は、プロジェクトにすでにあるロードカーの 1 台を、白か銀の地に「SAFETY CAR」の文字とオレンジの屋根のライトの、架空の塗り分けにする。実在のシリーズや会社のロゴ、実在の SC の塗り分けは使わない。
10. **画面**: 上に「FULL COURSE YELLOW」「SAFETY CAR」「SC IN THIS LAP」「GREEN」の帯（字幕の設定で日本語も）、順位表に FCY / SC の印、全部のマーシャルが黄旗を振る（SC のときは SC の板も）、SC の車の屋根のライトが点滅、カメラは SC が出る所と再開を映す。起動オプション `-SimAppNoSafetyCarDisplay` で表示だけを消せる（走りは変わらない）。試すときは `-SimAppSafetyCar` でレースの計算の側を on にする（製品の既定は off）。
11. **実況と場内放送**: FCY / SC が出たとき、SC がこの周で戻るとき、再開のときに一言ずつ（英語の声と日本語字幕、場内放送は今の場内放送の声）。レースの計算の記録にその出来事があるときだけ話す。原因（誰のせいか、故障か）は言わない。
12. **頻度の目安**: 実際の基準（`pb2_acceptance.rs`、24 台に直して 1 レースあたり平均 1.15 回、多くて 1.7 回）と比べて報告する。合わせるために事故を増やしたり減らしたりはしない。
13. **止まる所**: 既定は各段のあと（7 回）。
14. **製品で有効にする時期**: 第6段のあと、KJ が言ったとき。それまでは製品のプリセットでスイッチを切ったまま master に入れてよい（ダイジェストは変わらない）。

## リポジトリで確かめた前提（2026-12-26、origin/master `8b4b8918`）
- **レースの状態**: `crates/sim-race/src/state.rs` の `RaceState` に `SafetyCar`・`RedFlag` が定義だけある（「Phase 3 では遷移させない」）。`allowed()` はどちらへの遷移も許さない。`is_held()` は `SafetyCar` / `RedFlag` で**全車を保持**、`race_runs()` は `Green` と `Finished` だけ true なので、`SafetyCar` ではピットの期限が止まる（`PitControl::update_running`）。`crates/sim-race/tests/state.rs` がこの「到達できない」ことを確かめている。
- **局所の黄旗（走り）**: `RaceSession::update_track_hazards`（リタイアした車がコースの中なら hazard、止まったら保持、`RECOVERY_TICKS` 7200 tick = 120 秒で撤去、止まらなければ `STOP_TIMEOUT_TICKS` 2700 tick = 45 秒で撤去）、`track_incidents`（スピンして REJOIN 中でコースの中の車。`Pb2Config::incident_flags`、製品プリセットは on）。`World::set_track_hazards` / `set_track_incidents` で Driver へ。Driver 側の決まりは docs/stopped-car-on-track.md（区間の速さ 0.85 倍、区間の中では抜かない、隊列の速さの決まり、止まった車の横を通る）。
- **局所の黄旗（画面）**: `ue/Source/RaceSpectator/RaceYellowFlags.*`。記録の中で 2.5 m/s 未満が 0.75 秒続いた車（リタイアは即）、手前 15 m 以上のマーシャル（330 m から 260 m おき、ピットの建物の所は除く）、`RaceHud` の YELLOW の帯。「表示だけ。FCY も減速も無い」。`-SimAppNoYellowFlags`。
- **実況**: `RaceAudio` の `CastYellow`（止まった車ごとに 1 回）。`render_race_speech.py` と `render_venue_pa.py` の `BANNED` に "safety car"、"yellow"、"flag" があり、`BANNED_ALLOWED` で `CastYellow` だけ許している。実況の契約（docs/commentary/design-contract-2.md、docs/commentary-common-gaps.md 3 行目）は「SC とペナルティはレースの計算に無いので言わない」。
- **FFI**: ABI 4。レースの状態や旗を返す関数は無い。`SimCarStatus::run_state`（走行中・リタイア・撤去）だけ。
- **ピットレーン**: `sim-track` の `PitLaneDef`（入口、制限区間、出口の s）。
- **青旗**: `sim-race` の `blue_flag.rs`、`sim-session` の配線（ピット中の車は外している）。
- **実際の基準**: `crates/sim-core/tests/pb2_acceptance.rs` の 832 行目あたり。2026 年の GT ワールドチャレンジ・ヨーロッパ・スプリントの 10 レースで SC と FCY が 9 レースで 18 回、24 台に直して 1 レースあたり平均 1.15 回、多くて 1.7 回。
- **短い場面の材料**: `RaceSession::schedule_retire(car, tick)`、docs/stopped-car-on-track.md の場面 F0（青山リンク、seed 0x6C0A0051、車 5 を tick 7200 でリタイア）と FA / FB / FC。`examples/drive_review.rs`（CSV）、`collision_eval.rs`、`incident_eval.rs`、`passes.rs`。
- **コース**: 青山リンク 4139 m。80 km/h なら 1 周およそ 3 分。
- **CI**: 既知の 2 件（`paired_handover_keeps_a_real_shoulder_open`、`formula_narrow_outward_wall_can_recover_when_clear`）は手元の `cargo test --release` では失敗のまま。CI は PR #90（2026-12-26）から、この 2 件を `tools/known-failing-tests.txt` で数えずに緑になる。新しい失敗が無いことで判定する。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）に、フルコースイエロー（以下 FCY）とセーフティカー（以下 SC）を入れてください。事故や止まった車があると、コース全体が追い越し禁止・速度制限・隊列走行に切り替わり、再開で差が詰まった状態から競り合う、という形です。この KJPC で作業し、対象は今の origin/master です。

今のコードには、その場所だけの黄旗（局所の黄旗）がもうあります。走りの側は、コースの上でリタイアした車とスピンして戻ろうとしている車の前後で、ほかの車が減速し、抜かず、横を通り抜けます（crates/sim-session/src/lib.rs の update_track_hazards と track_incidents、docs/stopped-car-on-track.md）。画面の側は、UE の RaceYellowFlags が記録から止まった車を見つけてマーシャルに黄旗を振らせますが、これは表示だけで、レースの計算とは別に判定しています。コース全体を止める仕組みはありません。crates/sim-race/src/state.rs の RaceState に SafetyCar と RedFlag の名前だけがあり、どこからも入れず、しかも SafetyCar の間は全車をその場で保持し（is_held）、ピットの期限を止める（race_runs）決まりになっています。この作業では、局所の黄旗の走りはそのまま使い、その上にコース全体の状態を足します。

進め方は次のとおりです。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。各段の終わりで報告を書いて止まり、KJ が「続けて」と言ったら次の段へ進みます。KJ が「止まらずに最後まで」と言ったら、第6段の報告まで続けます（止まる条件に当たったら、そこで止まります）。
- 準備: 作業フォルダとブランチを作り、走っているほかの作業を調べる（本体のフォルダは何も変えない）。
- 第0段: 棚卸しと、今のレースで起きている出来事の数（何も変えない）。→ 止まる
- 第1段: 設計（Design Contract）と独立した点検。→ 止まる
- 第2段: レース管理。出来事の記録と FCY / SC の状態の切り替え。走りはまだ変えず、「出すべき時」を記録するだけ。→ 止まる
- 第3段: 走り。FCY の速度制限と追い越し禁止、SC の後ろの隊列、再開（スイッチの後ろ）。→ 止まる
- 第4段: 画面（SC の車、全部のマーシャルの黄旗、帯と順位表の印、カメラ）。→ 止まる
- 第5段: 実況と場内放送。→ 止まる
- 第6段: 全体の確認を 1 回（差分が触れたものだけ。10 分を超える確認は、見込みの時間を書いて KJ の「はい」のあと）。→ 止まる

## KJ が決めること（既定値。KJ が書き換えていなければこのとおりに進める）
既定は、このリポジトリが実際の基準にしている GT ワールドチャレンジ・スプリント（crates/sim-core/tests/pb2_acceptance.rs の出典）に近い形です。
1. 仕組みは 3 段: 局所の黄旗（今のまま）、FCY（コース全体で 80 km/h の上限と追い越し禁止）、SC（SC の車の後ろに隊列）。バーチャルセーフティカー（区間ごとの基準タイム）と赤旗は作らない。
2. 出す条件:
   - 局所の黄旗のまま: スピンして戻ろうとしている車、コースの外（走行ラインの通れる幅の外）で止まった車。今と同じ。
   - FCY: 1 台がコースの中でリタイアして止まり、撤去が要るとき（今の hazard の旗が立ち、保持が始まった車）。止まってから 3 秒で出す。その車が撤去されたら解除に進む。
   - SC: 撤去が要る車が同時に 2 台以上のとき、止まった車の体が走行ラインから車幅の半分 + 1 m 以内にかかっているとき、FCY の間にもう 1 台止まったとき。
   - 出さない: 首位が最終周に入ったあと（局所の黄旗だけ）、Green から 10 秒の間。
3. FCY の走り方: 5 秒前に予告し、その間に減速、予告が終わったら 80 km/h を上限にする（ピットレーンはピットの制限速度のまま）。予告の時点から追い越し禁止。ただし、ピットに出入りする車、リタイアした車、局所の黄旗の決まりで止まった車の横を通ることは除く。解除は全周同時（5 秒前に予告して緑）。
4. SC の走り方: SC はピット出口から出て首位の前に入る。首位が SC に追いつくまでは FCY と同じ決まり。SC の速さは走行ラインの目安の速さの 60%、上限 160 km/h。各車は前の車から 10 台分以内につく。
5. SC が戻る時期と再開: 撤去が終わり、走っている車が全部隊列に入った周の終わりに戻る（その周の初めに「この周で戻る」を出す）。最低でも SC の後ろで 1 周。再開はローリング: SC は最後のコーナーの手前でライトを消してピットに入り、首位がペースを決め、コントロールライン（S/F）を越えてから追い越しを許す。
6. FCY / SC の間も周回は数える。最終周になれば FCY / SC のままチェッカー。
7. 周回遅れの車は前に出してもらわない。FCY / SC の間は青旗を出さない。
8. FCY / SC の間もピットレーンは開いていて、ピットの期限（周回の窓）も止めない。ピットから出た車は隊列の後ろにつく。作戦の判断は変えない。
9. SC の車は、レースの計算の中では「当たり判定の無い、決まった速さで進む先導の点」として表す（25 台目の物理の車にしない）。画面ではその点に、プロジェクトにすでにあるロードカーの 1 台を、白か銀の地に「SAFETY CAR」の文字とオレンジの屋根のライトの架空の塗り分けで描く。実在のシリーズや会社のロゴ、実在の SC の塗り分けは使わない。
10. 画面: 上の帯「FULL COURSE YELLOW」「SAFETY CAR」「SC IN THIS LAP」「GREEN」（字幕の設定が日本語なら日本語も）、順位表の FCY / SC の印、全部のマーシャルの黄旗（SC のときは SC の板も）、SC の屋根のライトの点滅、SC が出る所と再開のカメラ。-SimAppNoSafetyCarDisplay で表示だけを消せる。試すときは -SimAppSafetyCar でレースの計算の側を on にする（製品の既定は off）。
11. 実況と場内放送: FCY / SC が出たとき、SC がこの周で戻るとき、再開のときに一言ずつ。英語の声と日本語字幕、場内放送は今の場内放送の声。レースの計算の記録にその出来事があるときだけ話し、原因（誰のせいか、故障か）は言わない。
12. 頻度は実際の基準（24 台に直して 1 レースあたり平均 1.15 回、多くて 1.7 回）と比べて報告する。合わせるために事故を増やしたり減らしたりしない。
13. 止まる所は各段のあと。
14. 製品のプリセット（Pb2Config::app、app_gt3、app_road、app_road_laps）で on にするのは、第6段のあと KJ が言ったときだけ。それまではスイッチを切ったまま master に入れられる形にする。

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
2. 走らせた回は target\safety-car-YYYYMMDD\runs\<連番>_<名前>\ に、引数、コミット、ログ、CSV（tick ごとのコース全体の状態、各車の速さ・s・t・順位、SC の点の位置、出来事の記録）を残し、runs\index.csv に 1 行足す。あとで一部を見たいときは、まずこのログを読む。一部を見るためだけにレースを走らせ直さない。
3. 確かめはまず短い場面で行う。途中から再開する仕組み（PR #91 のプロンプトが作るもの）が master に入っていれば、事故の少し前から始める。無ければ schedule_retire で、事故をレースの初めのほう（たとえば 1 周目の途中）に作り、再開から 1 周あとまでで打ち切る。フルレースの一括の測定は、全部の段が終わって master に入れる前に 1 回だけ。長いので、見込みの時間を書いて KJ の「はい」のあと。
4. 測っている値が外れたら、その時点で打ち切る。残りは走らせない。
5. 製品プリセットのダイジェスト 7 種（下の「言葉の意味」）は、その段の差分がレースの計算か assets に触れたときだけ、段の終わりに 1 回。cargo test --release の全部は KJPC で回さず、CI に任せる。
6. ゲートは緩めない。ダイジェストの完全一致、見た目の確認、耳での確認を省かない。
7. 報告に、走らせた回数と時間（フルレース、短い場面、打ち切り、ログで済ませた回数）を書く。

## 言葉の意味
- 局所の黄旗: 今ある、その場所だけの黄旗（hazard の旗と incident の旗）。
- FCY: コース全体の速度上限と追い越し禁止。SC: SC の点の後ろの隊列。まとめて「中立化」と呼ぶ。
- SC の点: レースの計算の中の、当たり判定の無い先導の位置（s、t、速さ）。決まった式で tick ごとに進み、乱数を使わない。
- 隊列に入った: 前の車（先頭は SC の点）から、決めた距離（既定 10 台分）以内に、決めた時間続けて走っている。
- 追い越し: 順位（(laps_completed, s) の辞書順。CLAUDE.md 5 節 7）が入れ替わること。ピットに出入りする車、リタイアした車、撤去された車との入れ替わりは別に数える。
- 出来事の記録: crates/sim-session/src/incidents.rs の IncidentLog（下の「ほかの作業と共有するもの」）。
- 製品プリセットのダイジェスト 7 種: master にある docs/audit/2026-12-21/audit_digest.rs.txt を crates/sim-session/examples/audit_digest.rs に一時的に写し、`cargo run --release -p sim-session --example audit_digest -- <case> <ticks>` を app5 30000、gt3_5 30000、gt3_5_rain 30000、gt3_8 48000、legacy 9000、road 30000、road_rain 30000 で取ったもの。基準のコミットと各段の最後で取る。中立化のスイッチが off の間は 1 ビットも違わないこと。写したファイルは終わったら消し、コミットしない。

## ほかの作業と共有するもの
- 出来事の記録は crates/sim-session/src/incidents.rs の IncidentLog に置く。tick ごとの出来事（コースの上で止まった・リタイアした、スピンして戻ろうとしている、コース外で動けない、2 台の接触）に、tick、車、s、t を付ける。読むだけの記録で、World に書き戻さない。同じ日に書かれた「接触の判定とペナルティ」「タイヤと燃料の作戦」のプロンプトも同じ名前を使う約束になっている。準備のとき、origin/master かほかの作業ブランチにもうこのファイルがあれば、それを使い、種類を足すだけにする（今ある種類と順番は変えない、別の判定を二重に作らない）。無ければこの作業が作る。名前の違う似たもの（接触の記録など）が先にできていたら、作る前に止まって聞く。
- 作戦の側（StrategyAi）には「今 FCY / SC か」を読むだけの入力として渡す口を作るが、作戦の判断は変えない。

## 絶対にしないこと（KJ が言うまで）
- GitHub への push、PR の作成・更新・マージ、ブランチの削除。ローカルの master を変えること。
- 配布版（dist\）、デスクトップのショートカット、reflect_to_desktop.ps1。package_app.ps1 は作業フォルダの検証用の出力（target\app1\package_*）にだけ使い、ショートカットを変えない。
- crates/sim-vehicle/**、車の諸元（assets/vehicles/*.spec.json）、コース、走行ライン、当たり判定の箱。
- crates/sim-driver/** を、第1段の Contract と独立した点検の前に変えること。変えるのは中立化の指示があるときだけ通る道で、指示が無いときの計算は 1 文字も変えない。
- 今の局所の黄旗の走り（docs/stopped-car-on-track.md の契約）の値や決まりを変えること。使い回すのはよい。
- FFI の今ある関数と構造体（SimRaceSetup、SimCarStatus ほか）の形を変えること。足すのは新しい関数だけ。
- AI に Transform / Position / Velocity を直接書かせること（CLAUDE.md 5 節 1）。SC の点は車ではないので位置を式で進めてよいが、本物の車の位置・速さ・状態は書き換えない。速度の上限は Driver の判断（ペダル）を通して守らせる。
- 乱数で中立化を出すこと、時刻に頼ること（5 節 3・5）。出す・戻すは、レースの計算の状態から決まるようにする。
- 実況で、記録に無い出来事や原因（誰のせいか、故障、ペナルティ）を語ること。実在のシリーズ、会社、SC の塗り分けを思わせる表示。
- 準備で見つけた「ほかの走っている作業が変えているファイル」の変更（止まる条件を見る）。
- ほかのセッションの作業フォルダを消す・動かす・ブランチを切り替えること。本体のフォルダのブランチを切り替えること。KJ のコミットしていない変更の stash・破棄・コミット。
- 新しい外部のクレートやソフトを入れること。要るなら止まって聞く。
- 自分が起動していないプロセスを止めること。

## 止まる条件（止まって KJ に報告し、返事を待つ）
- コミットしていない変更が本体にある、作業フォルダが作れない、fetch が失敗した。
- 準備 4 で、走行ロジックの作業（driving-v2-* など）が origin/master にまだ入っておらず、crates/sim-driver/ か crates/sim-core/src/world.rs を変えている。このときは第0段と第1段（読むだけと文書だけ）まで進めて止まり、「走行の作業が master に入ってから第2段に進むか、今の master で進めて後で取り込み直すか」を聞く。
- 第4段の前に、最適化（optimize-*）か順位表の下のパネルの作り直し（hud-* など）の作業ブランチが、master に入らずに同じ UE のファイルを変えている。第5段の前に、車の音の作業（sound-*）が master に入らずに RaceAudio.* を変えている。
- 出来事の記録について、名前の違う似たものが先にできている（上の「共有するもの」）。
- 自分の変更で、スイッチが off のままの製品プリセットのダイジェストが 1 つでも変わった。すぐ戻し、原因を記録してから止まる。
- 第3段で、中立化の間に追い越しが起きる、接触が起きる、SC の点に車が決めた距離より近づく、隊列が組めない、のどれかが、事前に決めた直し方を 2 回試しても直らない。合格の基準を緩めたくなったときも止まる。
- 第1段の点検で REJECTED になり、直しても通らない。
- 外部のクレートやツールを入れないと続けられない。

## 準備（本体のフォルダは何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel`、`git remote -v` に github.com/oh12kj-dot/Racing）。CLAUDE.md の冒頭どおり `py -I tools/clean_workspaces.py check` を実行する。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧とブランチ名を報告する。
3. 次を記録する（最後に変わっていないことを確かめる）: 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`、`git fetch origin` のあとの `git rev-list --left-right --count master...origin/master`（差があれば一覧にする。直さない）、`dist\RaceSpectator\SOURCE_COMMIT.txt`、デスクトップのショートカットの TargetPath と Arguments（読むだけ）。
4. 走っているほかの作業を調べる。`git branch -a --no-merged origin/master` と `git worktree list` で、まだ master に入っていないブランチと作業ツリーを並べ、それぞれが origin/master から変えているファイルのうち、crates/sim-race/、crates/sim-session/、crates/sim-core/src/world.rs、crates/sim-driver/、crates/sim-ffi/、ue/Source/RaceSpectator/ の SimWorker.*・SimRecording.*・RaceYellowFlags.*・RaceHud.*・RaceSpectatorGameMode*・RaceDirector*・RaceAudio.*・RaceVenuePA.*、tools/ue_build/ に入るものを一覧にする（`git diff --name-only origin/master...<ブランチ>`）。作業ツリーのコミットしていない変更も `git -C <作業ツリー> status --porcelain` で見る（読むだけ）。特に走行ロジック（driving-v2-*）、車の音（sound-*）、最適化（optimize-*）、途中から再開（snapshot-*）、順位表の下のパネル（hud-*、panel-*）、ドライバーの個性（personality-*）、接触とペナルティ（penalt*、contact*）、タイヤと燃料の作戦（strategy*、tyre*、fuel*）。どれが master に入っているかを `git log origin/master --oneline` と HANDOFF.md で確かめて記録する。crates/sim-session/src/incidents.rs がどこかにあるかも調べる。結果は docs/safety-car/YYYY-MM-DD/00-inventory.md の最初の節に書く。ここで止まる条件に当たったら、決められた所まで進めて止まる。
5. 作業フォルダとブランチを作る。本体のフォルダのブランチは切り替えない（ほかのセッションが同じフォルダを使っていることがある）。
   - tools/worktree/ に作業フォルダを作るスクリプト（最適化の作業 PR #88 が作る予定のもの）が origin/master にあれば、それで作る。無ければ `git worktree add build\wt-safety-car-YYYYMMDD -b safety-car-YYYYMMDD origin/master`（YYYYMMDD は今日。同じ名前があれば -2 などを付ける）。
   - 第4段からは UE を使うので、ue\Content は複製せず、`New-Item -ItemType Junction -Path build\wt-safety-car-YYYYMMDD\ue\Content -Target <本体の ue\Content>` でつなぐ。どちらの ue\Content をつなぐか（本体か build\release-trunk か）は HANDOFF.md の記述で決め、理由を書く。build\distribution と build\race-speech-generated も、要るならジャンクションでつなぐ。素材（ue\Content、音声バンク）を書き換えるのは第4段の SC の車の素材と第5段の音声の生成だけで、そのときは最適化の作業が決めた素材の印（build\locks\ など。あれば）に従う。
   - 続けて `git fetch origin safety-car-prompt-2026-12-26` と `git checkout origin/safety-car-prompt-2026-12-26 -- docs/safety-car/` で、このプロンプトを作業ブランチに取り込み、最初のコミットにする。
   - 以後の作業はこの作業フォルダで行う。`git rev-parse HEAD` を「基準のコミット」として記録する。
   - tools/clean_workspaces.py が消す対象にならないよう、build\.keep-workspaces.json の書き方（docs/retention.md）に合わせて印を付ける（既存の印は消さない）。
   - cargo の target は作業フォルダの中にする（ほかのセッションのビルドとロックを取り合わないため）。
6. ほかのセッションとの重なり: KJPC で最適化の作業が速さを測っている間に cargo や UE を回すと、その測定が汚れる。長く回す前に `Get-Process` で UnrealEditor・RaceSpectator・UnrealBuildTool・ShaderCompileWorker を見て、測定中らしければ 5 分待つか、短い作業を先に進める。ほかのセッションのプロセスは止めない。
7. 結果の置き場所: target\safety-car-YYYYMMDD\（git の外。ログ、CSV、画像、音声の確認用の束）。文書は docs\safety-car\YYYY-MM-DD\ に置き、作業ブランチにコミットする。

## 最初に読むもの
1. CLAUDE.md（2 節の Opus の判断が要るもの、5 節の不変条件、9 節の検証の進め方）、AGENTS.md、HANDOFF.md、ARCHITECTURE.md、DECISIONS.md の ADR の書き方、TESTING.md、docs/product-preset.md、docs/simapp-options.md。
2. レースの状態: crates/sim-race/src/state.rs（RaceState、allowed、is_held、race_runs、RaceControl）、crates/sim-race/tests/state.rs、pit.rs（update_running、race_running）、blue_flag.rs、strategy.rs（PublicCar、OwnReading）、lib.rs。
3. 局所の黄旗: docs/stopped-car-on-track.md（全部。4 節と修正 1〜4 の、黄旗の区間の速さ、区間の中で抜かない決まり、隊列の速さ、ペダルでの上限の守り方）と docs/stopped-car-on-track-results.md、crates/sim-session/src/lib.rs の step_one・update_track_hazards・track_incidents・needs_track_recovery・on_track・recovery_due・schedule_retire、crates/sim-core/src/world.rs の set_track_hazards・set_track_incidents・DriverObservation、crates/sim-driver/src/ の hazard と yellow の所（decision/hazard.rs、eye.rs、driver.rs の near_hazard・queue_cap・速度の上限を組む所）。読むだけ。
4. ピット: crates/sim-track/src/pit.rs（PitLaneDef）、docs/phase-6b-pit-procedure.md、sim-session の pit の配線（team_pit.rs も）。
5. FFI と UE の受け取り: crates/sim-ffi/src/lib.rs（SIM_FFI_ABI_VERSION、SimCarStatus、sim_race_passes の形）、crates/sim-ffi/include/sim_ffi.h、UE の SimWorker.*、SimRecording.*（FSimFrame）、RaceYellowFlags.*、RaceHud.*、RaceField.cpp（YellowFlags を呼ぶ所。今の master では RaceSpectatorGameMode ではない）、RaceHudDesk.*（順位表）、RaceDirector*、VenueRoadDetail.cpp（マーシャルと旗の柱）、VenueFlagCloth.h、BroadcastReplay.*（巻き戻し）。
6. 実況と場内放送: RaceAudio.cpp・RaceAudio.h（CastYellow、FRaceIncidentNote、DispatchScored）、RaceVenuePA.*、docs/commentary/design-contract.md と design-contract-2.md、docs/commentary-common-gaps.md、docs/broadcast-liveliness.md、docs/screen-match.md、tools/ue_build/README-speech.md、render_race_speech.py（BANNED、BANNED_ALLOWED）、render_venue_pa.py、check_voice_semantics.py、distribution.py の SPEECH_BANK_SIZES。
7. 実際の基準: crates/sim-core/tests/pb2_acceptance.rs の 820〜880 行目、docs/overtaking-v3-step5.md の表。
8. 走行の作業と途中から再開の仕組みが master に入っていれば: docs/driving/ の Design Contract と結果、そのスイッチと指標の道具。docs/snapshot/ の Contract、保存の形式と CLI。

## 読む場所（2026-12-31 に origin/master `5cbd5b10` で確かめた。行は目安。ずれていたら関数や型の名前で探す。ここに無い所を広く探す前に、まずここを読む。UE のパスは `ue/Source/RaceSpectator/` から）
- レースの状態: `crates/sim-race/src/state.rs` 13 行 `enum RaceState`（29 行 `SafetyCar`、名前だけ）、38 行 `race_runs`、99 行 `allowed`（遷移の表）、118 行 `RaceControl`、175 行 `is_held`（184 行で `SafetyCar` も止める側）、196 行 `retire`。試験は `crates/sim-race/tests/state.rs`。
- ピット: `crates/sim-race/src/pit.rs` 453 行 `update_running`（450 行の注: 走っていないあいだは期限を止める）、715 行 `release`。`crates/sim-track/src/pit.rs` 28 行 `PitLaneDef`。sim-session の配線は `crates/sim-session/src/lib.rs` 615 行 `PitWiring`、657 行 `update`、`team_pit.rs` 159 行 `TeamPit`。青旗は `crates/sim-race/src/blue_flag.rs` 461 行 `BlueFlagAuthority`。
- 局所の黄旗（sim-session）: `crates/sim-session/src/lib.rs` 2570 行 `step_one`、3071 行 `update_track_hazards`、3110 行 `track_incidents`、3126 行 `needs_track_recovery`、3133 行 `on_track`、282 行 `recovery_due`、2243 行 `schedule_retire`。`crates/sim-core/src/world.rs` 1260 行 `set_track_hazards`、1270 行 `set_track_incidents`。
- 走りの中の黄旗（読むだけ）: `crates/sim-driver/src/driver.rs` 136 行 `DriverObservation`、726 行 `Driver::update` の中 1517〜1533 行（`near_hazard`、黄旗の区間で抜かない、`queue_cap`）。`crates/sim-driver/src/decision/hazard.rs` 76 行 `flagged`、486 行 `near_hazard`、518 行 `queue_cap`、588 行 `pedal_cut`、610 行 `bound_pedal`。目は `decision/hazard/eye.rs`。
- 出来事の記録: `crates/sim-session/src/incidents.rs` 105 行 `IncidentLog` は今の master にある（罰則 #96 が作った。119 行 `new`、200 行 `observe_with_vehicles`、ほかに `incident_events.rs`、`incidents_checkpoint.rs`）。「ほかの作業と共有するもの」のとおり、これを使い種類を足すだけにする。罰則は `stewards.rs` 784 行 `evaluate`。
- FFI: `crates/sim-ffi/src/lib.rs` 777 行 `SIM_FFI_ABI_VERSION`（今は 11）、1139 行 `SimCarStatus`、3429 行 `sim_race_passes`（形の先例）。
- UE の受け取り: `SimRecording.h` 42 行 `FSimFrame`。黄旗の表示は `RaceYellowFlags.cpp` 53 行 `Bind`、142 行 `Scan`（自分で判定している所）、175 行 `Update`、223 行 `WriteReport`。呼ぶのは `RaceField.cpp` 251 行（Bind）と 512 行（`UpdateEffects` の中の Update）。出来事の表示は `RaceIncidentLog.cpp` 255 行 `NoteContactsAndYellows`。マーシャルと旗の柱は `VenueRoadDetail.cpp` 162〜176 行、布は `VenueFlagCloth.h`。巻き戻しは `BroadcastReplay.*`。
- 実況と場内放送: `RaceAudio.h` 32 行 `FRaceIncidentNote`、200 行 `CastYellow`、549 行 `DispatchScored`。黄旗の実況を言う所は `RaceAudioSpeechEvents.cpp` 397 行、間隔の決まりは `RaceAudioSpeechTopics.cpp` 636 行。場内放送は `RaceVenuePA.*`。`tools/ue_build/render_race_speech.py` 446 行 `BANNED`、449 行 `BANNED_ALLOWED`。`tools/ue_build/distribution.py` 146 行 `SPEECH_BANK_SIZES`。
- 実際の基準: `crates/sim-core/tests/pb2_acceptance.rs` 824〜880 行（`C6_REAL_*` は 840〜846 行）。
- 途中から再開（今の master にある）: `crates/sim-session/src/checkpoint.rs`、`checkpoint/inputs.rs` 7 行 `ResumeInputs`、`examples/snapshot.rs`、`docs/snapshot/README.md`。

## 役割の読み替え（CLAUDE.md の Opus・Sonnet）
- 調べるのも直すのも、この作業をしている自分が行う。
- この作業は CLAUDE.md 2 節の「sim-driver の意味的変更」と「複数サブシステムの契約を変える変更」（sim-race、sim-session、sim-core、sim-driver、sim-ffi、UE、実況）に当たるので、第1段の Design Contract を実装の前に独立した点検に回す。Claude Code なら Opus のサブエージェントに、Codex なら別のセッションかサブエージェントに、Contract と第0段の結果を渡して APPROVED / APPROVED WITH NOTES / REJECTED で答えてもらう。本当の Opus が使えないときはそう書く。第3段は実装と確かめのあとに、1 回の限られた点検（CLAUDE.md 3 節）も受ける。第2段・第4段・第5段の報告の前にも、同じ形で点検を受ける。
- 不合格のときは CLAUDE.md 4 節の stop rule に従う（原因の evidence を取り、次の直し方を事前に書いてから再実行。同じ契約で 2 回不合格なら設計全体を見直す）。合格の基準を緩めるとき、明示された要件を変えるときは止まって KJ に聞く。
- 凍結範囲・不変条件・Contract の外に及ぶ変更は、自分で決めずに止まって KJ に聞く。
- コミットは小さく分ける。説明に、何を・なぜ・どう確かめたかを書く。

## 第0段: 棚卸しと、今のレースで起きている出来事の数（何も変えない）
結果は docs/safety-car/YYYY-MM-DD/00-inventory.md と events.csv。数字は grep やスクリプトで出し、出し方も書く。
1. 今の局所の黄旗の仕組みを、走り（sim-session → world.rs → sim-driver のどの関数が何をするか）、画面（RaceYellowFlags の判定、RaceHud の帯）、実況（CastYellow の出る条件）に分けて表にする。走りの判定と画面の判定が違う所（画面は 2.5 m/s 未満 0.75 秒、走りはリタイアと REJOIN）をはっきり書く。
2. RaceState::SafetyCar と RedFlag の今の扱い（is_held、race_runs、allowed、試験）と、そのまま使ったときに壊れる所を書く。
3. ピット、青旗、作戦、周回の数え方、チェッカー、リタイアの決まり（stall rule、120 秒の撤去、45 秒の止まらない車）が、中立化の間にどう振る舞うべきかの候補を書く。
4. 今のレースで「中立化を出すべき出来事」がどれくらい起きているかを、すでにあるログから数える（走行の作業や監査の束、target\ の下の drive_review の CSV、incident_eval の出力）。足りなければ、製品プリセットの GT3 と Road の 5 周を各 4 seed だけ、ログを残して走らせる（走らせる前に数え方をメモに書く）。数えるのは、コースの中でリタイアした車（いつ、どこ、走行ラインからの距離、撤去までの時間）、同時に 2 台以上の時間、スピンして戻った車、コース外で止まった車。既定の出す条件（KJ が決めることの 2）にあてはめたら、1 レースに FCY と SC が何回出るかと、実際の基準（平均 1.15 回、多くて 1.7 回）との比べを events.csv と表にする。
5. 短い場面の材料を選ぶ: docs/stopped-car-on-track.md の F0 / FA / FB / FC、schedule_retire で 2 台同時、1 周目、最終周の手前、ピットの窓の中。途中から再開する仕組みが master にあれば、それで始められる場面も。
6. UE で中立化を見せるのに使える部品（マーシャルの柱と旗、旗の布、帯、順位表の印、カメラの切り替え、巻き戻し）と、SC の車に使えるロードカーの候補（ライセンスと見た目の注意）を書く。
7. 第1段で決めることの候補と、気になる点を書く。
8. ここで報告して止まる。報告: 今のレースで出る回数の見込み（数字つき）、壊れそうな所、走りに要る変更の範囲。

## 第1段: 設計（Design Contract）
docs/safety-car/YYYY-MM-DD/DESIGN-CONTRACT.md に書き、DECISIONS.md に ADR を 1 つ足す。書いたら独立した点検を受け、報告して止まる。決めること:
1. 状態の持ち方: RaceState::SafetyCar を使うか、RaceState は Green のままで、別に中立化の状態（例 `Neutral { None, FcyPending, Fcy, FcyEnding, ScDeployed, ScInThisLap, Restart }`）を sim-race に持つか。既定のおすすめは後者（今の is_held・race_runs・試験を壊さないため）。どちらでも、中立化の間に全車を保持しないこと、race_runs を true のままにすること（KJ が決めることの 8）を書く。使わない RedFlag の扱いも書く。
2. 出す・戻す決まり: KJ が決めることの 2〜6 を、tick と距離の具体的な決まりにする（止まってから 3 秒、予告 5 秒、撤去が終わった判定、全車が隊列に入った判定、「この周で戻る」を出す地点、SC がライトを消す地点、追い越しを許す地点）。どれも状態から決まり、乱数を使わないこと。
3. SC の点: 式（ピット出口から出る時期と速さ、首位の前に入る決まり、SC の速さ = 走行ラインの目安の速さの 60%・上限 160 km/h、ピットに入る道）。DetMath を使う。ネイティブと WASM で同じ値になること。SC の点は World の車ではなく、当たり判定も無いので、各車が決めた距離より近づかないことを Driver の側で守る。
4. Driver への渡し方: world.rs に足す口（例 `World::set_neutralisation(&NeutralCmd)`。set_track_hazards と同じく、World は解釈せず Driver に渡すだけ）と、sim-driver の DriverObservation に足す項目（速度の上限、追い越し禁止、追う相手（前の車か SC の点）と距離、再開の合図）。NeighbourTruth に項目を足さない（Debug 出力がダイジェストに入るため。docs/stopped-car-on-track.md 4.1 と同じ理由）。指示が無いときは新しい枝を 1 つも通らず、乱数も 1 つも引かないこと。
5. 走りの決まり: 局所の黄旗の仕組み（区間の中で抜かない決まり、隊列の速さの決まり、ペダルでの上限の守り方、止まった車の横を通る決まり）をどう使い回すか。FCY は「コース全体が黄旗の区間」として扱えるか、足りない所は何か。SC の後ろの隊列の距離の決まり、首位が SC を追う決まり、再開で首位がペースを決める決まり、S/F までは並んでも前に出ない決まり。ピットの出入りと隊列の関係。止まった車の横を通る今の決まりとぶつからないこと。
6. ピット、青旗、作戦、周回、チェッカー、リタイアの決まり（第0段 3 の候補から決める）。作戦の側に渡す読むだけの入力の形。
7. 出来事の記録: crates/sim-session/src/incidents.rs の IncidentLog の形（上の「共有するもの」）。中立化の出来事（出した、戻った、再開した）も同じ記録か別の記録か。UE の画面の局所の黄旗を、中立化のスイッチが on のときはレースの計算の旗に合わせるか（既定: on のときは合わせる、off のときは今の画面の判定のまま）。
8. FFI と記録: 新しい関数（例 `sim_race_neutral_state(race, *out)` で状態・理由の車・SC の点の s / t / 速さ・ライト・予告の残り時間、`sim_race_track_flags(race, *out, cap, *written)` で車ごとの局所の黄旗）。ABI の版を上げるか（足すだけなので既定は 5 に上げ、UE は 4 の DLL でも今のとおり動く）。SimRecording のフレームに残すもの（巻き戻しと seek で状態がずれないこと）。途中から再開する仕組みが master にあれば、その保存の形式に中立化の状態・SC の点・出来事の記録を入れる。
9. スイッチ: Pb2Config に足す項目（例 `neutralisation: bool`）と -SimAppSafetyCar。off のとき今と 1 ビットも違わないこと（ダイジェスト 7 種と、今ある固定のダイジェストの試験）。製品のプリセットでは off のまま。
10. 合格の基準（下の考え方を、第0段の数字から具体的な値にする）と、測る場面と長さ。結果を見てから基準を変えない。
11. 画面と音の形: 帯の文字と長さ、英語と日本語、順位表の印、マーシャルの旗と SC の板、SC の車（どのロードカーか、塗り分け、屋根のライト、ピット出口から出て入る動き。描くのは SC の点の位置で、ほかの車と重ならない）、カメラ、実況と場内放送の文（各 3 通り以上）と出る条件、BANNED_ALLOWED にどの文を足すか、-SimAppNoSafetyCarDisplay。
12. 変えないもの: 凍結範囲のうち変えない所、局所の黄旗の走りの値、車の諸元、FFI の今ある形、スイッチ off のときのダイジェスト。
13. ほかの作業とぶつかる所と順番（このプロンプトの冒頭の関係を、準備 4 の結果で書き直す）。

## 合格の基準（第1段で具体的な値にする。既定の考え方）
1. スイッチ off: 製品プリセットのダイジェスト 7 種と、今ある固定のダイジェストの試験（docs/stopped-car-on-track.md 5.3 の G1 に並ぶもの、pb2_session_equivalence を含む）が基準と 1 ビットも同じ。
2. 追い越し禁止: FCY の予告の終わりから解除まで、SC が出てから再開の S/F まで、走っている車どうしの順位の入れ替わりが 0（ピットの出入り、リタイア、撤去、局所の黄旗の決まりで止まった車の横を通ることは別に数えて報告する）。
3. 速度: FCY の間、ピットレーンの外で 80 km/h + 決めた許し（既定 2 km/h）を超える車が 0。予告の 5 秒で減速が間に合っていること（減速の強さが、決めた値以内）。
4. 安全: 中立化の間と再開の S/F から 1 周の間、接触 0、コース外 0。SC の点に決めた距離より近づく車 0。
5. 隊列: SC が出てから、走っている車が全部隊列に入るまでの時間が決めた値以内。隊列の先頭から最後までの長さが、出る前より決めた割合以上縮んでいる（「差が詰まる」こと）。
6. 再開: SC がピットに入り、首位がペースを決め、S/F の前に順位が入れ替わらない。S/F のあとは普通に競り合う（再開の 1 周で、追い越しや並走が起きること自体は確かめるが、回数の基準は置かない）。
7. 戻る時期: 撤去が終わり全車が隊列に入った周の終わりに戻る。最終周に入ったら出さない。周回の数とチェッカーが正しい。
8. 決定性: 同じ seed で 2 回同じ。ネイティブと WASM で同じ（tools/race_digest_wasm.mjs と race_digest。できないときはそう書く）。
9. 頻度: 第6段の一括で、1 レースあたりの FCY と SC の回数を、実際の基準（平均 1.15 回、多くて 1.7 回）と並べて報告する（合否には使わない。大きく外れたら原因を書く）。
10. 画面: 帯、順位表の印、マーシャル、SC の車が、レースの計算の状態と全部のフレームで一致（記録と巻き戻し、seek のあとも）。SC の車がほかの車と重ならない。英語字幕と日本語字幕で文字が切れない・重ならない。
11. 実況と場内放送: check_voice_semantics.py で、中立化の文の前にその出来事が記録にある（100%）、上限と間隔を守る、BANNED の例外が決めた文だけ。KJ が聞く確認の束。

## 第2段: レース管理（走りはまだ変えない）
1. 出来事の記録（IncidentLog）を、上の「共有するもの」に従って作るか、あるものに種類を足す。
2. Contract のとおりに、中立化の状態の切り替えと SC の点を sim-race（と、World を知る必要がある所は sim-session）に作る。この段では Driver に何も渡さない。状態は「出すべき時」「戻すべき時」をログと CSV に記録するだけ。
3. Pb2Config にスイッチを足す。off のときは今の道を 1 文字も変えずに通す。
4. 途中から再開する仕組みが master にあれば、中立化の状態・SC の点・出来事の記録を保存と復元に入れ、復元してから続けた結果が続けて走らせた結果と 1 ビットも同じことを確かめる。
5. 試験: 状態の切り替え（出す条件、出さない条件、最終周、2 台同時、FCY から SC へ、撤去が終わる、戻る周、再開）、SC の点の式（DetMath、決定性）、ピットの期限が止まらないこと、青旗が出ないこと、作戦への入力。
6. 短い場面で確かめる: 第0段 5 で選んだ場面で、出すべき時・戻すべき時の記録が Contract どおりか。第0段 4 のログに当てはめた回数と、短い場面で実際に記録された回数が合うか。
7. 段の最後（その段の差分が触れたものだけ。cargo test --release の全部・clippy・fmt は CI に任せる。上の「検証の決まり」の 2026-12-28 の改訂）: cargo test --release（既存の失敗は master と同じ 2 件だけ）、clippy、fmt、ダイジェスト 7 種（off）。独立した点検を受け、報告して止まる。

## 第3段: 走り
1. 準備 4 の調べ直し（走行の作業が master に入ったか、sim-driver や world.rs を master の外で変えている作業が無いか）。止まる条件に当たれば止まる。
2. world.rs に指示を渡す口を足し、sim-driver に指示を受け取ったときだけ通る道を作る（Contract 4・5）。指示が無いときの Driver の出力が、記録した観測で前と 1 ビットも同じことを試験で確かめる（docs/stopped-car-on-track.md 6.1 (e) と同じ形）。
3. sim-session から tick ごとに指示を渡す（スイッチ on のときだけ）。
4. 短い場面で確かめる（合格の基準 2〜7）: F0（1 台、FCY）、走行ラインの上で止まる場面（SC）、2 台同時（SC）、FCY の間にもう 1 台（FCY から SC）、ピットの窓の中で SC、最終周の手前、Formula・GT3・Road で各 1 つ。どれも事故の少し前から、再開の S/F から 1 周あとまで。外れたらその場で打ち切り、stop rule に従う。
5. 段の最後（その段の差分が触れたものだけ。cargo test --release の全部・clippy・fmt は CI に任せる。上の「検証の決まり」の 2026-12-28 の改訂）: cargo test --release、clippy、fmt、ダイジェスト 7 種（off）、WASM とネイティブの一致。限られた点検（CLAUDE.md 3 節）を受け、報告して止まる。報告に、場面ごとの表（出した時刻、戻した時刻、順位の入れ替わり、最高速度、接触、隊列の長さの前後、再開の 1 周）を入れる。

## 第4段: 画面
1. 準備 4 の調べ直し（最適化とパネルの作業が、同じ UE のファイルを master の外で変えていないか）。変えていれば止まる。
2. sim-ffi の新しい関数と sim_ffi.h、SimWorker で読み、SimRecording のフレームに残す。古い DLL（ABI 4）や中立化 off のときは、今の表示のまま。
3. 帯、順位表の印、全部のマーシャルの黄旗と SC の板、SC の車（RaceSafetyCar.*。ピット出口から出て、隊列の前を走り、ライトを消してピットに入る）、カメラ（SC が出る所、再開）。中立化 on のときは局所の黄旗の画面も、レースの計算の旗に合わせる（Contract 7）。-SimAppNoSafetyCarDisplay、-SimAppSafetyCar と docs/simapp-options.md、tools/list_simapp_options.py。
4. 確かめ: UE のビルド。第3段の場面を -SimAppScript で自動で撮る（FCY、SC が出る、隊列、この周で戻る、再開。英語字幕と日本語字幕）。状態と表示の一致は記録から数字で確かめる（合格の基準 10）。巻き戻しと seek も。KJ が見る画像の束を target\safety-car-YYYYMMDD\screens\ に置く。
5. 独立した点検を受け、報告して止まる。

## 第5段: 実況と場内放送
1. 準備 4 の調べ直し（車の音の作業が master に入ったか）。入っていなければ、文の表と音声の生成までにして、RaceAudio の変更の前で止まる。
2. 文の表: FCY が出た、SC が出た、SC はこの周で戻る、再開（緑）、の英語と日本語字幕（各 3 通り以上）。場内放送の文も。原因を言わない。render_race_speech.py と render_venue_pa.py の BANNED_ALLOWED に、これらの文だけ "safety car"・"yellow"・"flag" を許す。docs/commentary/design-contract-2.md と docs/commentary-common-gaps.md の「SC は言わない」に、この作業で何を言うようにしたかを書く。check_voice_semantics.py の自己試験に、合格と不合格の例を足す。
3. 音声を事前に作る（Kokoro → 放送の声は Chatterbox。文面のハッシュのキャッシュで既存の文は作り直さない。場内放送は今の場内放送の作り方）。distribution.py の SPEECH_BANK_SIZES を直す。素材の印があれば従う。
4. RaceAudio と RaceVenuePA に、中立化の出来事を、話す価値で選ぶ仕組みの中で優先の高い候補として足す。CastYellow（局所の黄旗）とは、同じ出来事で二重に話さない決まりにする。-SimAppNoSafetyCarDisplay で消える。
5. 確かめ: 第3段の場面のうち 3 つだけを、ログ（voice_cast など）を残して走らせ、check_voice_semantics.py で合格の基準 11 を確かめる。KJ が聞く束（場面ごとの短い音声と字幕）を target\safety-car-YYYYMMDD\listen\ に置く。
6. 独立した点検を受け、報告して止まる。

## 第6段: 全体の確認
1. このうち差分が触れたものだけ（cargo test --release の全部・clippy・fmt は CI）: ダイジェスト 7 種（off）、cargo test --release の全部、clippy、fmt、WASM とネイティブの一致を 1 回。
2. 中立化 on の一括の測定を 1 回: Formula・GT3・Road の 5 周を各 8 seed、GT3 と Road の 8 周を各 4 seed、雨を各 2 seed（走行の作業のスイッチが master にあれば、製品と同じ設定で）。合格の基準 2〜9 の表。中立化が出なかったレースも数える。
3. UE のビルドと、作業フォルダ用のパッケージ（target\app1\package_*。ショートカットは変えない）で、中立化が出る seed の 5 周を 1 本、画面と実況が出ることを確かめる。
4. 結果の文書 docs/safety-car/YYYY-MM-DD/RESULTS.md、HANDOFF.md の節、TODO.md（残り、KJ が決めること）、docs/stopped-car-on-track.md の 2 節（範囲外だった SC と VSC）に「この作業で引き受けた」と書く。
5. 報告して止まる。製品のプリセットで on にするかは KJ が決める（on にすると、製品のダイジェストは設計どおりに変わる。その値も報告に書く）。

## 各段の報告の書き方
- 最初に、その段で分かったこと・できたことを 2〜3 行。次に、合格の基準の表（値と合否）、走らせた回数と時間、変えたファイル、残りの気になる点、KJ に決めてほしいこと（あれば、選択肢と既定）。
- 不合格や緩めた基準があれば、はっきり書く。
- 報告は docs/safety-car/YYYY-MM-DD/ の段ごとのファイルにも残し、作業ブランチにコミットする。
```

## 作ったときの調べ
- 調べたのは origin/master `8b4b8918`（2026-12-26）。局所の黄旗の走りは docs/stopped-car-on-track.md（契約と修正 1〜4、ピットの罰の後の扱い）、`sim-session` の `update_track_hazards`・`track_incidents`、画面は `RaceYellowFlags.*`、実況は `RaceAudio` の `CastYellow`。
- 走行ロジックのプロンプトは `driving-prompt-2026-12-25` の docs/driving/REBUILD-PROMPT-DRIVING.md、途中から再開は `snapshot-prompt-2026-12-26`、順位表の下のパネルは `hud-panel-prompt-2026-12-26`、ドライバーの個性は `personality-prompt-2026-12-26`。
- 同じ日の「接触の判定とペナルティ」「タイヤと燃料の作戦」のプロンプトを書いているセッションには、このプロンプトから直接連絡できなかった。出来事の記録の名前（`crates/sim-session/src/incidents.rs` の `IncidentLog`）は、このプロンプトの中で決め、KJPC で先に実行されたものが作る決まりにしてある。
