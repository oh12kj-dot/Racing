# 実況と無線の変化 — 作業記録（2026-12-21、クラウド）

ブランチ `commentary-impl-2026-12-21`（`origin/master` `abd3c6a0` から。2026-12-23 に `d333dc26`、2026-12-24 に `49373607` を取り込み）。契約は `design-contract.md`。UE のビルドと音声の生成はクラウドではできないので、KJPC での手順を最後に書いた。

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
   - `C:\AI\tools\chatterbox\bank-3000-cb\_takes` を `C:\AI\tools\chatterbox\bank-3238-cb\_takes` へ写す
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

## master の取り込み その2（2026-12-24）

- `origin/master` `49373607`（監査 §6、会場その2、市販車の外装）をマージした。衝突は HANDOFF.md だけで、master の新しい節を上に、実況の節をその下に置いた。
- 自動で合わさった実況まわり: `RaceAudio.*` で場内アナウンスの呼び出しが `Update` に移り、実況が鳴っている間は待つ（`CommentaryCovers`、`CastFrom`・`CastPrevEnd`）。`PlaySpeech` の同じ行にこちらの `HeardThisRace.Add` と master の `CastPrevEnd` の両方が残っていることを確かめた。レース前の 25 秒（`UpdateGridShow`）は場内アナウンスだけが使う。`check_voice_semantics.py` は master の検査（場内アナウンスの字幕など）とこちらの検査の両方が入り、自己テストが通る。
- 取り込み後にクラウドで通したもの: `render_race_speech.py --count` = 3238、`check_voice_semantics.py --self-test`、`voice_repeat_report.py --self-test`、`test_distribution.py`、`distribution.py preflight`、`render_venue_pa.py --check`、`test-fast.py --check-timed`、`tools/commentary_tests/` の2本。
- COMMENTARY-2 を合わせた: 第0段の取り込み済みの値、パッケージは HANDOFF.md の今の手順に従う、場内アナウンスの時刻のずれは KJ の判断待ちなので値を書くだけ、第3段 Q はレース前の 25 秒の中で場内アナウンスと分けて話す。
