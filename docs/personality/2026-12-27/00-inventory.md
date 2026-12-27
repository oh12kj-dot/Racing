# 第0段 棚卸し

数字の出し方と生データは各節に書く。測定の前に決めたことは [measure-plan.md](measure-plan.md)、
能力値の台帳は [abilities-use.csv](abilities-use.csv)、相関の全部は [effect-correlation.csv](effect-correlation.csv)。

## 0. 準備と重なり

- 開始時: 本体 `C:/AI/App_Dev/Racing` は master `c3c517b5`、未コミット変更なし、master...origin/master は 0 / 0。
  配布の SOURCE_COMMIT は `c3c517b5…-dirty`、ショートカットは `dist/RaceSpectator/RaceSpectator.exe -SimAppVenueWalls`。
- 調査の途中で origin/master が `4469c7ec`（車の音と下のパネルを統合）へ進んだ。作業ブランチに取り込んだ（`80cab4fe`）。
  **以後の基準のコードは `4469c7ec`。** 本体の master も `4469c7ec`、配布の SOURCE_COMMIT は `703cb9a7…-dirty`（この作業は触っていない）。
- 作業ツリー `build/wt-personality-20261227`、ブランチ `personality-20261227`。`ue/Content` は `build/shared/ue-Content` を指す（1234 ファイル、差異なし）。
- 開始時点の未統合 ref 961 件の一覧は `target/personality-20261227/unmerged-branches.csv`。

| 作業 | 状態（この段の終わり） | この作業との関係 |
|---|---|---|
| 走行ロジック `driving-v2-20261226`（porpoise） | **master に未統合**。進行中 | sim-session/lib.rs と sim-driver を変更。第2段の前の停止条件に当たる |
| 車の音 `sound-real-20261225` | master に統合済み | 第4段の停止条件は解消 |
| 下のパネル `hud-panel-20261227` | master に統合済み | 第3段の「見ている車のパネル」は実施できる（`RaceCarPanel*`、`RaceHudCarPanel*`） |
| 軽量化 `optimize-*` | master に統合済み（HANDOFF） | — |
| `RaceAudio` の分割 `raceaudio-20261227` | 段の終わりに master へ統合済み（`e2f3a051`） | 第4段は分割後のファイルを直す（下の注） |
| レースの構成画面 `race-setup-20261227` | 文書だけコミット（第0・1段） | 台数 1〜24、クラス混走、顔ぶれ指定。能力値は `abilities()` の先頭 n 人。**人物と車の結び方とぶつかる** |
| 途中から再開（PR #91） | master に無い | 短い場面はレースの先頭か専用の場面で作る |

**段の終わりの更新（2026-12-28）:** master と origin/master は `e2f3a051`（この作業ブランチより先）。
`4469c7ec` との差に `crates`・`assets` の変更は無いので、この段の測定と基準ダイジェストはそのまま有効。次の段の最初に取り込む。
本書の `RaceAudio.cpp` の行き先は、分割後は `RaceAudioSpeechTopics.cpp`（`DispatchBio`・`DispatchScored`）、
`RaceAudioSpeechRace.cpp`、`RaceAudioSpeechEvents.cpp`、`RaceAudioSpeechPlay.cpp`、`RaceAudioSpeechBank.cpp`（`docs/ue-architecture.md` 2 節）。
配布の SOURCE_COMMIT は `86746b57…-dirty`（他の作業の反映）。ショートカットは変わらず。

## 1. 能力値 14 項目の使われ方

`abilities-use.csv`。`\.項目名` の全参照を、試験を除いて関数名つきで抽出し、同名の別型（予測器の `pace` など）を読んで除いた。

- **どこにも使われていない（範囲検査だけ）: `defending_skill`、`wet_skill`。**
- 条件つきでしか効かない:
  - `overtaking_skill`: `tow_look != 0`（GT3 と Road）。**Formula では効かない。**
  - `tyre_management`: タイヤが適温＋余裕より熱いときだけ。
  - `racecraft`: 通常の追走の車間だけ。
- 常に効く: pace、braking_skill、cornering_skill、aggression、risk_tolerance、consistency、error_rate、reaction_time、spatial_awareness。
  ミスの 2 経路は製品でどちらも有効（`World` の `corner_mistakes_enabled` と `tyre_skill_enabled` の既定は true）。
- 走行の作業ブランチ（未統合、`9dc7630a` 時点で読んだだけ）:
  - `defending_skill` → 後ろの車をどれだけ早く脅威と見るか、ラインを締める価値。
  - `overtaking_skill` ＋ `racecraft` → 進路を変えるコスト。
  - `aggression` ＋ `risk_tolerance` → 車のそばにいる時間の重み。
  - `wet_skill` は使わない。

## 2. 能力値の作り方（master `4469c7ec`）

