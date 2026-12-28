# ドライバーに個性を持たせるプロンプト（名前つきの個性を、走り・画面・実況に出す）

2026-12-26 作成。KJ の依頼「5がきになります」（提案 5「ドライバーの個性: 攻めるタイプ、守りが固いタイプなどを名前つきで見せ、実況でも触れられるようにする」）を受けて書いた。Claude Code、Codex、そのほかのコーディング用 AI のどれに貼っても同じように動く共通版（ツールごとの版は作らない）。このプロンプト自体はまだ実行していない。

同じ日に KJ が頼んだ「順位表の下の、回転数などが出るパネルの作り直し（車の名前とタイヤの状態も出す）」は別のプロンプトにする。この作業は、そのパネルに個性を 1 行出す場所を空けてもらう側に立つ（下の「走っている作業との関係」）。

## これは何か
今の Racing には、ドライバーの能力値（`DriverModel`、14 項目: 攻撃性、守りの巧さ、一貫性など）はあるが、**名前と結び付いていない**。名前は UE の中だけで毎レース抽選され（`RaceRoster.h`、64 人から 24 人）、能力値は Rust の中で車の番号ごとに別に作られている（`sim-session` の `abilities()` と `seeded_field`）。だから「タカハシは攻める人」と言える根拠が今はどこにも無く、経歴の実況の契約（docs/driver-backstories.md の 0 節と 7 節 Q1）も「走りの特徴は語らない」と決めている。

このプロンプトは、KJPC の AI に次を作らせる。

1. 今の能力値・名前・実況の仕組みを全部数え、能力値の違いが今の走りにどれだけ出ているかをログから測る（何も変えない）。→ 止まる
2. 設計: 個性の型（既定 6 つ）、64 人それぞれの型、名前と能力値を結ぶ仕組み、画面と実況での見せ方、「個性が走りに出ている」ことを確かめる数字と基準。独立した点検を受ける。→ 止まる
3. レースの計算の側: 人物ごとの個性を `DriverModel` の値として車に乗せる（スイッチの後ろ。切れている間は製品プリセットのダイジェスト 7 種が 1 ビットも変わらない）。UE が「どの車に誰が乗り、どの個性か」を読めるようにする。短い場面で、型ごとの走りの違いを測る。→ 止まる
4. 画面: グリッドの紹介、バトルの表示、見ている車のパネルに、名前と個性を出す。→ 止まる
5. 実況: 個性を紹介する文と、その個性らしい出来事（抜いた、守り切った、タイヤが最後まで持った）が実際に起きたときだけ触れる文。→ 止まる
6. 全体の確認を 1 回（差分が触れたものだけ。10 分を超える確認は、見込みの時間を書いて KJ の「はい」のあと）。製品の設定で個性を有効にするのは KJ が言ってから。→ 止まる

push、PR、マージ、配布版の更新は KJ が言うまでしない。

## 走っている作業との関係と、貼る時期
- **走行ロジック（PR #87 のプロンプト、KJPC で作業中）**: その段階 4 が `defending_skill`（今はどこにも使われていない）、`aggression`、`overtaking_skill`、`risk_tolerance`、`racecraft` を「横に出るか・どこまで並ぶか・どのくらい守るか」の判断に使う（World のスイッチの後ろ）。個性が走りに出るのは、ほぼこの仕組みを通してになる。しかも、このプロンプトが変える `crates/sim-session/src/lib.rs`（車ごとの能力値を作る所）は、走行の作業も触る。だから **走行の作業が master に入ってから貼る** のがよい（走行のスイッチが製品で切れたままでも構わない。この作業は自分の測定でそのスイッチを入れて比べる）。早く貼った場合は、AI が準備で気づき、第0段と第1段（読むだけと文書だけ）まで進めて止まって聞く。
- **このプロンプトは凍結クレート（`crates/sim-driver/**`、`crates/sim-vehicle/**`）を変えない**。個性は、今ある `DriverModel` の値を人物ごとに決めて渡すだけにする。走りの判断そのものは走行の作業の仕組みを使う。値を変えても走りに差が出ない項目（今の master では `defending_skill` と `wet_skill`）が見つかったら、自分で sim-driver を直さず、報告に書く。
- **車の音（PR #85）**: `RaceAudio.cpp`・`RaceAudio.h` を変える。この作業の第4段（実況）も同じファイルを変えるので、**第4段は音の作業が master に入ってから**行う。入っていなければ第4段の文の案と音声の生成だけを進め、RaceAudio の変更は止まって聞く。
- **順位表の下のパネルの作り直し（同じ日に KJ が頼んだ別のプロンプト）**: `RaceHud.cpp` を変える。この作業の第3段は、そのパネルが master に入っていればそこに個性の行を足し、入っていなければ `RaceHud.cpp` に触らず、グリッドの紹介とバトルの表示だけに出す。
- **最適化（PR #88）**: `ue/**` のコードを整理する。第3段・第4段を始める前に、最適化の作業ブランチがまだ master に入らずに同じ UE のファイルを変えていないかを調べ、変えていれば止まって聞く。速さを測っている最中に UE のビルドやレースを回さない（その測定が汚れる）。
- **途中から再開する仕組み（PR #91）**: `sim-session` を変える。先に master に入っていれば、短い場面の測定に使う（使えばフルレースが要らなくなる）。
- **F1（PR #71）**: 車の見た目だけなので、ぶつからない。
- 製品で個性を有効にするのは、走行の作業の新しい走りが製品で有効になったあと（それ自体が音の作業のあと）。新しい走りが無いと、個性は一部（攻撃性など今使われている値）しか走りに出ないため。

