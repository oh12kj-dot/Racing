# 実況と無線の変化 — 作業記録（2026-12-21、クラウド）

ブランチ `commentary-impl-2026-12-21`（`origin/master` `abd3c6a0` から。2026-12-23 に `d333dc26` を取り込み）。契約は `design-contract.md`。UE のビルドと音声の生成はクラウドではできないので、KJPC での手順を最後に書いた。

## 第0段 計測と棚卸し
UE が動かないため、実況の実際の発話ログ（`voice_cast`）はまだ取れていない。代わりに次を測った。

### 文の表（`render_race_speech.py` から数えた。実測）
| | 変更前 | 変更後 |
|---|---|---|
| バンクの本数 | 3000 | 3238 |
| 放送の場面（cue） | 98 | 112 |
| 言い回しが1つ／2つの放送の場面 | 18／47 | 18／45 |
| 4つ以上の放送の場面 | 14 | 24 |
| 「Copy」で始まる無線の返事 | 33 本中 23 | 43 本中 23 |

### シミュレーター（`sim-session`、`Pb2Config::app(true, 8)`、車は gt_proto_a、0.5 s ごと。実測）
使った一時プログラムは `crates/sim-session/examples/` に置いて走らせ、コミットしていない（crates を変えないため）。中身: `RaceSession::new_with_config` で走らせ、`car_status()` の順位・周回・s・interval を 0.5 s ごとに書き出す。
| seed | レースの長さ | P2〜P16 に 1.0 s 以内の2台がいる時間 | P2〜P5 で 1.0 s 以内 | 同じ2台が連続順位・1.0 s 以内のまま続く最長 |
|---|---|---|---|---|
| 1812594824 | 688 s | 100% | 87% | 342 s |
| 1 | 684 s | 100% | 62% | 656 s |
| 2 | 687 s | 100% | 26% | 326 s |
| 3（途中まで） | 432 s | 99% | 80% | 348 s |

### コードの規則から（推定ではなく規則の読み）
- 変更前の埋め草は決まった順で、1番目が画面の2台の差（`CastGapChasing`、言い回し2つ、回数とペアの制限なし）。2台が連続順位で映る限り、埋め草の間隔（28/24/16 s）ごとにこれが選ばれる。上の計測のとおり、言える状態はほぼ常にある。
- 別に `CastOnAirBattle` が 25 s ごと（同じ2台は 40 s）。言い回しは違っても同じ事実。
- 名前で始まる文 72%、8周で約66発話（`docs/commentary-phase456.md` §1 の実測）。

### 使えるデータ（`SimCarStatus`）
| 値 | 使える | 使った所 |
|---|---|---|
| 順位、周回、s、t、速度 | ○ | 差、2台、追い抜き、見通し |
| ライン通過の時刻（UE 側の履歴 `LineCross`） | ○ | 差、前の周の差（見通し・差の変化） |
| ピットの状態、ストップ回数 | ○ | ピットインの無線、まだ止まっていない |
| タイヤの種類・周回数・温度、燃料、ペースモード | ○ | 既存の無線（温度、プッシュ／セーブ）。放送の作戦の話にはまだ使っていない |
| リタイアの理由（DNF） | ○ | ドライバー・オブ・ザ・デイから除く |
| ブレーキ・アクセル（`Pedals`） | ○ | 既存の追い抜きの理由。区間ごとの走りの比較（I）はまだ |
| レースをまたぐ成績 | × | 保存していない。名前も毎レース選び直す（`RaceRoster.h`）→ `SeriesStore.h` を用意 |

## 第1段・第2段 実装
`design-contract.md` の 2〜3 節のとおり。新しいファイル: `ue/Source/RaceSpectator/CommentaryMemory.h`、`ue/Source/RaceSpectator/SeriesStore.h`、`tools/ue_build/commentary_variety_texts.py`、`tools/ue_build/voice_repeat_report.py`、`tools/commentary_tests/`。

### やっていないこと（理由つき）
- I（区間ごとの走りの比較）: 追い抜き以外で使う区間の時刻の記録が UE 側にない。作るなら `FLineCross` と同じ形で区間の通過時刻を持つ。
- K（盛り上がりの波）は、終盤の差の縮まりの熱い文（cue 159）だけ。周ごとに段階を上げる仕組みは、3段階の声を場面ごとに作る必要があり、今回は入れていない。
- N（スピン・接触のリプレイ）: ディレクターと `FBroadcastReplay` を変える必要があり、プロンプトでも KJ に聞く項目。
- Q（レース前の枠）: 既存のグリッド紹介と開幕の文のまま。
- S の組み込み、T: `design-contract.md` 4節。
- H は「まだ止まっていない」だけ。アンダーカットの結果の説明はまだ。

