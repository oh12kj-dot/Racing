# 実況と無線の変化 その2（PR #76 の取り込みと残りの実装）のプロンプト

2026-12-21 作成。Claude Code、Codex、そのほかのコーディング用 AI のどれに貼っても同じように動くように書いた共通版（ツールごとの版は作らない）。決めごとは [REBUILD-PROMPT-COMMENTARY.md](https://github.com/oh12kj-dot/Racing/blob/commentary-variety-2026-12-21/docs/commentary/REBUILD-PROMPT-COMMENTARY.md) の冒頭と同じ（特定のツールにしかない機能に頼らない、Design Contract は自分で書いて KJ の確認を取る、CLAUDE.md をファイルとして読んで守る）。

KJ の指示（2026-12-21）「まとめて」（KJPC で続きを進める貼り付け用のプロンプトにすること）を受けて書いた。1本で次の3つをする。
1. クラウドで実装したが一度もビルドしていない下書き PR #76 を、KJPC でビルドし、音声を作り、繰り返しが減ったかを測り、耳で確かめ、エラーを直す。
2. その上に、#76 で残した項目（スピン・接触のリプレイ実況、記録の数字からのコーナーごとの走りの比較、盛り上がりの段階、レース前の枠、作戦の説明）を実装する。
3. シリーズ（選手権）と日本語の音声は、KJ が決めること（点数の表、順位表を画面に出すか、使う声）を聞いてから実装する。

## 今の状態（2026-12-21、ブランチ `commentary-impl-2026-12-21`、下書き PR #76）
- 中身: 静かなときの話題を点数で選ぶ（`FRaceAudio::DispatchScored`）、事実の記憶（同じ差は変化がなければ言わない、同じ2台は 60 s あける）、前のレースで聞いた文の記憶（`GameUserSettings.ini` の `[RaceSpectator.SpeechHeard]`）、間（追い抜きの直前は黙る）、名前の呼び方、新しい cue 146〜160、スロット 233〜238、バンク 3238 本。各部分のスイッチ（`-SimAppNoTopicScore` など）。契約は docs/commentary/design-contract.md、記録と手順は docs/commentary/notes.md。
- 2026-12-23 に origin/master（`d333dc26`、監査の修正 #78 を含む）を取り込み、衝突した3ファイル（RaceAudio.h の include、distribution.py の受け付けるバンクの本数、HANDOFF.md）を両方の変更を残して解いた。2026-12-24 に `49373607`（監査 §6、会場その2、市販車の外装）も取り込んだ（衝突は HANDOFF.md だけ）。master にはレース前に 25 秒グリッドと会場を映す時間（`UpdateGridShow`、場内アナウンスだけが話す）と、実況が鳴っている間は場内アナウンスが待つ仕組み（`CommentaryCovers`）が入っている。
- **UE でビルドしていない**。コンパイルとテストを確かめたのは、エンジンを使わない部品（`CommentaryMemory.h`、`SeriesStore.h`、`tools/commentary_tests/`）と Python の表と検査ツールだけ。`RaceAudio.cpp`・`RaceAudio.h` の変更は未コンパイル。
- 音声（3238 本のバンク）は作っていない。レースを走らせた実況のログと耳での確認もない。
- 残した項目（notes.md の「やっていないこと」）: N スピン・接触のリプレイ実況、I コーナーごとの走りの比較、K 盛り上がりの段階（今は終盤の差の熱い一言 cue 159 だけ）、Q レース前の枠、H 作戦の説明（今は「まだ止まっていない」cue 158 だけ）、S シリーズの組み込み（`SeriesStore.h` は未接続）、T 日本語の音声。

## 渡し方
1. KJPC で、使うコーディング用 AI を Racing の作業フォルダで起動する。UE のビルドと音声の作成は KJPC でしかできないので、クラウド上で動く版は使わない。
2. 下の「プロンプト」の節の中身（```text から ``` の間）を、最初のメッセージとしてそのまま貼る（同じ中身を `COMMENTARY-2-prompt.txt` としても渡してある）。
3. AI が止まって聞いてきたら答える。止まるのは、コミットしていない変更が見つかったとき、#76 のビルドと計測と試聴が終わったとき、Design Contract を書いたとき（特に新しい文の一覧）、各段のあと、音声を作り直す前、シリーズと日本語の音声の前（KJ が決めることを聞く）、配布してよいかの確認。

## 渡す前に KJ が決めること
1. **話す量**: #76 と同じく、話す時間の割合 35〜45%、最長の無音 25 s 以内を目安にした。変えたければ書き換える。
2. シリーズと日本語の音声で決めることは、プロンプトの第4段で AI が聞く。前もって決めてあれば、第4段の「KJ に聞くこと」に答えを書き足してよい。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）の観戦画面の実況と無線の続きです。まず、クラウドで実装したが一度もビルドしていない下書き PR #76（ブランチ commentary-impl-2026-12-21）を KJPC でビルドして動かし、音声を作り、同じことの繰り返しが減ったかを測り、耳で確かめ、エラーを直します。そのあと、その上に残りの項目を実装します。ユーザー（KJ）の元の指摘は「同じことの繰り返しで、芸がない」です。話題を決まった順に回すのは、それ自体が機械的に聞こえるので禁止です（#76 の点数で選ぶ仕組みを使う）。

進め方は次のとおりです。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。CLAUDE.md の Opus と Sonnet の役割は、下の「役割の読み替え」に従います。各段を仕上げたら止まって報告し、KJ が続けるよう言ったら次へ進みます。
- 第0段: #76 を取り込み、ビルド、部品のテスト、音声の作成、8 レースの計測（変更前と変更後）、決定性、耳での確認をし、問題を直す。
- 第1段: N. スピン・接触のリプレイ実況。
- 第2段: I. 記録の数字からのコーナーごとの走りの比較、H. 作戦の説明。
- 第3段: K. 盛り上がりの段階、Q. レース前の枠。第1〜3段の新しい文の音声は、第3段のあとに1回にまとめて作る。
- 第4段: S. シリーズ（選手権）の組み込み、T. 日本語の音声。どちらも、下の「KJ に聞くこと」の答えをもらってから始める。
コースの見た目と場内アナウンスは別の作業（docs/venue/）なので、触れません。

## 最初にやること（準備。KJ は何もしなくてよい）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel` が通り、`git remote -v` に github.com/oh12kj-dot/Racing がある）。違ったら KJPC の中で Racing の作業ツリーを探す（`.git` があり上の remote を持つフォルダ。見つかったものが1つならそこへ移る）。見つからない、または2つ以上あって決められないときは、止まって KJ に場所を聞く。
2. `git status --porcelain` で、コミットしていない変更がないか確かめる。あれば何も変えずに止まり、変更のあるファイルの一覧と今のブランチ名を KJ に報告して、どうするか聞く（stash・コミット・破棄を自分で決めない）。
3. `git fetch origin master commentary-impl-2026-12-21` のあと、作業用のブランチ `commentary-variety-2-<今日の日付>` を `origin/commentary-impl-2026-12-21` から切って移る（`git switch -c commentary-variety-2-YYYYMMDD origin/commentary-impl-2026-12-21`）。master と commentary-impl-2026-12-21 には直接コミットしない。`git log --oneline origin/master..HEAD` に #76 のコミット（「Commentary variety」で始まるもの）があることを確かめる。2026-12-24 に origin/master（`49373607`、監査の修正 #78 と §6、会場その2、市販車の外装を含む）をこのブランチに取り込み済み（衝突は解いてある）。`git log --oneline HEAD..origin/master` が空でなければ（その後 master が進んでいれば）、マージせずにその差（コミットの一覧と、RaceAudio.* や tools/ue_build/ に触れているか）を KJ に報告して、取り込むか聞く。fetch が失敗したら、エラーをそのまま KJ に報告して止まる。
4. `py -I tools/clean_workspaces.py check` を実行し、FAIL があれば CLAUDE.md の規則どおりに扱う。

## 最初に読むもの
1. CLAUDE.md と HANDOFF.md。このリポジトリには AGENTS.md がないので、CLAUDE.md をこの作業の規則として読み、守る。凍結範囲、CRITICAL の不変条件（5節）、テスト、stop rule（4節）、環境の落とし穴（py を使う、clean_workspaces の確認など）、ビルドと配布の手順は、このプロンプトより優先する。ただし CLAUDE.md の Opus と Sonnet の役割分担は、下の「役割の読み替え」に従う。CLAUDE.md が参照するグローバル規則（~/.claude/CLAUDE.md）は読めなくてよい。
2. #76 の記録: docs/commentary/design-contract.md（スイッチ、点数の付け方、記憶、新しい cue、トレース、合格基準）、docs/commentary/notes.md（第0段の計測、使えるデータの表、やっていないこと、KJPC でやること）。元のプロンプトは origin/commentary-variety-2026-12-21 の docs/commentary/REBUILD-PROMPT-COMMENTARY.md（`git show origin/commentary-variety-2026-12-21:docs/commentary/REBUILD-PROMPT-COMMENTARY.md`）。その第2段 N・I・H・K・Q と第3段 S・T の要求は、この作業でも同じく守る。
3. 実況の経緯と契約（今も有効な規則が入っている）: tools/ue_build/README-speech.md、docs/race-voice-semantics.md、docs/race-voice-openings.md、docs/broadcast-liveliness.md、docs/screen-match.md、docs/commentary-common-gaps.md、docs/driver-backstories.md、docs/commentary-phase456.md（§2 の追い抜きの証拠、§4 のリプレイ実況）、docs/runtime-tts-verification.md、docs/broadcast-mix.md、docs/director-v1.md。
4. コード: ue/Source/RaceSpectator/ の RaceAudio.h・RaceAudio.cpp（`DispatchScored`、`JudgePrediction`、`LoadHeardMemory`・`SaveHeardMemory`、`PickWording`、`PlaySpeech`、`DispatchReplay`、`SetReplay`、`GatherPassEvidence`、`DispatchWrapUp`、`TakeRadioInserts`）、CommentaryMemory.h、SeriesStore.h、CornerTable.h、BroadcastReplay.*、RaceDirector*、RaceRoster.h、DriverBios.h、RaceSpectatorGameMode.cpp（`ScanIncidents`、`NoteContactsAndYellows`、`SetBroadcastContext`、リプレイの呼び出し、設定の読み書き）、RaceStartMenu.*、RaceHud.*、RaceSettings.*。
5. 音声と検査の道具: tools/ue_build/ の render_race_speech.py、commentary_variety_texts.py、phase456_texts.py、driver_bios.py、render_broadcast_intonation.py、master_broadcast.py、check_voice_semantics.py、voice_repeat_report.py、package_app.ps1、distribution.py。tools/commentary_tests/。

## 役割の読み替え（CLAUDE.md の Opus・Sonnet の役割）
- 「Opus の Design Contract を先に確定する」→ 第1段の前に、残りの項目（N・I・H・K・Q）の Design Contract を自分で書いて docs/commentary/design-contract-2.md に置き、KJ に見せて確認を取ってからコードを変える。第4段（S・T）の Design Contract は、KJ の答えをもらってから同じファイルに書き足し、もう一度確認を取る。第0段の修正は #76 の Design Contract（docs/commentary/design-contract.md）の範囲で直してよい。
- 「Sonnet が実装」→ この作業をしている自分が実装する。
- 「実装後に1回の bounded Opus audit」→ 各段を仕上げるたびに、差分を Design Contract と「変えないもの」に照らして自分で点検し、結果を docs/commentary/notes.md と報告に書く。別のモデルに独立して点検させられる環境なら、それを使ってもよい。
- stop rule の「Opus が次の修正を決めて事前登録する」→ 原因の証拠を取り、次の修正を notes.md に先に書いてから直す。同じ基準で2回不合格になったら、その項目の作り方全体を見直して notes.md に書く。
- 凍結範囲（crates/sim-vehicle/**、crates/sim-driver/**）、crates/** 全体、CRITICAL の不変条件、Design Contract の範囲の外に及ぶ修正は、自分で決めずに止まって KJ に聞く。

## 変えないもの（全段）
- crates/** のレースの計算（Rust）と、CLAUDE.md の5節の不変条件。走行・衝突・タイム・ピット戦略・結果。記録にない事実が要るときは、UE 側で記録から計算できる範囲に限る。それでも足りなければ止まって KJ に聞く。
- 記録で裏付けられないことは言わない。原因・故障・損傷・ペナルティ・セーフティカー・ミスの断定はしない。`render_race_speech.py` の `BANNED` と `BANNED_ALLOWED` を守り、新しい文も `check_tables()` で検査する。新しい文に人称代名詞（he/she/his/her）を入れない。
- 決定性: 文の選択は記録・シード・フレームのハッシュ（`SpeechHash`）と、保存した記憶（#76 の聞いた文、第4段のシリーズの記録）だけで決める。1 倍速以外では話さない。シーク・一時停止のあとに遡って話さない。同じシード・同じ設定・同じ保存状態なら同じ実況になる。
- 名前を言う文は、その車が画面に映っているときだけ（docs/screen-match.md）。リプレイの文は名前を言わない（docs/commentary-phase456.md §4.1）。
- 古いバンクでも動くこと: 新しい文やスロットがないバンクでは、その文を出さず（drop reason 1）、今までどおり話す。既存の cue 番号・スロット番号・ファイル名は変えず、新しいものは末尾に足す。新しいバンクの本数は package_app.ps1 と distribution.py の許す本数にも足す。
- 声は事前に作った音だけを鳴らす（ゲームの中で合成しない）。
- 実在の人物・放送局・実況者の声・決まり文句を真似ない。チーム名と選手は架空のまま。
- 話題を決まった順に回さない。新しい話題は #76 の `DispatchScored` の候補として足し、点数で選ぶ。
- 各項目に無効にするスイッチを付け、既定は有効にする（例: `-SimAppNoIncidentReplay`、`-SimAppNoCornerCompare`、`-SimAppNoStrategyTalk`、`-SimAppNoIntensityTiers`、`-SimAppNoPreRace`）。シリーズは設定のオン・オフで、既定はオフ。日本語の音声は設定で切り替え、既定は今の英語。

## 第0段 #76 の取り込みと確認
1. ビルド: HANDOFF.md の手順で Editor と Shipping をビルドする（tools/ue_build/build_app.ps1 など）。コンパイルエラーは、#76 の Design Contract の範囲で直してコミットする（直した所と理由を notes.md に書く）。UE の警告をエラー扱いする設定（変数の隠れ C4456〜C4458 など）にも注意する。
2. 部品のテスト: tools/commentary_tests/ の2本を、使える C++ コンパイラ（MSVC なら Developer PowerShell で `cl /std:c++17 /EHsc /W4 /D_CRT_SECURE_NO_WARNINGS /I ue\Source\RaceSpectator tools\commentary_tests\test_commentary_memory.cpp`、`test_series_store.cpp` も同様）で作って実行する。`py -I tools/ue_build/render_race_speech.py --count` が 3238、`py -I tools/ue_build/check_voice_semantics.py --self-test`、`py -I tools/ue_build/voice_repeat_report.py --self-test` が通ること。
3. 自己テスト: 既存の `-SelfTest`、`-SimAppDirectorTest`（`-nullrhi`）と、`tools/ue_build/run_m4.ps1 -Seed 1812594824` の A1〜A13（既知の A2・A3 は docs/broadcast-liveliness.md のとおり）。`cargo test --release`（crates は変えていないが、CLAUDE.md の規則どおり実行する。既知の失敗は HANDOFF.md にある）。
4. 音声: docs/commentary/notes.md の「KJPC でやること」3 のとおり、Kokoro を `--reuse` で bank-3000 から bank-3238 へ、Chatterbox の `_takes` を写してから render_broadcast_intonation.py、master_broadcast.py。作る前に本数と時間の見込み（約240本、30分前後）を報告に書き、そのまま進めてよい。`intonation-report.json` の失敗した文（Kokoro のまま残ったもの）を一覧にする。
5. パッケージ: `RACE_SPEECH_ASSETS` に新しいバンクを指定して package_app.ps1 -Config Shipping。素材の場所など、HANDOFF.md に書かれた今のパッケージの手順（例: `build/release-trunk` の素材を使う、`DefaultEngine.ini` の書き足しはコミットしない）に従う。master から入った場内アナウンスの音声（`build/venue-pa` または `RACE_PA_ASSETS`、docs/venue/notes.md）があればそれも入る。なければ古い2行のアナウンスのままでよいが、どちらで計測したかを notes.md に書く。デスクトップのショートカットへの反映はしない（KJ が「反映して」と言ってから）。
6. 計測: docs/commentary-phase456.md §11.1 と同じ 8 本（seed 1812594824・1・2・3 × 5周・8周、`-SimAppVoiceCastReport`、放送と車載の両方、並列数を上げすぎない）を、変更後と、変更前と同じ選び方（`-SimAppNoTopicScore -SimAppNoFactMemory -SimAppNoHeardMemory`、同じバンク）で走らせる。各トレースに `py -I tools/ue_build/check_voice_semantics.py --broadcast <trace>`（車載は `--radio`）と `py -I tools/ue_build/voice_repeat_report.py <trace>` をかけ、docs/commentary/design-contract.md 6節の合格基準と比べる。前のレースで聞いた文の効果は、空のプロファイルで同じ条件の2レースを続けて走らせ、`voice_repeat_report.py <2本目> --previous <1本目>` を `-SimAppNoHeardMemory` の場合と比べる。
   場内アナウンス（`FRaceVenuePA`）は実況の音が鳴っている間は待つ作り。計測のトレースに場内アナウンスの行が出ていれば、実況と重なっていないこと、実況の話す時間の割合が場内アナウンスのせいで大きく変わっていないことも見る。HANDOFF.md の会場その2の節にある「実況ありだとアナウンスの時刻が最大 3.1 秒ずれる」件は KJ の判断待ちなので、直さずに、新しい実況で値が変わったかだけを書く。
7. 決定性: 同じシード・空のプロファイルで2回走らせ、`voice_cast` の cue・tick・車・言い回しが一致すること。
8. 耳での確認: 8周のレース1本の放送と車載の音を target/commentary/ に書き出し、KJ が聞けるようにする。新しい文（予想と答え合わせ、追いつく見通し、物語の回収、ドライバー・オブ・ザ・デイ、ピットインの無線、ドライバーが差を聞くやり取り）が出た時刻の一覧を添える。
9. 不合格の基準や、話しすぎ・黙りすぎがあれば、原因を `voice_topic_score`・`voice_silence` から割り当て、#76 の点数（docs/commentary/design-contract.md 2節の基本点・倍率・基準 0.45）を直す。直した値は design-contract.md に書き戻す。
10. ここで止まって報告する（下の「報告」の項目）。

## 第1段 N. スピン・接触のリプレイ実況
1. 今のリプレイ（`FBroadcastReplay`、`AimInstantReplay`）は追い抜きだけを流す。スピン・接触・コースオフ（`FRaceIncidentNote` の Spin・Turned・Contact・major Off）の場面をインスタントリプレイとして流せるようにする。ディレクター（RaceDirector*）と BroadcastReplay* を変えるので、Design Contract に「どの出来事を、どの長さで、どの条件で流すか（上位の車、画面に映っていた、ほかのリプレイと重ならない、生中継の出来事を待たせない）」と、ディレクターの既存の検査（docs/director-v1.md、run_m4.ps1）が通ることを書き、KJ の確認を取る。
2. リプレイの文は解説だけ、名前なし（今のリプレイ実況と同じ）。種類: スピン（回った、立て直した）、接触（2台が当たった、どちらも走っている／一方が止まった、は記録で確かめてから）、コースオフ（大きく外れた、戻った）。原因・責任は言わない。リプレイの前置き（「もう一度見てみましょう」）と、明けたときの受けも足す。
3. 時刻の決め方は docs/commentary-phase456.md §4.2 と同じ（映像の中に収まる長さだけ、`voice_replay` に出す）。
4. 検査: check_voice_semantics.py に、リプレイの文が出来事のノートと合うこと、名前を言わないこと、映像の範囲に収まることを足す。

## 第2段 I. コーナーごとの走りの比較、H. 作戦の説明
I（記録の数字から言えることだけ）
1. UE 側で、各車がコーナー表（CornerTable.h）の各区域（進入・立ち上がり）とメインストレートの区間を通った時刻を、`FLineCross` と同じ形で記録する（シークで作り直す履歴として）。
2. 画面の2台について、直近の周のコーナーごとの時間差（どこで詰めて、どこで離されているか）、区間ごとの最高速の差、ブレーキを踏み始めた位置の差（記録の `Pedals.brake` から）を計算する。しきい値は Design Contract に書く（例: 1つのコーナーで 0.1 s 以上、2周続けて同じコーナー）。
3. 文の例: 「ヘアピンで毎周 0.1 秒詰めています」「ストレートの速さは前の車が上です」「ブレーキを前の車より奥まで我慢しています」。コーナー名は T 番号と種類（ヘアピン、S字など）だけ。タイヤの状態など、数字で裏付けられないことは言わない。
4. `DispatchScored` の候補として足す（同じ2台の 60 s 規則、事実の記憶はそのまま適用）。

H
1. 8周以上のピットのある形式で、記録で分かる作戦の事実を話す: 先に入った車と後から入った車の、両方が止まったあとの差（今の `PitComparison`）を、解説が「先に入った方が前に出ました。早めのピットが効きました」のように結果として説明する。「アンダーカット」「オーバーカット」の言葉は、記録で起きたことを確かめてから結果として使う。予想としては言わない。
2. タイヤの周回数の差、ペースモード（プッシュ／セーブ）の切り替えを、画面の車について話す候補を足す（記録の値がある所だけ）。

## 第3段 K. 盛り上がりの段階、Q. レース前の枠
K
1. 大事な場面（2台の差が縮む争い、首位の争い、終盤、ファイナルラップ、チェッカー）に、落ち着いた・普通・熱いの3段階の言い回しを用意する。今の calm／normal／hot（docs/broadcast-liveliness.md P4、render_broadcast_intonation.py の HOT・UP）を使う。
2. 差が周ごとに縮む同じ2台の争いでは、言うたびに段階を1つずつ上げ、並んだところ・抜いたところで最も熱くする。静かな周は落ち着いた声。熱い文の間隔の規則（20 s、終盤 12 s）は守る。
3. 段階の決め方をトレース（`voice_intensity tick= pair= tier= reason=`）に出し、検査に足す。
Q
1. master のレース前の 25 秒（`UpdateGridShow`、今は場内アナウンスだけが話し、実況はレースの始まりから）の中で、場内アナウンスと交互に話す形で、天気と路面、形式（周回とピット）、注目の争い（グリッドで並ぶ2台、予選の差の代わりにグリッドの並び）、架空の選手の一言（docs/driver-backstories.md と矛盾しない範囲）を話す。今の `CastGridPreview` と開幕の言い回し（docs/race-voice-openings.md）とつなぐ。グリッドで注目した車は、#76 の物語（`FStoryLedger`）の仕込みとして登録し、回収できるようにする。25 秒を延ばさない。場内アナウンスとどう分けるか（どちらが先か、重ならない決め方）は Design Contract に書き、KJ の確認を取る。

第1〜3段の新しい文と部品は、第3段のあとにまとめて1回でバンクに入れる（`--reuse`、Chatterbox は新しい分だけ）。作る前に本数と時間の見込みを KJ に見せて確認を取る。各段のコードは、文がないバンクでも動くので、音声の前にビルドと検査を進めてよい。

## 第4段 S. シリーズ、T. 日本語の音声（KJ の答えをもらってから）
第3段の報告のあとに、次をまとめて KJ に聞いて止まる。答えをもらうまで、S と T のコードは書かない（調べもの、試作の準備はしてよい）。

KJ に聞くこと:
1. シリーズの点数の表（仮の案: 1位から 25-18-15-12-10-8-6-4-2-1、リタイアは0点）。
2. 選手権の順位表を画面（HUD）に出すか、出すならどこにいつ出すか（例: レース前とレース後だけ）。
3. シリーズの長さ（何レースで1シリーズにするか、または終わりなし）と、シリーズの途中で形式（GT3／フォーミュラ／市販車、5周／8周）を変えてよいか。
4. 日本語の音声に使う声。候補を調べて、配布してよいライセンスのもの（Kokoro の日本語の声など）から2〜3つ選び、同じ3文（スタート、追い抜き、チェッカー）の試作を target/commentary/ja-samples/ に作って KJ に聞いてもらう。字幕の日本語と音声の日本語が違ってよいか（話し言葉に直すか）も聞く。

S（答えをもらってから）
1. `SeriesStore.h`（点数、順位、2人の間の追い抜きと接触、テキストでの保存）をゲームにつなぐ。シリーズの間は同じ24人（名前・国・チーム）で走るよう、シリーズの開始時に名簿をシードで決めて保存し、各レースはそれを使う（RaceRoster.h）。シリーズを使わないときは今のまま。
2. 保存は Saved 以下の1ファイルに、レースの終わりに1回。消す方法を用意する。開始画面（RaceStartMenu）にシリーズのオン・オフと、シリーズを新しく始める操作を足す。
3. 実況で使う: レース前に選手権の順位と注目の対決、前のレースからの因縁（`Rivals` が真の2人）、レース中の暫定の順位の入れ替わり、レース後の選手権の結果。言う事実はすべて保存した記録に裏付けられること。新しい文は `DispatchScored` の候補とまとめの段階として足す。
4. 決定性: 同じ保存状態・同じシードなら同じ実況。検査に、言った順位・点数・因縁が保存した記録と合うことを足す。
T（答えをもらってから）
1. 選んだ声で、今のすべての文に日本語の音声を作る（名前・数字の部品も）。設定で英語と日本語を切り替える。字幕の設定は今のまま。
2. 本数が今の倍近くになるので、作る前に生成時間とバンクのサイズ・メモリの見込みを出して KJ の確認を取る。

## 確かめ方（全段）
- UE と音声バンクは KJPC でビルドして確かめる。
- 各段のあとに、第0段と同じ 8 本を走らせ、check_voice_semantics.py（`--broadcast`、`--radio`）と voice_repeat_report.py で前後を比べる。スイッチで無効にした結果とも比べる。
- 同じシード・同じ保存状態で2回走らせ、`voice_cast` が一致すること。シリーズは、保存を空にした状態から2レース続けて、を2回比べる。
- 一時停止・シーク・2倍速・車載・手動カメラで、話さないこと、遡って話さないこと。
- 耳での確認用に、各段のあとに8周のレース1本の音声を target/commentary/ に書き出す。

## 記録とコミット
- 項目ごとにコミットし、作業用のブランチに積む。master と commentary-impl-2026-12-21 への push・マージはしない。GitHub への push も KJ が言うまでしない。
- docs/commentary/notes.md に、段ごとの変更・スイッチ・トレースの書式・計測の数値（前→後）・検査の結果・書き出した音声の場所・音声の本数と生成時間を書く。音声と大きな生成物は target/ に置き、コミットしない。HANDOFF.md の「実況と無線の変化」の項も今の状態に直す。
- デスクトップのショートカットが指す配布版への反映は、KJ が「反映して」と言ってから、HANDOFF.md の配布の手順で行う。

## 報告
第0段・第1段・第2段・第3段のあとと、第4段の前（KJ に聞くこと）と、第4段のあとに、次を報告する。報告のあとは止まって、KJ の返事を待つ。
- 直した項目と、聞いてほしい音声の場所と時刻（どこで何が変わったか、短く）。
- 繰り返しの基準の数値（変更前→変更後）と合否: 5分以内の同じ文、同じ差の言い直し、名前で始まる割合、埋め草の種類ごとの割合、前のレースと同じ文の割合、話す時間の割合、最長の無音。
- 既存の不変条件・screen match・決定性・ディレクターの検査の結果。
- ビルドで直したエラー（第0段）、新しい文と部品の本数、音声バンクの本数、生成にかかった時間、Kokoro のまま残った文。
- 言えなかったこと（記録の値が足りず外した部分）と、その理由。
```