## このプロンプトが触るファイル
- 変える: `crates/sim-session/src/lib.rs`（車ごとの能力値を作る所に、スイッチの後ろで人物の個性を使う道を足す）、新しく `crates/sim-session/src/personas.rs`（個性の型、64 人の表、人物の抽選。名前は Contract で決める）、`crates/sim-ffi/src/lib.rs`（「この車に乗っている人物の番号と個性の番号」を返す関数を足す。今ある関数と構造体の形は変えない）、`ue/Source/RaceSpectator/RaceRoster.h`（sim から人物を読めるときはそれに従う）、`SimWorker.*`（レースの初めに 1 回読む）、`RaceBroadcastIntro.cpp`、`RaceBattlePip.cpp`、`RaceHud.cpp`（パネルの作り直しが master に入っている場合だけ）、`RaceAudio.cpp`・`RaceAudio.h`・`CommentaryMemory.h`（第4段、音の作業のあと）、`tools/ue_build/`（新しい文の表 `persona_texts.py` など、`render_race_speech.py`、`check_voice_semantics.py`、`distribution.py`）、`docs/simapp-options.md`、`tools/list_simapp_options.py`（新しい起動オプション）、`DECISIONS.md`（ADR 1 つ）、`docs/personality/`、試験。
- 触らない: `crates/sim-driver/**`・`crates/sim-vehicle/**`（凍結）、`crates/sim-core/src/world.rs`（走行の作業の場所）、車の諸元（`assets/vehicles/*.spec.json`）、コース、`RaceRoster.h` の 64 人の表とチームの表（名前・国・チームは変えない）、経歴の文（`DriverBios.h`、`driver_bios.py`）。

## 段の一覧
- 準備: 作業フォルダ `build\wt-personality-YYYYMMDD` とブランチ `personality-YYYYMMDD` を origin/master から作り、ほかの作業を調べる（本体のフォルダは変えない）
- 第0段: 棚卸しと、今の能力値の効き方の測定（何も変えない） → **止まる**
- 第1段: Design Contract と ADR、独立した点検 → **止まる**
- 第2段: レースの計算の側（個性を車に乗せる、FFI、短い場面の測定） → **止まる**
- 第3段: 画面 → **止まる**
- 第4段: 実況 → **止まる**
- 第5段: 全体の確認 1 回 → **止まる**（製品で有効にするのは KJ が言ってから）

## 渡し方
1. KJPC で、使うコーディング用 AI を Racing の作業フォルダ（いつものもの、`C:\AI\App_Dev\Racing`）で起動する。AI は自分で作業フォルダ `build\wt-personality-YYYYMMDD` を作り、そこで作業する（本体のフォルダのブランチは切り替えない）。
2. 下の「プロンプト」の節の中身（```text から ``` の間）を、最初のメッセージとしてそのまま貼る。貼り付け用のファイル（PERSONALITY-prompt.txt）は同じ中身。
3. 各段のあとで止まって報告するので、読んで「続けて」と答える。止まらずに進めたいときは、貼るときに「止まらずに最後まで」と書き足す（ほかの作業とぶつかる所では、それでも止まる）。
4. 第3段・第4段と第5段は UE のビルドと音声の生成（30 分ほど）が要るので、GPU と UE が使える KJPC で行う。

## 渡す前に KJ が決めること（決めなければ下の既定で進む）
1. **個性の型の数と名前**: 既定は 6 つ。日本語 / 英語の名前は、攻めのアタッカー / Attacker、鉄壁 / The Wall、精密機械 / Metronome、タイヤの達人 / Tyre Whisperer、策士 / Tactician、荒削り / Wildcard。どれも架空の呼び名で、実在のドライバーのあだ名は使わない。名前や数を変えたいときは書き換える。
2. **雨の名手**: 既定は入れない（`wet_skill` は今どこにも使われておらず、入れても走りに出ないため）。走行の作業か別の作業で `wet_skill` が走りに効くようになったら足す。
3. **個性が速さに効くか**: 既定は「レースの運び（抜く・守る・攻め方・ミス・タイヤの使い方）だけに効き、素の速さには効かない」。`pace`、`braking_skill`、`cornering_skill`、`reaction_time` は型で決めず、人物ごとに今と同じ範囲で決める。どの型も、1 台だけで走ったときの平均の速さが他の型と変わらないことを確かめる（下の合格の基準）。結果としてレースの中のタイムが変わるのは構わない（タイヤの達人は後半が速い、など）。型で速さも変えたいときは書き換える。
4. **個性の強さ**: 既定は「今の値の範囲の中で、はっきり分かる程度」（下の表の値。人物ごとに ±0.05 のばらつき）。範囲の外には出さない。もっと極端にしたいときは書き換える。
5. **レースごとの調子**: 既定は今と同じ小さなばらつき（`seeded_field` の調子の揺らぎ）を残す。同じ人でも毎レース少しだけ違う。
6. **誰がどの型か**: 既定は、64 人に型を 1 つずつ固定で割り当てる（各型 10〜11 人、同じ国の 4 人はみな違う型）。毎レース同じ人は同じ型。
7. **名前と車の結び付き**: 既定は、レースの計算の側（Rust）が「誰が走るか（64 人から 24 人）」と「誰がどの車か」を決め、UE はそれを読む。誰が走るかの抽選は今の UE の抽選（`RaceRoster::Build`）を Rust に同じ結果になるよう写す。誰がどの車に乗るかは、今の Formula・GT3 と同じく予選の速さで並べる（Road は今と同じく席をくじで決める）。そのため、個性を有効にすると、同じ seed でもどの車に誰が乗るかは今と変わる（チームと車の色は車の番号に付いたまま）。
8. **見せる場所**: 既定は、グリッドの紹介（「#1 H. TAKAHASHI JPN / Azure Kite Racing / 攻めのアタッカー」の形）、バトルの表示（名前の下に型の短い名前）、見ている車のパネル（作り直しが master に入っていれば 1 行）。順位表（タワー）には出さない（込み合うため）。言葉は字幕の設定（英語字幕 / 日本語字幕）に合わせる。`-SimAppNoPersona` で全部消せる。
9. **実況の量**: 既定は、1 レースに紹介の文が最大 4 回（画面に映っている車、1 人 1 回）、出来事に結び付けた文が最大 4 回。経歴の話（最大 4 回）とは別に数えるが、同じ人について続けて話さない。英語の声と日本語字幕。日本語の声は実況の作業の決定に合わせる（まだ決まっていない）。
10. **実況の正直さ**: 既定は、出来事に結び付けた文は、その出来事がレースの計算の記録に実際にあるときだけ話す（たとえば「アタッカーらしい追い抜き」は、その人が直前に抜いた記録があるときだけ）。記録に無い「今日の走り」を作らない。
11. **シリーズ（連戦）**: 既定は特別なことをしない。同じ人が同じ型で走るので、連戦でも自然に続く。
12. **止まる所**: 既定は各段のあと（6 回）。
13. **製品で有効にする時期**: 既定は、走行の作業の新しい走りが製品で有効になったあと、KJ が言ったとき。それまでは製品のプリセットでスイッチを切ったまま master に入れてよい（ダイジェストは変わらない）。