## 第3段 U（その場で文を作る方式）の評価
- 利点: 名前・数字・出来事を自由に組み合わせた文が言える。言い回しの在庫切れがなくなる。
- 問題: `docs/runtime-tts-verification.md` のとおり、ゲームの中の合成はフレーム時間を悪化させる。別プロセス・別PCで作っても、1文の遅れ（1〜4 s）が中継の間に合わない場面がある。文の中身を作るのに言語モデルを使うと、記録にない事実を言う危険があり、今の「言えないことは言わない」の検査が文ごとに必要になる。音声ファイルの事前検査（文字起こしの照合）もできない。
- 判断材料: まずこの変更（点数で選ぶ、記憶、新しい文）で繰り返しがどこまで減るかを測り、それでも足りない場面だけを候補にする。

## クラウドで通した検査
- `tools/commentary_tests/test_commentary_memory.cpp`、`test_series_store.cpp`: g++ と clang++ で `-Wall -Wextra -Werror -Wshadow`、合格。
- `render_race_speech.py --count` = 3238、`check_tables()` 合格（BANNED、役、無線の数字の言い出し）。
- `check_voice_semantics.py --self-test` 合格（新しい不合格の例を含む）。
- `voice_repeat_report.py --self-test` 合格。
- `test_distribution.py`: 1件エラー。変更前の master でも同じエラー（`packaged English speech bank: missing/empty`）で、この変更によるものではない。
- `cargo test`: 実行していない。crates は変えていない（`git diff origin/master -- crates` が空）ので、結果は master と同じはず。

## クラウドでできていないこと
- `RaceAudio.cpp`・`RaceAudio.h` の変更は**コンパイルしていない**（UE がない）。KJPC のビルドで最初に確かめる。
- 音声（Kokoro・Chatterbox・マスタリング）は作っていない。
- レースを走らせた実況のログ、耳での確認。

## KJPC でやること（この順に）
1. ブランチに移る: `git fetch origin` のあと `git switch commentary-impl-2026-12-21`。
2. UE のビルド（いつもの手順、HANDOFF.md）: `tools/ue_build/build_app.ps1`。**この変更はクラウドでコンパイルしていない**ので、エラーが出たらそのまま貼ってもらえれば直す。合わせて部品のテスト（g++ がなければ Developer PowerShell の `cl /std:c++17 /EHsc /W4 /D_CRT_SECURE_NO_WARNINGS /I ue\Source\RaceSpectator tools\commentary_tests\test_commentary_memory.cpp` と `test_series_store.cpp` で作って実行）。
3. 音声（約30分の見込み。前回の実績 Chatterbox 1本約1.6 秒からの計算。新しい放送の音声は約140本、無線は約100本）:
   - Kokoro: `py tools/ue_build/render_race_speech.py --model-dir <Kokoro のモデルのフォルダ> --reuse C:\AI\tools\kokoro\bank-3000 --out C:\AI\tools\kokoro\bank-3238`（最後に 3238 本と出ること）
   - `C:\AI\tools\chatterbox\bank-3000-cbf\_takes`（配布版の元。`bank-3000-cb` は女性の声の設定が古い）を `C:\AI\tools\chatterbox\bank-3238-cb\_takes` へ写す
   - Chatterbox（`C:\AI\tools\chatterbox\venv`）: `python tools/ue_build/render_broadcast_intonation.py --bank C:\AI\tools\kokoro\bank-3238 --out C:\AI\tools\chatterbox\bank-3238-cb`
   - 仕上げ: `python tools/ue_build/master_broadcast.py --bank C:\AI\tools\chatterbox\bank-3238-cb --out C:\AI\tools\chatterbox\bank-3238-mx`
4. パッケージ: `RACE_SPEECH_ASSETS=C:\AI\tools\chatterbox\bank-3238-mx` で `tools/ue_build/package_app.ps1 -Config Shipping`（デスクトップのショートカットへの反映は、確かめてから）。
5. 計測: docs/commentary-phase456.md §11.1 と同じ8本（seed 1812594824・1・2・3 × 5周・8周、`-SimAppVoiceCastReport`）を、変更後と `-SimAppNoTopicScore -SimAppNoFactMemory -SimAppNoHeardMemory`（変更前と同じ選び方）で走らせ、各トレースに `py -I tools/ue_build/check_voice_semantics.py --broadcast <trace>` と `py -I tools/ue_build/voice_repeat_report.py <trace>` をかける。続けて2レースの比較は `voice_repeat_report.py <2本目> --previous <1本目>`。
6. 聞いて確かめる: 8周のレースを1本、1倍速で放送と車載の両方。同じ言い回しが戻ってこないか、黙る時間が長すぎないか、新しい文（予想、見通し、ドライバー・オブ・ザ・デイ、ピットインの無線）のつながりが自然か。