- `sim_session::abilities()`: seed `0xB2` から 24 人分を固定で作る。全クラス同じ 24 人。
  範囲: pace/braking/cornering 0.4–0.9、racecraft/aggression/risk 0.1–0.9、consistency 0.5–1.0、
  overtaking/defending/wet/tyre 0.3–0.8、reaction 0.15–0.35、spatial 0.6–1.0、error 0–0.2。
- `seeded_field`: pace ±0.03、aggression ±0.06、risk ±0.06、consistency ±0.04、error_rate ±0.02（正規分布の標準偏差）を
  揺らし、`pace + N(0, 0.06)` の順に並べる。車番号 = グリッドの位置。
- Road: 席をくじで入れ替えたあと、aggression ×0.80、risk ×0.75、error_rate ×0.30。車種は枠（`ROAD_GRID`）に付く。
- GT3: 車種は枠に付く（`spectator_gt3_grid_style`、`EXPANDED_GRID_STYLES`）。能力値の作りは Formula と同じ。
- 試験: `crates/sim-core/tests/{blue_flag_stage_c,pb2_scratch}/identity.rs` の `abilities_sha256()` は
  **試験フォルダの中の写し**を対象にし、呼び出しは実行記録への出力だけ（期待値との比較は見つからない）。
  製品の `sim-session::abilities()` を固定する試験ではない。第1段で、off のときの値を固定する試験を足す。
- `crates/sim-wasm` の `spawn_driver` は呼び出し側が 14 項目を配列で渡す別の道。

## 3. 名前の流れ

`RaceRoster::Build(seed)` は `FRaceStartup::DrawNames`（`RaceStartup.cpp`）から `SetSeed` で呼ばれる。
seed は通常はレースの seed、**シリーズ中はシリーズの seed（5 レース同じ）**。sim は名前を知らない。

| 人物（pool の番号）に付くもの | 車の番号に付くもの |
|---|---|
| 苗字（画面、字幕、実況の呼びかけ、場内放送） | チーム名、車の色 |
| 苗字の片仮名、国と旗 | 名（男女の区別は車 3・8・13・19・23 が女性） |
| 苗字の音声（`CalloutSurnames`、場内放送 `surnames`） | 無線の声（3 組）、番号の音声 |
| 経歴の話と解説（`DriverBios.h`、bio の部品） | グリッドの位置 |
| — | **シリーズの点・追い抜き・接触の記録**（`SeriesStore` は車番号で積む） |

使う場所: 順位表と旗（`RaceHud.cpp`）、グリッドの紹介（`RaceMenuFlow.cpp` の `Introduce`）、
バトルの小窓（`RaceBattlePip.cpp`）、通過や状況の帯（`RaceControls.cpp`、`RaceHudDesk.cpp`、`RaceYellowFlags.cpp`）、
ゴール後の振り返り（`RaceReplayDesk.cpp`）、シリーズの表（`RaceSeriesDesk.cpp`）、字幕と実況（`RaceAudio.cpp`）、
場内放送（`RaceVenuePA.cpp`）。`RaceRoster` を直接呼ぶので、人物の供給元を差し替えれば全部が追従する。

**注意:** 今のシリーズは、同じ seed だから「車番号 = 人物」が 5 レース保たれる。
個性 on で予選の順に座らせると、レースごとに人物が別の車に移り、車番号で積んだ点が別の人のものになる。
シリーズの seed（名前）とレースの seed（走り）が別なので、sim には両方を渡す必要もある。

## 4. 今の能力値の走りへの効き方（測定）

- GT3 5 周と Road 5 周を seed 1101–1104 で各 4 本、計 8 本。非有限 0、打ち切り 0。
  実行は計 2,210 秒（他のセッションのビルドと同時）。記録は `target/personality-20261227/runs/`。
- 道具: `drive_review.rs` の写しに車ごとの集計を足した一時ファイル（コミットせず削除。作り方は `target/personality-20261227/tools/make_probe.py`）。
- 量: 抜きは GT3 6–9 回／レース、Road 9–16 回。横並びに行った回数は GT3 平均 2.0、Road 4.8（1 台あたり）。
  スピンは GT3 5 回、Road 0 回。摩耗は 5 周で GT3 約 3%、Road 約 1%。

向きを先に決めた組（r は枠・pace・braking・cornering を除いた残差の相関、95% は入れ替えの |r|）:

| 組（期待の向き） | GT3 r / p | Road r / p |
|---|---|---|
| aggression → 並びかけ（＋） | 0.05 / 0.70 | 0.11 / 0.35 |
| aggression → 抜き（＋） | −0.09 / 0.50 | 0.06 / 0.64 |
| aggression → 接触（＋） | −0.02 / 0.87 | 0.06 / 0.65 |
| risk_tolerance → 並びかけ（＋） | −0.20 / 0.10 | **0.29 / 0.01** |
| risk_tolerance → 接触（＋） | −0.02 / 0.88 | −0.03 / 0.83 |
| overtaking_skill → 抜き（＋） | 0.04 / 0.77 | −0.01 / 0.93 |
| overtaking_skill → 並びかけ（＋） | 0.02 / 0.88 | −0.09 / 0.46 |
| consistency → ラップのばらつき（−） | −0.04 / 0.70 | −0.03 / 0.76 |
| consistency → スピン（−） | −0.09 / 0.43 | スピンなし |
| error_rate → ラップのばらつき（＋） | −0.03 / 0.81 | 0.11 / 0.31 |
| error_rate → スピン（＋） | −0.03 / 0.81 | スピンなし |
| tyre_management → 摩耗（−） | −0.04 / 0.72 | −0.16 / 0.18 |

**この方法では、個性に使う項目の効き方は測れていない。**
走りに使われていない `defending_skill` と `wet_skill` にも、GT3 の摩耗で r=−0.39（p=0.0005）、
Road の抜きで r=0.28 などの「有意な」値が出た。能力値は固定の 24 人分を seed ごとに並べ替えているだけなので、
1 人の 14 項目はいつも一緒に動き、1 項目ずつの入れ替えでは偶然の水準を低く見積もる。
上で唯一超えた risk_tolerance → 並びかけ（0.29）は、この偽の当たり（0.28–0.39）と同じ大きさなので、効いている証拠にしない。
これは「効かない」の証明でもない。効き方は、第2段で 1 項目だけを変えた短い場面で測る必要がある。
（`reaction_time`・`braking_skill` → 摩耗の大きい相関も、同じ理由で大きさをそのまま信じない。）

走行の作業のスイッチは master に無いので、on の測定はしていない。

## 5. 実況で人物について話す所

| 話題 | 上限・間隔 | 画面との決まり |
|---|---|---|
| 苗字の呼びかけ | 車ごとに 75 秒以上（強制の文は 25／45 秒）。名前の文が半分を超えたら 2 台の文は名前を省く | 名前を出す車が映ってから（下の screen-match） |
| 経歴（`DispatchBio`） | 1 レース 3 回（5 周以下）／4 回。1 人 1 回。中盤だけ、スタート 90 秒後から。経歴どうし 90 秒、同じ車は 120 秒、事故のあと 30 秒 | 映っている車 |
| 背景（`DispatchBackground`: 国・チーム・スタート位置） | 1 レース 4 回、1 台 1 回。経歴のあと 45 秒、同じ車 120 秒 | 映っている車 |
| グリッドの話（`DispatchGridTalk`） | レース前に最大 2 本 | 映っている車 |
| ドライバー・オブ・ザ・デイ | 1 回。ゴール後、4 位以上上げた優勝者以外 | その車を映すよう要求 |
| シリーズ | 開幕・最終戦・首位の話。`DispatchScored` の候補 | 組の文は 2 台が一緒にいるとき |
| 場内放送 | 苗字の部品を使う | 画面の決まりの外 |

screen-match（`docs/screen-match.md`）: 要る車が 0.4 秒以上映ってから話し、話している間（最長 8 秒）はその車を外さない。
`docs/driver-backstories.md` 7 節 Q1「能力値を公開して今日の走りに結びつける」は未着手で、この作業が引き受ける。

## 6. 第1段で決めること（候補）と気になる点

- 「守った」の出来事: 記録のフレーム（順位と `interval_s`）から UE 側で作れる。候補は
  「後ろの車が 1.0 秒以内に N 秒以上いて、順位が変わらないまま 1.5 秒以上離れた」。N と閾値は第1段で決める。
- UE への渡し方: 新しい関数だけを足す。人物の抽選の seed はレースの seed と別に渡せる形にする（シリーズのため）。
- シリーズ: 点を人物で積むか、シリーズ中は座る車を固定するか。**KJ の判断が要る**（§3 の注意）。
- 型の値の表のうち、master では「鉄壁」の `defending_skill` は何も変えない。「策士」の `racecraft` は車間だけ。
  Formula では `overtaking_skill` も効かない。
- Road は aggression・risk・error に倍率が掛かり、型の差が縮む（error は 0.3 倍）。
- タイヤの達人: 5 周の摩耗は 1–3% で、`tyre_management` は熱いときしか働かない。8 周でも差が出ない可能性がある。
- 抜きが少ないので、合格の基準 3 は 2 台の場面で測る必要がある。
- 型で決めない pace を人物の番号で固定すると、予選順の並びでは速い人がいつも前に来る（今は 24 人固定の能力値が seed で並ぶ）。
- `race-setup` が先に入ると、人数と顔ぶれが可変になる。第1段の関数は台数 n を前提にする。