### 型ごとの値の既定（第1段で測った効き方から直してよい。範囲は今の `abilities()` の範囲の中）
| 型 | aggression | risk_tolerance | overtaking_skill | defending_skill | racecraft | consistency | error_rate | tyre_management | spatial_awareness |
|---|---|---|---|---|---|---|---|---|---|
| 攻めのアタッカー | 0.80 | 0.75 | 0.75 | 0.40 | 0.50 | 0.65 | 0.12 | 0.40 | 人物ごと |
| 鉄壁 | 0.45 | 0.45 | 0.45 | 0.78 | 0.75 | 0.82 | 0.06 | 0.55 | 人物ごと |
| 精密機械 | 0.35 | 0.30 | 0.50 | 0.55 | 0.60 | 0.95 | 0.02 | 0.60 | 人物ごと |
| タイヤの達人 | 0.40 | 0.40 | 0.50 | 0.50 | 0.60 | 0.80 | 0.05 | 0.78 | 人物ごと |
| 策士 | 0.55 | 0.50 | 0.70 | 0.65 | 0.85 | 0.80 | 0.05 | 0.60 | 0.90 |
| 荒削り | 0.70 | 0.85 | 0.60 | 0.45 | 0.35 | 0.55 | 0.18 | 0.40 | 人物ごと |

「人物ごと」と型の表に無い項目（pace、braking_skill、cornering_skill、wet_skill、reaction_time）は、人物の番号から決まる乱数で、今の `abilities()` と同じ範囲から決める。

## リポジトリで確かめた前提（2026-12-26、origin/master `8b4b8918`）
- **能力値**: `crates/sim-driver/src/model.rs` の `DriverModel` は 14 項目（pace、braking_skill、cornering_skill、racecraft、aggression、consistency、overtaking_skill、defending_skill、wet_skill、tyre_management、risk_tolerance、reaction_time、spatial_awareness、error_rate）。コメントに「能力値は原因にのみ作用する。v_max やラップタイムを直接変えてはならない」。今の master で使われている所を grep で数えた概数（model.rs と試験を除く）は、aggression 14 か所、consistency 5、risk_tolerance 4、error_rate 4、overtaking_skill 2、racecraft 1（decision.rs）、tyre_management 1（driver.rs）、spatial_awareness 1、**defending_skill 0、wet_skill 0**。
- **能力値の作り方**: `crates/sim-session/src/lib.rs` の `abilities()` が `ABILITY_SEED` から 24 人分を乱数で作る（車の番号ごと。名前とは無関係）。`Pb2Config::seeded_field` が on なら、レースの seed で調子を揺らし（pace、aggression、risk_tolerance、consistency、error_rate）、`pace + 予選の揺らぎ` で並べてグリッドに置く（車の番号 = グリッドの位置）。Road は席をくじで決め直し、aggression ×0.80、risk_tolerance ×0.75、error_rate ×0.30 にする。
- **名前**: UE だけにある。`ue/Source/RaceSpectator/RaceRoster.h` の `Build(seed)` が SplitMix64 の並べ替えで 64 人（16 か国 × 4 人）から 24 人を選び、車ごとに置く（女性の声の車 3・8・13・19・23 番は女性の名）。チームと車の色は車の番号に固定。人物の同一性は pool の番号。レースの計算・記録・FFI（ABI 4、`SimCarStatus` ほか）のどこにも名前も能力値も出ていない。
- **経歴の実況**: `DriverBios.h`・`tools/ue_build/driver_bios.py`（pool の番号だけで決まる架空の経歴、事前に作った音声）。契約 docs/driver-backstories.md は「走りの特徴を経歴として語らない」「能力値の公開は範囲外（7 節 Q1）」と決めている。この作業はその Q1 を引き受ける。経歴の文そのものは変えない。
- **実況の仕組み**: master に、話す価値で話題を選ぶ仕組み（`FRaceAudio::DispatchScored`、`CommentaryMemory.h` の `PickWeighted`）、事実の記憶（`FFactMemory`）、前のレースで聞いた文の記憶（`FHeardMemory`）、背景の話（`DispatchBackground`、`DispatchBio`）が入っている（docs/commentary/design-contract.md）。文は事前に作った音声（Kokoro と Chatterbox、`render_race_speech.py`）で、名前は車の番号と苗字の部品（`CalloutSurnameAt`）をつないで話す。字幕は英語と日本語（`RaceRoster::SubtitleEn/Ja`）。
- **追い抜きの記録**: FFI の `sim_race_passes`（tick、抜いた車、抜かれた車）。守った出来事の記録は今は無い（第1段で、何を「守った」とするかを決める）。
- **測る道具**: `crates/sim-session/examples/drive_review.rs`（CSV）、`collision_eval.rs`、`passes.rs`、`battle_diag.rs`、`variety.rs`。走行の作業が master に入っていれば、その指標の道具（`tools/driving_metrics.py` など、M1〜M5）も。
- **CI**: master は既知の 2 件（`paired_handover_keeps_a_real_shoulder_open`、`formula_narrow_outward_wall_can_recover_when_clear`）で赤。新しい失敗が無いことで判定する。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）のドライバーに、名前つきの個性（たとえば「攻めのアタッカー」「鉄壁」）を持たせ、それをレースの走り、画面、実況に出してください。この KJPC で作業し、対象は今の origin/master です。

今のコードでは、ドライバーの能力値（crates/sim-driver/src/model.rs の DriverModel、14 項目）は Rust の中で車の番号ごとに乱数で作られ（crates/sim-session/src/lib.rs の abilities() と seeded_field）、名前は UE の中だけで毎レース抽選されています（ue/Source/RaceSpectator/RaceRoster.h、64 人から 24 人）。両者は結び付いていないので、今は「この人は攻める人」と言える根拠がありません。この作業では、人物（RaceRoster の pool の番号）ごとに個性を決め、その個性を DriverModel の値として、その人が乗る車に渡し、画面と実況で同じ個性を見せます。走りの判断そのものは作りません。判断は今ある仕組みと、走行ロジックの作業（PR #87 のプロンプト）が作る仕組みを使います。