## master の取り込み（2026-12-23）

- `origin/master` `d333dc26`（監査の修正 #78、場内アナウンス `FRaceVenuePA`、観客の土手など）をマージした。衝突は3ファイル。
  - `RaceAudio.h`: master の `#include "RaceVenuePA.h"` と、こちらの `#include "CommentaryMemory.h"` を両方残した。
  - `tools/ue_build/distribution.py`: master が受け付けるバンクの本数を `SPEECH_BANK_SIZES` にまとめたので、その形を使い、3238 を足した（package_app.ps1 の一覧と同じ）。
  - `HANDOFF.md`: master の冒頭の監査の注記を先頭に、その下に実況の節、そのあとに master の節。
- 自動で合わさったもの: `RaceAudio.cpp`（master は場内アナウンス、土手の観客の音、WAV を読めないときの警告、`PositionSlot` を `CastPositionSlot` に統一、国の並びを `DriverBios::NationOrder` に移した）、`check_voice_semantics.py`、`package_app.ps1`（場内アナウンスの音声のコピー、robocopy の再試行）。こちらの新しいコードは消された `PositionSlot` や国の表を使っていないことを確かめた。名前の衝突（`RaceVenuePA.h` と `CommentaryMemory.h`）もない。
- 取り込み後にクラウドで通したもの: `render_race_speech.py --count` = 3238（表の検査を含む）、`check_voice_semantics.py --self-test`、`voice_repeat_report.py --self-test`、`test_distribution.py`（5件すべて合格。取り込み前の1件のエラーは master 側で直っていた）、`distribution.py preflight`、`test-fast.py --check-timed`、`tools/commentary_tests/` の2本（g++ -Werror -Wshadow）。
- 確かめられないもの: UE のコンパイルと、場内アナウンスと実況が一緒に鳴ったときの動き（KJPC で第0段）。crates は master と同じなので `cargo test` はクラウドでは回していない（CI が回す）。

## 第0段（KJPC、2026-12-23、途中）

- 作業ブランチ `commentary-variety-2-20261223`（`3ed59149` から）。KJ の指示で、UE のビルドとレースの計測は会場改修「その2」を master に統合してから始める。音声と部品のテストだけ先に行った。
- 部品のテスト: `test_commentary_memory`、`test_series_store` を MSVC（VS 18 Community、`/W4`）で作り、合格。`render_race_speech.py --count` = 3238、`check_voice_semantics.py --self-test`、`voice_repeat_report.py --self-test` も合格。
- 音声: 新しい 238 本（放送の新しい文は 142 行）。Kokoro 約7分、Chatterbox 約19分、仕上げ約2分（ほかのセッションのビルドと同時）。
  - 流用元は `bank-3000-cbf`。配布版の `speech-manifest.json` と一致し、女性の声の設定が今のコードと同じ。
  - 結果: 放送の 1858 行すべて合格。Kokoro のまま残った文は 0。true peak 最大 -3.00 dBTP、4 kHz 以上の比 6.6%。
  - 置き場所: `C:\AI\tools\chatterbox\bank-3238-mx`（3238 本。パッケージ時の `RACE_SPEECH_ASSETS`）。ログは `target/commentary/`。
- 会場改修「その2」を KJPC の中の master に統合（`e68ec506`）し、このブランチへ取り込んだ。Editor のビルド、自己テスト4種、`cargo test --release`（失敗は登録済みの `paired_handover_keeps_a_real_shoulder_open` だけ）は合格。
- ビルドで直したエラー（`de684fe8`）: (1) `FCueInfo::Fallback` が `int8` で cue 136 が入らない（C4309）→ `int16`。(2) メンバー `Stories` が既存の引数・ループ変数を隠す（C4458）→ `StoryLedger`。(3) `FRaceAudio` を持つゲームモードのクラスが 64 KB を超え、UHT の 16 ビットの位置に入らない（C4309）→ 記憶を `FVarietyMemory` としてヒープに置く。
- 計測の道具 `tools/ue_build/commentary_matrix.py`: Editor 版を 1/60 秒の固定の刻みで、全記録を計算し終えてから再生する。Shipping は `-benchmark` を無視して実時間で進む。`GameUserSettings.ini` に `Version=5` がないとエンジンが起動時に消し、字幕の設定（`-nosound` で実況を動かす条件）もなくなる。
- 検査の誤り: 予想の期限が来たとき2台の間に別の車がいる場合、ゲームは何も言わない（契約どおり）のに、検査が不合格にしていた。「外れ」と言ったときだけ並びを調べるように直し、自己テストに例を足した。

### 最初の計測（5周3本、`de684fe8`）と、次の修正（直す前に書いた）
| 5周 seed 1812594824／1／2 | 変更前の選び方 | 変更後 | 基準 |
|---|---|---|---|
| 名前で始まる割合 | 0.34／0.35／0.35 | 0.48／0.57／0.53 | ≤ 0.50 |
| 5分以内の同じ文 | 1／1／1 | 1／3／2 | 0（使い切りを除く） |
| 埋め草で最も多い種類 | 一般論 0.12 | 画面のバトル 0.25／0.37／0.26 | ≤ 0.30 |
| 話す時間 | 0.54／0.52／0.55 | 0.35／0.35／0.41 | 0.35〜0.45 |

- 証拠: 変更前は 63〜67 文のうち約 30 文が、技術・タイヤ・コースとコーナーの一般論を順に回したもの。変更後はそれが消え、点数の外にある `CastOnAirBattle`（25 秒ごとの専用のタイマー、名前つき）が 6〜10 回になった。同じ文 3 件（seed 1）はすべてこの cue。一般論は基本点が低く、ほとんど選ばれていない（1 本で 3〜4 回）。
- 余談の不合格（seed 2）: 接触（`CastContact`）の 38 秒後に余談。`LastIncidentAt` は接触で更新されない。
- 修正: (a) 画面のバトルを `DispatchScored` の候補にする（基本点 0.75、休み 60 s、同じ2台 60 s）。専用のタイマーは `-SimAppNoTopicScore` のときだけ。(b) 点数で選ぶ話題は、その cue の文がどれも 5 分以内に使われていたら言わない（drop reason 9）。(c) 一般論 0.2→0.32、コーナー 0.35→0.45、余談 0.25→0.3。(d) 余談は接触・イエローからも 60 s あける。
- 予想: 名前の割合が 0.50 以下、画面のバトルが 30% 以下、避けられた繰り返し 0。外れたら点数でなく話題の在庫（言い回しの数）を見る。

### 2回目の計測（5周4本、`30ead06f`）と、作り方の見直し（直す前に書いた）
| 5周 seed 1812594824／1／2／3 | 2回目 | 基準 |
|---|---|---|
| 名前で始まる割合 | 0.57／0.57 前後／0.55／0.50 | ≤ 0.50 |
| 画面のバトル（最も多い埋め草） | 0.36／0.31／0.25／0.27 | ≤ 0.30 |
| 避けられた同じ文 | 1／0／0／0 | 0 |
| 不変条件「バトルの文は前の文から 6 s 以上」 | 4本とも不合格 | 違反 0 |
| 話す時間、最長の無音 | 0.40〜0.44、12〜19 s | 合格 |

予想は外れた。同じ基準（名前、バトル）で2回目の不合格なので、点数の調整をやめて選び方を見直す。
- 証拠1: 名前で始まる 25〜29 文の内訳は、画面のバトル 4〜8、追い抜き 3〜6、集団の争い 3〜4、接触 2〜3。出来事の文は減らせない。画面のバトルは映っている2台の話なのに、毎回名前を強制していた。
- 証拠2: 画面のバトルが選ばれた 21 回のうち 11 回は、基準を越えた候補がそれ1つだけ（`over=1`）。息つぎ（2.5〜6.5 s）が終わった時点で、ほかの一般の候補はまだ基準に届かない。重みで選ぶ仕組みが働かず、「先に基準へ届く話題」が毎回勝っていた。
- 証拠3: 避けられた繰り返しは出来事の文（`CastPassWhere`）。埋め草だけが 5 分の休みを見ていて、出来事の文は「直前の6文」と使用回数だけを見て選んでいた。
- 見直し:
  1. **名前は交互に**: 埋め草のうち映っている2台の話（画面のバトル、差の変化、差、質問）は、直前の文が名前で始まっていたら名前を付けない（字幕の札は出る）。前から順に言う規則ではなく、続けて名前を呼ばないだけの規則。
  2. **バトルは間があいたときの話**: 元の不変条件どおり、前の文の終わりから 6 s たってから候補になる。その時点では一般論・コーナーも基準に届くので、重みの抽選になる。休みは 60→90 s。一般論の基本点は 0.32→0.36（6 s で基準に届く値）。
  3. **出来事の文も 5 分の休みを優先**: 5 分以内に言っていない言い回しがあればその中から選び、なければ最も前に言ったものを選ぶ。出来事は省かない。