進め方は次のとおりです。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。各段の終わりで報告を書いて止まり、KJ が「続けて」と言ったら次の段へ進みます。KJ が「止まらずに最後まで」と言ったら、第5段の報告まで続けます（止まる条件に当たったら、そこで止まります）。
- 準備: 作業フォルダとブランチを作り、走っているほかの作業を調べる（本体のフォルダは何も変えない）。
- 第0段: 棚卸しと、今の能力値が走りにどれだけ効いているかの測定（何も変えない）。→ 止まる
- 第1段: 設計（Design Contract）と独立した点検。→ 止まる
- 第2段: レースの計算の側。個性を車に乗せる（スイッチの後ろ）、UE が読む関数、短い場面での測定。→ 止まる
- 第3段: 画面（グリッドの紹介、バトルの表示、見ている車のパネル）。→ 止まる
- 第4段: 実況（紹介の文と、出来事に結び付けた文）。→ 止まる
- 第5段: 全体の確認を 1 回（差分が触れたものだけ。10 分を超える確認は、見込みの時間を書いて KJ の「はい」のあと）。→ 止まる

## KJ が決めること（既定値。KJ が書き換えていなければこのとおりに進める）
1. 個性の型は 6 つ。日本語 / 英語の名前: 攻めのアタッカー / Attacker、鉄壁 / The Wall、精密機械 / Metronome、タイヤの達人 / Tyre Whisperer、策士 / Tactician、荒削り / Wildcard。どれも架空の呼び名で、実在のドライバーのあだ名は使わない。
2. 雨の名手は入れない（wet_skill は今どこにも使われていない。入れても走りに出ない）。
3. 個性はレースの運び（抜く・守る・攻め方・ミス・タイヤの使い方）だけに効き、素の速さには効かない。pace、braking_skill、cornering_skill、reaction_time、wet_skill は型で決めず、人物の番号から決まる乱数で、今の abilities() と同じ範囲から決める。レースの中のタイムが結果として変わるのは構わない。
4. 強さは「今の値の範囲の中で、はっきり分かる程度」。型ごとの値は下の表を出発点にし、人物ごとに ±0.05 のばらつきを付ける（範囲の外には出さない）。第1段・第2段で測った効き方から表を直してよいが、直した値と理由を Contract に書く。範囲の外に出したくなったら止まって聞く。
   | 型 | aggression | risk_tolerance | overtaking_skill | defending_skill | racecraft | consistency | error_rate | tyre_management | spatial_awareness |
   | 攻めのアタッカー | 0.80 | 0.75 | 0.75 | 0.40 | 0.50 | 0.65 | 0.12 | 0.40 | 人物ごと |
   | 鉄壁 | 0.45 | 0.45 | 0.45 | 0.78 | 0.75 | 0.82 | 0.06 | 0.55 | 人物ごと |
   | 精密機械 | 0.35 | 0.30 | 0.50 | 0.55 | 0.60 | 0.95 | 0.02 | 0.60 | 人物ごと |
   | タイヤの達人 | 0.40 | 0.40 | 0.50 | 0.50 | 0.60 | 0.80 | 0.05 | 0.78 | 人物ごと |
   | 策士 | 0.55 | 0.50 | 0.70 | 0.65 | 0.85 | 0.80 | 0.05 | 0.60 | 0.90 |
   | 荒削り | 0.70 | 0.85 | 0.60 | 0.45 | 0.35 | 0.55 | 0.18 | 0.40 | 人物ごと |
5. レースごとの調子の揺らぎ（seeded_field）は今のまま残す。Road の倍率（aggression ×0.80 など）も今のまま、個性の値に掛ける。
6. 64 人に型を 1 つずつ固定で割り当てる。各型 10〜11 人、同じ国の 4 人はみな違う型。割り当ては表として Contract と試験に書き、式や乱数に頼らず読める形にする。毎レース同じ人は同じ型。
7. 誰が走るか（64 人から 24 人）は、今の UE の RaceRoster::Build と同じ結果になる抽選を Rust に写して決める（C++ と Rust に同じ試験の値を置き、両方で確かめる。DriverBios.h と driver_bios.py の先例）。誰がどの車に乗るかは、個性が on のとき、Formula と GT3 は今と同じく `pace + 予選の揺らぎ` の順に並べ（車の番号 = グリッドの位置のまま）、Road は今と同じく席をくじで決める。UE は「この車は誰か」を sim から読む。個性が off のときは、今の UE の抽選と今の能力値のまま。チーム・車の色は車の番号に付いたまま、女性の名の車（3・8・13・19・23 番）も今のまま。
8. 見せる場所は、グリッドの紹介（「#1 H. TAKAHASHI JPN / Azure Kite Racing / 攻めのアタッカー」の形）、バトルの表示（名前の下に型の短い名前）、見ている車のパネル（順位表の下のパネルの作り直しが master に入っているときだけ、1 行）。順位表（タワー）には出さない。言葉は字幕の設定（英語字幕 / 日本語字幕）に合わせる。起動オプション -SimAppNoPersona で画面と実況の個性を全部消す。
9. 実況は、1 レースに紹介の文が最大 4 回（画面に映っている車、1 人 1 回）、出来事に結び付けた文が最大 4 回。経歴の話とは別に数えるが、同じ人について続けて話さない。英語の声と日本語字幕。日本語の声は、実況の作業の決定に合わせる（まだ決まっていなければ作らない）。
10. 出来事に結び付けた文は、その出来事がレースの計算の記録に実際にあるときだけ話す。記録に無い「今日の走り」を作らない。
11. 製品のプリセット（Pb2Config::app、app_gt3、app_road、app_road_laps）で個性を on にするのは、第5段のあと KJ が言ったときだけ。それまではスイッチを切ったまま master に入れられる形にする。
12. 止まる所は各段のあと。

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
2. 走らせた回は target\personality-YYYYMMDD\runs\<連番>_<名前>\ に、引数、コミット、ログ、drive_review の CSV（車ごと・人物ごとに後で集計できる列）を残し、runs\index.csv に 1 行足す。あとで一部を見たいときは、まずこのログを読む。一部を見るためだけにレースを走らせ直さない。
3. 型ごとの違いは、まず短い場面で測る（2 台だけの追い抜きの場面、スタートから 1 コーナーまで、8 周のピットの前後）。途中から再開する仕組み（PR #91）が master に入っていれば、それで場面の少し前から始める。フルレースの一括の測定は、全部の段が終わって master に入れる前に 1 回だけ。長いので、見込みの時間を書いて KJ の「はい」のあと。
4. 測っている値が外れたら、その時点で打ち切る。残りは走らせない。
5. 製品プリセットのダイジェスト 7 種（下の「言葉の意味」）は、その段の差分がレースの計算か assets に触れたときだけ、段の終わりに 1 回。cargo test --release の全部は KJPC で回さず、CI に任せる。
6. ゲートは緩めない。ダイジェストの完全一致、見た目の確認、耳での確認を省かない。
7. 報告に、走らせた回数と時間（フルレース、打ち切り、ログで済ませた回数）を書く。