- 予想: 名前 0.40〜0.48、画面のバトル 0.25 以下、避けられた繰り返し 0、不変条件の違反 0、話す時間 0.38〜0.45。名前がまだ 0.50 を超えるなら、出来事の文（集団の争い、追い抜き）の名前の付け方が残りの原因。

### 3回目の計測（5周4本、`05dd8f12`）
| seed 1812594824／1／2／3 | 3回目 | 基準 |
|---|---|---|
| 名前で始まる割合 | 0.43／0.49／**0.51**／0.48 | ≤ 0.50 |
| 最も多い埋め草（画面のバトル） | 0.19／0.24／0.17／0.19 | ≤ 0.30 |
| 5 分以内の同じ文（うち避けられたもの） | 1／1／1／1（0） | 使い切りを除き 0 |
| 話す時間、最長の無音 | 0.38／0.37／0.42／0.42、12〜17 s | 0.35〜0.45、≤ 25 s |

- 不変条件は4本とも合格。残りは seed 2 の名前（49 文中 25 文）。先に書いたとおり、残る原因は出来事の側の文で、`CastPackBattle`・`CastLeadPressure` は映っている2台を言葉で説明しているのに、直前が名前でも名前を付けていた。
- 修正: 「続けて名前を呼ばない」規則を、2台の様子を述べる `CastPackBattle`・`CastLeadPressure`・`CastClosing`・`CastLeadClear` にも広げる。追い抜き・接触・スピン・最速ラップは、誰の話かが要るので変えない。予想: seed 2 は 0.47 前後。

### 車載の無線（4回目の計測の途中、直す前に書いた）
- 証拠: 車載5周で、5 分以内の同じ文が 1〜4 件、うち避けられたものが 1〜3 件（例: `RadioAlongside` を 6 秒後に同じ言い方、`RadioClear` 142 秒後）。無線の言い回しは「直前と違うもの」だけを見て選んでいた。
- 修正: 無線の `PickWording` にも 5 分の休みを入れる（言っていない言い回しがあればその中から、なければ最も前に言ったものから。文は省かない）。`-SimAppNoTopicScore` では元のまま。
- 予想: 避けられた繰り返し 0。`RadioAheadQuicker` のように言い回しが1つの文は残る。

### 5回目の計測（最終の選び方 `297ccafb`、全16本）と残り2件（直す前に書いた）
- 放送: 名前 0.42〜0.48、最も多い埋め草 0.13〜0.24、避けられた繰り返し 0、同じ差の言い直し 0、話す時間 0.37〜0.42、画面との一致 94〜98%。車載: 避けられた繰り返し 0。
- 不合格1: 8周 標準 seed の最長の無音 29.2 s（上限 25 s）。証拠: `voice_silence` の内訳は、話題が基準に届かない 62 回（15 s）、息つぎ 8、ブレーキ区間の静けさ 8。終盤は一般の話題の倍率が 0.4 で、さらに「休み」が静けさの加点にも掛かるため、20 s 黙っても基準に届かない。
  - 修正: 14 s 黙ったら、休みに左右されない加点を足す（22 s で 0.45、つまりどの候補も基準に届く）。5 分の文の休み、同じ2台の 60 s、種類ごとの回数の上限はそのまま。予想: 8周の最長の無音は 25 s 以下、5周はほぼ変わらない。
- 不合格2: 8周 seed 3 の `projection disagrees with the gaps`。証拠: 記録は差を小数3桁に丸めて書く。`0.850/(1.133-0.850)` = 3.003 は境目で、丸める前の値なら 2.996（切り上げの余裕 0.999 で 3 周）になりうる。ゲームの計算の誤りではない。
  - 修正: 検査は、丸めの幅（±0.0005 s）の中に言った周数になる値があれば合格とする。
- 無線の目標（標準の5周の車載）「差の読み上げ 3〜10 回」は 11 回で不合格。`-SimAppNoRadioStrategy` でも変更前の選び方でも 11 回なので、この変更が原因ではない。基準は変えずに報告する。