## 言葉の意味
- 人物: RaceRoster.h の 64 人の 1 人。番号（pool の番号、0 始まり）が同一性。名・苗字・国は今の表のまま。
- 個性（型）: 上の 6 つのどれか。人物ごとに固定。
- 個性の値: 型の値に人物ごとのばらつきを足し、レースごとの調子を揺らしたあとの DriverModel。
- 製品プリセットのダイジェスト 7 種: master にある docs/audit/2026-12-21/audit_digest.rs.txt を crates/sim-session/examples/audit_digest.rs に一時的に写し、`cargo run --release -p sim-session --example audit_digest -- <case> <ticks>` を app5 30000、gt3_5 30000、gt3_5_rain 30000、gt3_8 48000、legacy 9000、road 30000、road_rain 30000 で取ったもの。基準のコミットと各段の最後で取る。個性のスイッチが off の間は 1 ビットも違わないこと。写したファイルは終わったら消し、コミットしない。
- 個性が走りに出ている: 第1段で決めた指標で、型の違いが、型の名札をくじで付け替えた比較（下の「偽の比較」）より大きく、決めた向きに出ていること。
- 偽の比較: 同じ値の組のまま、型の名札だけを人物の間でくじで入れ替えて同じ集計をしたもの。名札に意味がなければ、本物の差もこの程度にしかならない。本物の差がこれを超えることを確かめる。

## 絶対にしないこと（KJ が言うまで）
- GitHub への push、PR の作成・更新・マージ、ブランチの削除。ローカルの master を変えること。
- 配布版（dist\）、デスクトップのショートカット、reflect_to_desktop.ps1。package_app.ps1 は作業フォルダの検証用の出力（target\app1\package_*）にだけ使い、ショートカットを変えない。
- crates/sim-driver/**・crates/sim-vehicle/**（凍結クレート）と crates/sim-core/src/world.rs の変更。走りの判断を変えたくなったら、案として報告に書く。
- 車の諸元（assets/vehicles/*.spec.json）、コース、走行ライン。
- RaceRoster.h の 64 人の表・チームの表・車の色の変更、DriverBios.h と driver_bios.py の経歴の文の変更。
- FFI の今ある関数と構造体（SimRaceSetup、SimCarStatus ほか）の形を変えること。足すのは新しい関数だけ。
- 個性で v_max、ラップタイム、グリップ、エンジンの出力を直接変えること（DriverModel のコメントと CLAUDE.md 5 節）。個性が変えるのは DriverModel の値だけ。
- 実況で、記録に無い出来事を語ること。実在の人物やチームを思わせる呼び名や話。
- 準備で見つけた「ほかの走っている作業が変えているファイル」の変更（止まる条件を見る）。
- ほかのセッションの作業フォルダを消す・動かす・ブランチを切り替えること。本体のフォルダのブランチを切り替えること。KJ のコミットしていない変更の stash・破棄・コミット。
- 新しい外部のクレートやソフトを入れること。要るなら止まって聞く。
- 自分が起動していないプロセスを止めること。

## 止まる条件（止まって KJ に報告し、返事を待つ）
- コミットしていない変更が本体にある、作業フォルダが作れない、fetch が失敗した。
- 準備 4 で、走行ロジックの作業（driving-v2-* など）が origin/master にまだ入っておらず、crates/sim-session/src/lib.rs か crates/sim-driver/ を変えている。このときは第0段と第1段（読むだけと文書だけ）まで進めて止まり、「走行の作業が master に入ってから第2段に進むか、今の master で進めて後で取り込み直すか」を聞く。
- 第3段の前に、最適化（optimize-*）や順位表の下のパネルの作り直しの作業ブランチが、master に入らずに同じ UE のファイルを変えている。第4段の前に、車の音の作業（sound-*）が master に入らずに RaceAudio.* を変えている。
- 自分の変更で、スイッチが off のままの製品プリセットのダイジェストが 1 つでも変わった。すぐ戻し、原因を記録してから止まる。
- 第2段で、ある項目の値を型ごとに変えても、測った走りに差が出ない（例: 今の master の defending_skill）。sim-driver を直さずに止まり、どの項目がどの判断に効いていないかを報告する。
- 型ごとの差が偽の比較を超えず、型の値を範囲の中で 2 回直しても届かない。合格の基準を緩めたくなったときも止まる。
- 個性を on にしたとき、接触の強さの合計、スピン、リタイアが合格の基準を超え、2 回直しても下がらない。
- 第1段の点検で REJECTED になり、直しても通らない。
- 外部のクレートやツールを入れないと続けられない。

## 準備（本体のフォルダは何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel`、`git remote -v` に github.com/oh12kj-dot/Racing）。CLAUDE.md の冒頭どおり `py -I tools/clean_workspaces.py check` を実行する。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧とブランチ名を報告する。
3. 次を記録する（最後に変わっていないことを確かめる）: 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`、`git fetch origin` のあとの `git rev-list --left-right --count master...origin/master`（差があれば一覧にする。直さない）、`dist\RaceSpectator\SOURCE_COMMIT.txt`、デスクトップのショートカットの TargetPath と Arguments（読むだけ）。
4. 走っているほかの作業を調べる。`git branch -a --no-merged origin/master` と `git worktree list` で、まだ master に入っていないブランチと作業ツリーを並べ、それぞれが origin/master から変えているファイルのうち、crates/sim-session/、crates/sim-driver/、crates/sim-ffi/、ue/Source/RaceSpectator/ の RaceRoster.h・SimWorker.*・RaceBroadcastIntro.cpp・RaceBattlePip.cpp・RaceHud.*・RaceAudio.*・CommentaryMemory.h、tools/ue_build/ に入るものを一覧にする（`git diff --name-only origin/master...<ブランチ>`）。作業ツリーのコミットしていない変更も `git -C <作業ツリー> status --porcelain` で見る（読むだけ）。特に走行ロジック（driving-v2-*）、車の音（sound-*）、最適化（optimize-*）、途中から再開（snapshot-*）、順位表の下のパネル（名前は KJ の別の作業による。hud-*、panel-* などを探す）。走行の作業・音の作業・パネルの作業・途中から再開の仕組みが master に入っているかを、`git log origin/master --oneline` と HANDOFF.md で確かめて記録する。結果は docs/personality/YYYY-MM-DD/00-inventory.md の最初の節に書く。ここで止まる条件に当たったら、決められた所まで進めて止まる。
5. 作業フォルダとブランチを作る。本体のフォルダのブランチは切り替えない（ほかのセッションが同じフォルダを使っていることがある）。
   - tools/worktree/ に作業フォルダを作るスクリプト（最適化の作業 PR #88 が作る予定のもの）が origin/master にあれば、それで作る。無ければ `git worktree add build\wt-personality-YYYYMMDD -b personality-YYYYMMDD origin/master`（YYYYMMDD は今日。同じ名前があれば -2 などを付ける）。
   - 第3段からは UE を使うので、ue\Content は複製せず、`New-Item -ItemType Junction -Path build\wt-personality-YYYYMMDD\ue\Content -Target <本体の ue\Content>` でつなぐ。どちらの ue\Content をつなぐか（本体か build\release-trunk か）は HANDOFF.md の記述で決め、理由を書く。build\distribution と build\race-speech-generated も、要るならジャンクションでつなぐ。素材（ue\Content、音声バンク）を書き換えるのは第4段の音声の生成だけで、そのときは最適化の作業が決めた素材の印（build\locks\ など。あれば）に従う。
   - 続けて `git fetch origin personality-prompt-2026-12-26` と `git checkout origin/personality-prompt-2026-12-26 -- docs/personality/` で、このプロンプトを作業ブランチに取り込み、最初のコミットにする。
   - 以後の作業はこの作業フォルダで行う。`git rev-parse HEAD` を「基準のコミット」として記録する。
   - tools/clean_workspaces.py が消す対象にならないよう、build\.keep-workspaces.json の書き方（docs/retention.md）に合わせて印を付ける（既存の印は消さない）。
   - cargo の target は作業フォルダの中にする（ほかのセッションのビルドとロックを取り合わないため）。
6. ほかのセッションとの重なり: KJPC で最適化の作業が速さを測っている間に cargo や UE を回すと、その測定が汚れる。長く回す前に `Get-Process` で UnrealEditor・RaceSpectator・UnrealBuildTool・ShaderCompileWorker を見て、測定中らしければ 5 分待つか、短い作業を先に進める。ほかのセッションのプロセスは止めない。
7. 結果の置き場所: target\personality-YYYYMMDD\（git の外。ログ、CSV、画像、音声の確認用の束）。文書は docs\personality\YYYY-MM-DD\ に置き、作業ブランチにコミットする。

## 最初に読むもの
1. CLAUDE.md（2 節の Opus の判断が要るもの、5 節の不変条件、9 節の検証の進め方）、AGENTS.md、HANDOFF.md、ARCHITECTURE.md の 6 節（能力値の表）、DECISIONS.md の ADR の書き方、TESTING.md、docs/product-preset.md、docs/simapp-options.md。
2. 能力値: crates/sim-driver/src/model.rs（DriverModel と DriverState）と、各項目が使われている所（grep `\.aggression\b` など 14 項目全部）。decision.rs、planner.rs、interaction.rs、engagement.rs、ownership.rs、driver.rs の pressure_time_gap と risk_appetite、grip_belief.rs の TyreSkill。読むだけ。
3. 能力値の作り方: crates/sim-session/src/lib.rs の abilities()、seeded_field()、Road の倍率、Pb2Config の seeded_field・spectator_road・spectator_gt3_expanded、crates/sim-core/tests/pb2_scratch/identity.rs（abilities の SHA-256 の試験）、crates/sim-wasm/src/lib.rs の spawn_driver。
4. 名前と経歴: ue/Source/RaceSpectator/RaceRoster.h（Pool、Teams、DriverVoiceFemale、Build、Label、Introduce、SubtitleEn/Ja）、DriverBios.h、tools/ue_build/driver_bios.py、docs/driver-backstories.md（とくに 0 節と 7 節 Q1）。
5. FFI と UE の受け取り: crates/sim-ffi/src/lib.rs（SIM_FFI_ABI_VERSION、SimRaceSetup、SimCarStatus、sim_race_passes）、crates/sim-ffi/include/sim_ffi.h、UE の SimWorker.*、SimRecording.*、RaceSpectatorGameMode.cpp（RaceRoster::SetSeed を呼ぶ所）、RaceSpectatorGameModeSeries.cpp。
6. 画面: RaceBroadcastIntro.cpp、RaceBattlePip.cpp、RaceHud.cpp（見ている車のパネル）、RaceSettings.cpp（字幕の言葉の設定）。
7. 実況: RaceAudio.cpp・RaceAudio.h（DispatchScored、DispatchBackground、DispatchBio、PlayComposed、CalloutClips）、CommentaryMemory.h、docs/commentary/design-contract.md と design-contract-2.md、docs/commentary-common-gaps.md、docs/screen-match.md、tools/ue_build/README-speech.md、render_race_speech.py、render_broadcast_intonation.py、check_voice_semantics.py、distribution.py の SPEECH_BANK_SIZES。
8. 走行の作業が master に入っていれば: docs/driving/ の Design Contract と結果、そのスイッチ（例 set_racecraft_v2）、指標の道具（M1〜M5）、性格の値をどの判断に使ったか。

## 役割の読み替え（CLAUDE.md の Opus・Sonnet）
- 調べるのも直すのも、この作業をしている自分が行う。
- この作業は CLAUDE.md 2 節の「複数サブシステムの契約を変える変更」（sim-session、sim-ffi、UE の名前、実況）に当たるので、第1段の Design Contract を実装の前に独立した点検に回す。Claude Code なら Opus のサブエージェントに、Codex なら別のセッションかサブエージェントに、Contract と第0段の結果を渡して APPROVED / APPROVED WITH NOTES / REJECTED で答えてもらう。本当の Opus が使えないときはそう書く。第2段〜第4段の報告の前にも、同じ形で点検を受ける。
- 凍結範囲・不変条件・Contract の外に及ぶ変更は、自分で決めずに止まって KJ に聞く。
- コミットは小さく分ける。説明に、何を・なぜ・どう確かめたかを書く。

## 第0段: 棚卸しと、今の能力値の効き方（何も変えない）
結果は docs/personality/YYYY-MM-DD/00-inventory.md と abilities-use.csv。数字は grep やスクリプトで出し、出し方も書く。
1. DriverModel の 14 項目ごとに、使われている所（ファイル、関数、何の判断に効くか、走行の作業のスイッチが on のときだけ効くか）を abilities-use.csv に 1 行ずつ書く。使われていない項目をはっきり書く。
2. 今の能力値の作り方を、クラスごと（Formula、GT3、GT3 の 6 車種、Road）に書く。seeded_field の揺らぎの大きさ、Road の倍率、どの試験が abilities の値やハッシュを固定しているか（identity.rs など）。
3. 名前の流れを書く: RaceRoster::Build がいつ呼ばれ、どこで名前が使われるか（順位表、紹介、字幕、苗字の声、場内放送、シリーズの記録、経歴）。pool の番号に結び付いているもの（声の部品、経歴）と車の番号に結び付いているもの（チーム、色、女性の名、無線の声）を分けて表にする。
4. 今の能力値が走りにどれだけ効いているかを、すでにあるログから測る。走行の作業が master に入っていれば、その記録の CSV を使う。無ければ drive_review を GT3 と Road の 5 周で各 4 seed だけ（決めた秒数まで）走らせる。車ごとに、aggression・overtaking_skill・risk_tolerance・consistency・error_rate・tyre_management と、抜いた回数、抜こうとした回数（横に並んだ回数）、抜かれた回数、接触の強さの合計、スピン、ラップタイムのばらつき、タイヤの減りの相関を出す。走行の作業のスイッチが master にあれば、on と off の両方で（on は自分の測定の中だけ）。
5. 実況で、人物について話す所（経歴、苗字の呼びかけ、ドライバー・オブ・ザ・デイ、シリーズ）と、その上限・間隔・screen-match の決まりを表にする。
6. 第1段で決めることの候補（「守った」の出来事の決め方、UE に渡す形）と、気になる点を書く。
7. ここで報告して止まる。報告: どの能力値が今の走りに効いていて、どれが効いていないか（数字つき）、名前の流れの表、個性を走りに出すために走行の作業の何が要るか。

## 第1段: 設計（Design Contract）
docs/personality/YYYY-MM-DD/DESIGN-CONTRACT.md に書き、DECISIONS.md に ADR を 1 つ足す。書いたら独立した点検を受け、報告して止まる。決めること:
1. 型の表: 6 つの型の値（上の既定の表から、第0段で効き方が分かった項目を直す。範囲は今の abilities() の範囲の中）、人物ごとのばらつき（±0.05）の作り方、型で決めない項目の作り方（人物の番号から決まる乱数。今の abilities() と同じ範囲）。
2. 64 人の割り当ての表（各型 10〜11 人、同じ国の 4 人はみな違う型）。表と、その性質を確かめる試験。
3. 名前と車を結ぶ仕組み: Rust に写す抽選（RaceRoster::Build と同じ結果。C++ と Rust に同じ試験の値）、個性が on のときの「誰がどの車か」の決め方（Formula・GT3 は予選の順、Road はくじ）、off のときは今のまま。UE が sim から読む関数（例 `sim_race_driver_identity(race, car, *pool, *persona)`。名前と形はここで決める）と、ABI の版を上げるか（足すだけなので既定は 5 に上げ、UE は 4 の DLL でも動くように今の抽選に戻る）。記録と再生（SimRecording、seek）で人物がずれないこと。シリーズで人物が保たれること。
4. スイッチ: Pb2Config に足す項目（例 `driver_personas: bool`）。off のとき今と 1 ビットも違わないこと（abilities の SHA-256 の試験とダイジェスト 7 種）。製品のプリセットでは off のまま。
5. 走りに出ているかの指標と基準（下の「合格の基準」を、第0段の数字から具体的な値にする）。測る場面と長さ（短い場面を先に）、偽の比較の作り方（くじの回数、seed）。結果を見てから基準を変えない。
6. 画面の形: 3 つの場所それぞれの文字の形、長さの上限、英語と日本語、色（型ごとの色を使うなら、車の色と紛れないこと）、-SimAppNoPersona。
7. 実況の形: 紹介の文（型ごとに英語 3 通り以上、苗字の部品とつなぐ）、出来事の文（型ごとに、どの記録があれば話すか。例: アタッカー = 直前 10 秒以内にその人が抜いた記録、鉄壁 = 後ろの車が決めた秒数以上 1 秒以内にいて、順位を守ったまま離れた、タイヤの達人 = 最後の 2 周のペースが周りより速い、精密機械 = ラップタイムのばらつきが場の中で最小）、上限と間隔、経歴と同じ人に続けて触れない決まり、screen-match（映っている車について話す）、check_voice_semantics.py で確かめる項目。経歴の契約（docs/driver-backstories.md）のどこを引き継ぎ、どこを変えるか（7 節 Q1 を引き受ける）。
8. 変えないもの: 凍結クレート、world.rs、車の諸元、名前と経歴の表、FFI の今ある形、スイッチ off のときのダイジェスト。
9. ほかの作業とぶつかる所と順番（このプロンプトの「走っている作業との関係」を、準備 4 の結果で書き直す）。

## 合格の基準（第1段で具体的な値にする。既定の考え方）
1. スイッチ off: 製品プリセットのダイジェスト 7 種が基準と 1 ビットも同じ。abilities の SHA-256 の試験がそのまま通る。
2. 名前の一致: 個性 on で、Rust の抽選と C++ の抽選が、試験の seed すべてで同じ 24 人を選ぶ。UE の画面の名前、苗字の声、経歴が、sim の人物と全部の車で一致する（記録と再生、seek のあとも）。
3. 走りの違い（個性 on、走行の作業のスイッチも on の測定）: 少なくとも次が、決めた向きに、偽の比較の差の 2 倍以上で出る。アタッカーは、速さで勝っている場面で抜きにいく割合が鉄壁・精密機械より高い。鉄壁は、後ろに速い車がいる場面で順位を守った割合が全体より高い。精密機械はラップタイムのばらつきが全体より小さい。タイヤの達人は 8 周のレースの後半のタイヤの減りが全体より少ない。荒削りはミスとスピンが全体より多い。策士の指標は第1段で決める。
4. 速さの公平: 1 台だけで走ったとき、どの型の平均のラップタイムも、全体の平均から 0.2% 以内（既定 3）。
5. 安全: 個性 on の接触の強さの合計（drive_review の score）、100 kN を超える接触、スピン、リタイア、コース外の時間が、走行の作業の合格の基準（同じ測り方）を超えない。
6. 画面: 3 つの場所の画像（英語字幕と日本語字幕）で、文字が切れない・重ならない・名前と型が sim と一致。
7. 実況: check_voice_semantics.py で、出来事の文の前にその記録がある（100%）、上限と間隔を守る、映っている車の話（screen-match の決まり）。KJ が聞く確認の束。

## 第2段: レースの計算の側
1. Contract のとおりに、crates/sim-session/src/personas.rs（名前は Contract で決める）に、型の表、64 人の割り当て、人物ごとの値、Rust に写した抽選を作る。C++ と同じ試験の値を Rust の試験に置く。
2. Pb2Config にスイッチを足し、on のとき、abilities() と seeded_field の代わりに人物の値で車ごとの DriverModel を作る。off のときは今の道を 1 文字も変えずに通す。
3. sim-ffi に人物を返す関数を足す（今ある形は変えない）。crates/sim-ffi/include/sim_ffi.h も同じに直す（第3段まで UE は呼ばなくてよい）。
4. 試験: 型の表と割り当ての性質、抽選の一致、off のときの abilities の SHA-256、on のときの決定性（同じ seed で 2 回同じ）、FFI の関数。
5. 短い場面で型ごとの違いを測る（合格の基準 3・4・5）。先に短い場面（2 台の追い抜き、スタートから 1 コーナー、1 台だけの周回）、最後に段の一括を 1 回。外れたら打ち切り、型の値を範囲の中で直す（2 回まで）。
6. 段の最後（その段の差分が触れたものだけ。cargo test --release の全部・clippy・fmt は CI に任せる。上の「検証の決まり」の 2026-12-28 の改訂）: cargo test --release（既存の失敗は master と同じ 2 件だけ）、clippy、fmt、ダイジェスト 7 種（off）、WASM とネイティブの一致（tools/race_digest_wasm.mjs と race_digest。できないときはそう書く）。独立した点検を受け、報告して止まる。報告に、型ごとの数字の表と、偽の比較との差を入れる。

## 第3段: 画面
1. 準備 4 の調べ直し（最適化とパネルの作業が、同じ UE のファイルを master の外で変えていないか）。変えていれば止まる。
2. RaceRoster.h と SimWorker で、sim が人物を返すときはそれを使う（返さない古い DLL や個性 off のときは今の抽選）。苗字の声・経歴・シリーズが同じ人物を指すことを確かめる。
3. グリッドの紹介、バトルの表示、見ている車のパネル（パネルの作り直しが master に入っているときだけ）に型の名前を出す。字幕の言葉の設定に合わせる。-SimAppNoPersona と docs/simapp-options.md、tools/list_simapp_options.py。
4. 確かめ: UE のビルド、決めた seed で 3 つの場所の画像（英語・日本語）、-SimAppScript で紹介とバトルの場面を自動で撮る。数字（名前と型が sim と一致）は記録から確かめる。KJ が見る画像の束を target\personality-YYYYMMDD\screens\ に置く。
5. 独立した点検を受け、報告して止まる。

## 第4段: 実況
1. 準備 4 の調べ直し（車の音の作業が master に入ったか）。入っていなければ、文の表と音声の生成までにして、RaceAudio の変更の前で止まる。
2. 文の表（tools/ue_build/persona_texts.py など）: 紹介の文と出来事の文を、型ごとに英語と日本語字幕で書く。架空の呼び名だけを使い、褒めすぎ・けなしは避ける。check_voice_semantics.py の自己試験に、合格と不合格の例を足す。
3. 音声を事前に作る（Kokoro → 放送の声は Chatterbox。文面のハッシュのキャッシュで既存の文は作り直さない）。distribution.py の SPEECH_BANK_SIZES を直す。素材の印があれば従う。
4. RaceAudio に、紹介と出来事の話題を、話す価値で選ぶ仕組み（DispatchScored）の候補として足す。上限と間隔、経歴と続けない決まり、screen-match、FFactMemory・FHeardMemory との関係を Contract のとおりにする。-SimAppNoPersona で消える。
5. 確かめ: 決めた seed の 5 周レースを GT3 と Road で各 2 本だけ、ログ（voice_cast など）を残して走らせ、check_voice_semantics.py で合格の基準 7 を確かめる。KJ が聞く束（個性の文が入った場面ごとの短い音声と字幕）を target\personality-YYYYMMDD\listen\ に置く。
6. 独立した点検を受け、報告して止まる。

## 第5段: 全体の確認
1. このうち差分が触れたものだけ（cargo test --release の全部・clippy・fmt は CI）: ダイジェスト 7 種（個性 off）、cargo test --release の全部、clippy、fmt、WASM とネイティブの一致を 1 回。
2. 個性 on（走行の作業のスイッチも on）の一括の測定を 1 回: Formula・GT3・Road の 5 周を各 8 seed、GT3 と Road の 8 周を各 4 seed、雨を各 2 seed。合格の基準 3〜5 の表と、偽の比較。
3. UE のビルドと、作業フォルダ用のパッケージ（target\app1\package_*。ショートカットは変えない）で、決めた seed の 5 周を 1 本、画面と実況が出ることを確かめる。
4. 結果の文書 docs/personality/YYYY-MM-DD/RESULTS.md、HANDOFF.md の節、TODO.md（残り、KJ が決めること）、docs/driver-backstories.md の 7 節 Q1 に「この作業で引き受けた」と書く。
5. 報告して止まる。製品のプリセットで個性を on にするかは KJ が決める（on にすると、製品のダイジェストは設計どおりに変わる。その値も報告に書く）。

## 各段の報告の書き方
- 最初に、その段で分かったこと・できたことを 2〜3 行。次に、合格の基準の表（値と合否）、走らせた回数と時間、変えたファイル、残りの気になる点、KJ に決めてほしいこと（あれば、選択肢と既定）。
- 不合格や緩めた基準があれば、はっきり書く。
- 報告は docs/personality/YYYY-MM-DD/ の段ごとのファイルにも残し、作業ブランチにコミットする。
```

## 作ったときの調べ
- 調べたのは origin/master `8b4b8918`（2026-12-26）。走行ロジックのプロンプトは `driving-prompt-2026-12-25` の docs/driving/REBUILD-PROMPT-DRIVING.md（段階 4 で性格の値を判断に使う）。実況は master に入っている PR #76 の仕組み（`commentary-impl-2026-12-21` の残りはドキュメントとマージだけ）。
