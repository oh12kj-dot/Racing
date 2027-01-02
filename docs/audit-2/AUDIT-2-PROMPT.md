# 全体のコード監査 2 のプロンプト（ロジックの共通化、コース・車専用のロジックとつぎはぎの廃止、短く・分けて・保ちやすく）

このファイルは、KJPC の Codex か Claude Code に貼るプロンプトです。下の「プロンプト」の節から最後までが、貼る中身です。

## これは何か

KJ の依頼（2027-01-02）:
- 「全体のコード監査を行うプロンプトを作成してください。」
- 「ロジックは可能な限り共通化し、固有のコース、車専用のロジックはなくしたいです。」
- 「つぎはぎコードも廃止したいです。」
- 「同じ動きをするコードでも、可能な限り短く、シンプルに実装し、長いだけのコードは禁止してください。」
- 「なるべくモジュール化しメンテナンスを容易にしてください。」
- 「小さく分けて入れる、については、単純に1コミットずつにしてしまうと、コード分岐が乱立してしまいませんか？」

このあとは、定期の監査（`docs/audit-2/AUDIT-PERIODIC-PROMPT.md`）を区切りごとに回します。この監査の終わりに、その比べる相手（`docs/audit/bases.md` の 1 行、`tools/audit/scan.py` の数、タグ `audit-base-YYYYMMDD`）を残します。

2026-12-21 の監査（PR #78、`docs/audit/2026-12-21/REPORT.md`）の続きです。あの監査は「指摘と安全な修正」が中心でした。今回は **同じ結果のまま、コードの形を直す**（共通化、データへの移し替え、分割、短縮）が中心です。レースの結果と画面は 1 ビットも変えません（変える直しは別にし、KJ の「はい」のあと）。

## 今のコードで分かったこと（2027-01-02 に origin/master `1b7daa74` を読んだ。KJPC では動かしていない）

数はクラウドで grep と簡単な走査で数えたもので、試験・examples を除いた製品のコードです。第0段で正確に数え直します。「確か」はコードを開いて確かめたもの、「推測」は数だけ見たものです。

**コース専用の分岐と、同じデータの二重持ち（確か）**
- 青山だけ別の組み立て道: `crates/sim-session/src/lib.rs:1873` `new_on_course_with` で `assets.entry.id() == DEFAULT_TRACK_ID` なら `race_setup::resolve` + `new_from_resolved`、ほかのコースは `resolve_for_course` + `build_selected_course`（1917）。同じことをする道が 2 本。
- 青山の値がコードと `assets/tracks/aoyama_ring.rules.json` の両方にある: `race_setup.rs:339` `measured()`（タイヤの寿命・燃費・s/kg）、`mixed.rs:98` `field_lap_s()`、`lib.rs:106` `ROAD_GRID`（rules の `grid.road_models` と同じ並び）、`lib.rs:263` `GRID_D_LAT_M = 2.117`（rules の `grid.lateral_m`）、`lib.rs:1595` `LEGACY_FIRST_CORNER_EXIT_S = 273`（rules の `first_corner_exit_s`）。`sim-track/src/course_rules.rs:146` は「青山の rules はコードの値と同じでなければならない」と確かめていて、二重持ちを前提にしている。`strategy_course.rs:96-102` は青山の値を物差しにする。
- コースの値がコードの表にもある: `sim-core/src/start_turn.rs:14-45` `ENTRIES`（5 コースの 1 コーナーの出口と路面のグリップを形のハッシュで引く。アカリマチの 0.97 は rules.json の `asphalt_grip` と二重）。
- コースを足すたびにコードを足す所: `sim-core/src/lib.rs:37-50` の `mod hayakaze_bakes` ほか 4 つ、`racing_line.rs:197-202` `BAKED_LINE_TABLES`、`world.rs:787-791` `attach_selected_course_lines` の指紋の並び、`baked_dive_limits.rs:49-69`。焼き込み（`*_bakes.rs`、1 つ約 3,000 行）は Rust のコードの形をしたデータ。
- 青山を名前・長さで見分ける所: `sim-track/src/course_rules.rs:136,146,192`、`sim-session/src/lib.rs:1598` `supported_layout`（青山の形と全部比べる）と `1639` `IncidentLayout::Legacy`、`sim-ffi/src/lib.rs:3006` `rules_of`、UE `TrackMesh.h:86` `IsAoyamaRing()`（長さ 4139.087 m で判定）を使う所が 13 か所・6 ファイル（`VenueFacilities.cpp` 7、`VenueScene.cpp` 2、`RaceVenueStage.cpp:159`、`RaceGridShow.cpp:156`、`RaceAudio.h:391` `bAoyama()` とそれを使う `RaceAudioSpeechTopics.cpp` 205〜630 の 7 か所）、`TrackMesh.cpp:392-407,494-497` の青山の材質と `bAoyamaRubber`（長さで判定）、`RaceFiles.h:55`（表示名に「Aoyama」「青山」が入るかで判定）。
- 走りの判断（sim-driver）の名前の分岐は、コース依存の作業（#110、master `3f639e9c`）でもう無い。残る `aoyama_ring.track.json` は試験の中だけ（確か）。

**車・クラス専用の分岐（確か・数は推測）**
- Rust: `RaceClass::Gt3 / Formula / Road` の `match` が sim-session と sim-ffi に 165 か所（`mixed.rs` 56、`race_setup.rs` 50、`team_strategy_v2.rs` 22、`strategy_planner.rs` 8、`strategy_course.rs` 7、`lib.rs` 7、`qualifying.rs` 6、`strategy_tyres.rs` 5、`sim-ffi` 4）。多くは「クラスで数を 1 つ選ぶ」だけで、クラスの表（データ）で足りる見込み。`Pb2Config` にも `spectator_road`・`spectator_gt3`・`spectator_gt3_expanded` のクラス別の印がある。
- UE: クラスの分岐（`ERaceClass::`、`bRoadRace`、`bFormulaRace`、`bFormula`、`bRoad`、`bGT3`、`bRoadSport`、`IsFormula`）が 311 か所・34 ファイル（`RaceField.cpp` 46、`RaceStartup.cpp` 39、`RaceAudio.cpp` 31、`RaceGarageRoom.cpp` 27、`RaceAudioMix.cpp` 19、`RaceSpectatorQa.cpp` 16、`RaceHudDesk.cpp` 12 ほか）。
- UE: 車の番号で分ける `Family==N` / `Model==N` が 52 か所・6 ファイル（`RoadCarGrid.cpp:112` `A90=Family==0,Zed=Family==1,...`、267-314、`RoadMidEngineApproxArt.cpp:198-199`、`RoadPressTools.h`、`RoadProductionDetail.h`、`RoadNewCoupeArt.h`、`RaceAudioMix.cpp`）。車ごとの寸法が式の中の数字になっている。
- UE: 同じ役目をクラスごとに別に作っている所（推測、中身の重なりは第0段で測る）: グリッド `RoadCarGrid.cpp`（1,649 行）・`FormulaGrid.cpp`（1,180 行）、ドライバーの体 `RoadHumanV2.cpp`（1,619 行）・`HumanDriverV2.cpp`（765）・`FormulaHumanV2.cpp`（173）、ピットの作業員 `PitCrewPlayback.cpp` と `PitCrewFormula.cpp`。

**つぎはぎ（確か）**
- FFI のレースの作り方が 12 通り: `sim-ffi/src/lib.rs` の `sim_race_create`（1228）、`_with_setup`（1921）、`_with_weather`（1942）、`_from_setup`（2698）、`_from_setup_with_incidents`（2815）、`_from_setup_with_options`（2844）、`_from_setup_with_strategy`（2877）、`_on_course`（3023）、`_with_personas`（3806）、`_with_abilities`（3835）、`_from_setup_with_personas`（3897）と `sim_world_create`。機能を足すたびに `_with_X` を足した形。sim-ffi の `lib.rs` は 6,503 行で、8 行以上同じ並びが 203 か所ある（重複が一番多いファイル）。
- `Pb2Config`（`lib.rs:1110`）に切り替えが 41 項目。実験のときの印（`loss_mode`、`late_brake_mode`、`abort_ahead_free`、`meet_jump_guard`、`follow_gap_dr` …）が、製品で常に同じ値のまま残っている見込み（推測。製品の 7 プリセットと設定画面の道で実際の値を第0段で表にする）。項目は途中保存の形（`checkpoint_schema.rs:6`）にも書かれている。
- Driver の設定の関数 `pub fn set_*` が 52 個（`sim-driver/src/driver.rs`）、ほかの crate からの呼び出しは 79 種類。
- UE の起動オプション 265 個（`SimAppOptionTable.inl`）。うち「前の動きに戻す」Revert が 25 個で、どれも消してよい条件が「KJ が前の画や音と比べて、新しい方だけでよいと決めたら」（196 行の `SimAppLegacyCanopyTone` から）。Off 61、Check 131、Product 45、Other 3。
- 環境変数で製品の結果が変わる件（前回の HIGH）は、`lib.rs:1398-1400` で設定から渡す形になった。残りは診断用だけ（確か）。

**長い関数・長いファイル（推測。括弧の対応で数えた行数）**
- 150 行を超える関数が 90、300 行を超える関数が 33（UE 25、sim-session 22、sim-driver 21、ツール 15、sim-core 5 ほか）。
- 一番長いもの: `sim-driver/src/driver.rs:726` `Driver::update` が約 2,361 行。ほかに `RoadHumanV2.cpp:296` `FRoadHumanV2::Apply` 約 942、`PitCrewPlayback.cpp:158` `FPitCrewPlayback::Apply` 約 927、`VenueFacilities.cpp:368` `FVenueFacilities::Build` 約 711、`PitCrewFormula.cpp:9` `FormulaService` 約 630、`RaceAudioSpeechRace.cpp:396` `DispatchSpeech` 約 598、`sim-session/src/lib.rs:2035` `build_on_course` 約 545、`rejoin.rs:456` `update_attitude` 約 539、`RaceAudioSpeechTopics.cpp:377` `DispatchScored` 約 527、`engagement.rs:3154` `attack_step` 約 520、`HumanDriverV2.cpp:219` `Apply` 約 516、`RaceAudioMix.cpp:30` `Generate` 約 507、`engagement.rs:2142` `try_attack` 約 499、`controller.rs:635` `update_with_bounds` 約 434、`strategy_planner.rs:146` `profile` 約 426、`lib.rs:2916` `step_one` 約 408。
- 長いファイル（手書き）: `sim-ffi/src/lib.rs` 6,503、`driver.rs` 5,346、`sim-session/src/lib.rs` 4,724、`yielding.rs` 3,950、`engagement.rs` 3,730、`world.rs` 3,380、`planner.rs` 3,003。UE の GameMode は前回の 6,694 行から 418 行に分けられている（#88）。
- UE の `.inl` 132 本・約 57 万行は、車や部品の形の数値表（生成物）。ロジックではないので「短くする」の対象にしない。

**ツール（確か）**
- `tools/diagnostics/` に 540 本（約 3 万行）。ほかから名前で参照されているのは 85 本だけ。v8/v9 のようにほぼ同じ写しが多い（8 行以上同じ並びの組が上位を占める）。
- 似た検査の重複: `tools/check_trackside_crowd.py`・`check_trackside_sight.py`・`check_spectator_banks.py`、`tools/ue_python/build_gt3_instruments.py`・`build_gt3_race_display.py`、`tools/overtaking_opportunity.py`・`overtaking_passes_sector.py`。
- UE には大きさの検査（`tools/check_ue_structure.py`、1 ファイル 1,200 行・1 関数 150 行、増えたら CI が落ちる）があるが、Rust には無い。コース名の比べを新しく足しても止める検査が無い。

**検証の土台（確か）**
- 製品プリセットのダイジェスト 7 種（`tools/check/digests.json` の `product`、`tools/check/product_digest`）は **全部青山**。新しい 4 コース、予選、設定画面から作るレース、人格・能力・作戦 v2 を入れた道は、ダイジェストで守られていない。共通化でそこが変わっても気づけない。
- ダイジェストは KJPC で取った値（「ほかの CPU やコンパイラでは違いうる」と digests.json に書いてある）。基準は KJPC で、変える前の master から取る。
- `run_checks.py --only product-digests` は前回約 322 秒。

## 小さく分けることと、分岐が増えないこと（KJ の問いへの答え）

小さく分けるのは **git の履歴の上だけ** です。コードの中に新旧を並べる分岐やスイッチは作りません。
- 形を直すコミット（共通化、データへの移し替え、分割、短縮）は、同じコミットの中で古いコードを消し、新しいコードに置き換える。どの時点のコードにも、道は 1 本しかない。
- 「新しい道を足して、古い道はあとで消す」はしない。`if new { … } else { old … }`、`_v2`、`legacy_` の名前、起動オプション、`Pb2Config` の項目を、形を直すためには足さない。
- コミットは 1 つの作業ブランチに 1 列に並ぶ。小さいのは、ダイジェストが変わったときにどれが原因かをすぐ見つけ、そのコミットだけを `git revert` で戻せるようにするため。
- 一時のスイッチを使ってよいのは、結果を変える直し（KJ の「はい」のあと）だけで、その段の終わりまでに消す。
- 今ある古い道（スイッチの後ろの前の動き）を消すのは別の話で、下の「KJ の「はい」が要るもの」の表に載せる。

## ほかの作業との関係と、貼る時期

- このプロンプトはほぼ全部のファイルに触れる。**KJPC でほかの Racing の作業が走っていないときに、1 つだけで走らせる**。プロンプトは最初に、まだ master に入っていないブランチと作業フォルダを調べ、ぶつかる作業があれば第0段の前で止まる。
- 2027-01-02 の時点で走っている・これから貼るもの: セーフティカー #95、ピットの作業員 #104、ハヤカゼの会場 #111、ピット入口の追突の直し（書いているところ）。**この 4 つが master に入ったあとに貼る**。
- 会場のプロンプト（ツヅラ #112、アカリマチ #113、ヤマビコ #114）: このプロンプトは UE の `Venue*` のファイルと `IsAoyamaRing` の会場の分岐には手を付けない（会場のプロンプトが `VenueCourse.h` のコースごとの表で置き換える計画のため）。会場の 3 本はこの作業のあとに貼る（行番号がずれるので、貼る前に「読む場所」を今の master に合わせ直す）。
- まだ貼っていない作業（天気と時刻 #97、メカニカルトラブル #106、チーム代表 #107、描画 #109、ドライバーの姿 #99 の残り、F1 #71 など）は、この作業が master に入ってから。どれも「読む場所」の行番号がずれるので、貼る前に合わせ直す。

## 段の一覧

| 段 | すること | コード |
|---|---|---|
| 準備 | 作業フォルダ、ほかの作業の確認 | 変えない |
| 第0段 | 棚卸しの表、基準のダイジェスト（青山 7 種 + 足す組）、速さの基準 | 製品は変えない（測る道具だけ足してよい） |
| 第1段 | 区域ごとの計画、Design Contract、独立レビュー、KJ の「はい」が要るものの一覧 | 試験だけ足す |
| 第2段 | 土台の crate とコースのデータ（sim-track、sim-core、sim-race、sim-line、sim-math） | 形を直す |
| 第3段 | sim-session（組み立て道を 1 本に、クラスの表、lib.rs の分割） | 形を直す |
| 第4段 | sim-ffi と sim-wasm（作り方を 1 つに）と、それを呼ぶ UE の所 | 形を直す、ABI を 1 つ上げる |
| 第5段 | sim-driver（結果を変えない分割だけ。独立レビューの承認のあと） | 形を直す |
| 第6段 | UE C++（クラスの表、車の寸法の表、長い関数、コースの見分けを ID に） | 形を直す |
| 第7段 | ツール、CI の検査（Rust の大きさとコース名の比べを止める） | 形を直す、消す（「はい」のあと） |
| 第8段 | まとめ、master の前の確認、HANDOFF、次の定期の監査の基準（`docs/audit/bases.md` とタグ `audit-base-YYYYMMDD`） | 文書 |

## 渡し方

KJPC の Racing のフォルダで、Codex か Claude Code に、次の 1 行を貼ってください（段の終わりで止まらずに進めたいときは、そのまま。止まって見たいときは最後の一文を消す）。

```
git fetch origin code-audit-2-prompt-2027-01-02 して、git show origin/code-audit-2-prompt-2027-01-02:docs/audit-2/AUDIT-2-PROMPT.md の「プロンプト」の節から最後までを読んで、そのとおりに進めて。止まらずに最後まで。
```

全文を貼る場合は `/mnt/project-files/racing-audit-2-20270102/AUDIT-2-prompt.txt`（この文書の「プロンプト」の節と同じ）を貼ります。

## 渡す前に KJ が決めること（決めなければプロンプトの中の既定で進む）

プロンプトの「既定の値」の節が正本です。変えたいときは、貼る 1 行の後ろに一言足してください（例「sim-driver の段は飛ばして」「Revert のスイッチは全部消してよい」「diagnostics の参照の無いものは消してよい」）。

## プロンプト

Racing リポジトリ（github.com/oh12kj-dot/Racing）の全体のコードを監査し、レースの結果と画面を 1 ビットも変えずに、ロジックを共通化し、コース専用・車専用のロジックとつぎはぎをなくし、同じ動きをもっと短く簡単なコードにし、部品に分けて保ちやすくしてください。この KJPC で作業し、対象は今の origin/master です（このプロンプトは 2027-01-02 の master `1b7daa74` を読んで書いた。行番号はずれていたら関数や型の名前で探す）。KJ の依頼は次のとおりです（2027-01-02）。
- 「全体のコード監査を行うプロンプトを作成してください。」
- 「ロジックは可能な限り共通化し、固有のコース、車専用のロジックはなくしたいです。」
- 「つぎはぎコードも廃止したいです。」
- 「同じ動きをするコードでも、可能な限り短く、シンプルに実装し、長いだけのコードは禁止してください。」
- 「なるべくモジュール化しメンテナンスを容易にしてください。」
- 「小さく分けて入れる、については、単純に1コミットずつにしてしまうと、コード分岐が乱立してしまいませんか？」

この依頼が、結果を変えない形の直し（共通化、データへの移し替え、分割、短縮、使われていないコードの削除）への KJ の「はい」です。レースの結果・画面・音を変える直し、起動オプションや設定の項目を消すこと、ツールのファイルを消すことは含みません（下の「KJ の「はい」が要るもの」）。下の「既定の値」はこのプロンプトの案で、KJ が変えてよいものです。変えると言われたら、その値で進め、Design Contract に KJ の言葉と日付を書いてください。

進め方は次のとおりです。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。
- 準備: 作業フォルダとブランチを作り、走っているほかの作業を調べる（本体のフォルダは何も変えない）。
- 第0段: 棚卸しと基準（製品のコードは変えない）。→ 止まる
- 第1段: 計画、試験、Design Contract、独立レビュー。→ 止まる
- 第2段: 土台の crate とコースのデータ。→ 止まる
- 第3段: sim-session。→ 止まる
- 第4段: sim-ffi と sim-wasm と、それを呼ぶ UE の所。→ 止まる
- 第5段: sim-driver（結果を変えない分割だけ）。→ 止まる
- 第6段: UE C++。→ 止まる
- 第7段: ツールと CI の検査。→ 止まる
- 第8段: まとめと master の前の確認。→ 止まる

KJ が「止まらずに最後まで」と言ったら、段の終わりでは止まらず、第8段の報告まで続けます。数と表は各段の報告に残し、KJ があとで見ます。「KJ の「はい」が要るもの」は、返事が無ければ手を付けずに残して先へ進み、最後の報告にまとめて書きます（それで止まることはしない）。下の「止まる条件」に当たったときは、そこで止まります。

## 検証の決まり（CLAUDE.md 9 節と AGENTS.md。KJ の指示 2026-12-26、2026-12-28 改訂。この文書のほかのどの行よりも優先する）
時間も、PC も、AI を動かすお金も有限です。確かめるのは、変えた所だけ。1 回の確認は数分で終わるのが目安です。
1. 走らせる前に `git diff --stat origin/master...HEAD`（直している間は、前に確かめたコミットからの差分）を見て、差分が触れたものの確認だけを選ぶ。変えていない部分は確かめ直さない。前に合格して入力が変わっていないものも走らせない（`run_checks.py` は入力が同じ合格を使い回す）。
2. 変えたものごとの最小の確認: 文書だけ → なし。Python の道具 → その道具の試験ファイルだけ（`py -I -B -m unittest tools/test_<名前>.py`）。Rust → 変えた crate の試験だけ（`cargo test --release -p <crate> -- <名前>` のように関わる試験に絞る）。ほかの crate が使う公開の型・関数を変えたときだけ `run_checks.py --only rust-changed`。レースの計算に届く Rust か assets に触れたら、下の「結果が同じことの確かめ方」の組を 1 回。UE の C++ → ビルドと `run_checks.py --level quick --changed`、画像は描き方に触れた画面だけ。
3. 時間の上限: 1 回の確認で 10 分（KJ 2026-12-28）。超えそうな確認（フルレース、`--level merge` の全部、`visual-all`、速さの `speed`、長い組）は、走らせる前に止まり、何を・なぜ・見込みの時間（何分）を書いて KJ の「はい」を待つ。見込みが分からないときも聞く。
4. 短い場面で確かめる: レースは確かめたい場面が入る長さだけ走らせる。フルレースを一部分を見るためだけに走らせない。途中から見たいときは docs/snapshot/README.md の保存と復元を使い、保存点と確かめた区間を記録する。
5. ログを詳しく残す: 走らせた回ごとに target\audit-2-YYYYMMDD\runs\<連番>_<名前>\ に、引数、コミット、コース、seed、クラス、ログ、ダイジェスト、時間を残し、runs\index.csv に 1 行足す。あとで一部を見たいときはログを読み、走らせ直さない。
6. 早めに止める: 測った値が外れたら（ダイジェストが 1 つでも違ったら）、その時点で打ち切る。直したあとは、直した所の確認だけを走らせ直す。同じ失敗が 2 回続いたらやり方を変え、さらに 2 回失敗したら止まって報告する。
7. 重い確認を並べない: ほかのセッションが KJPC で UE のビルドや重い処理をしている間は、速さを測らない。同じ確認を 2 回走らせない。
8. ゲートは緩めない: ダイジェスト（race_digest、製品プリセット 7 種、第0段で足す組、S1〜S4、ネイティブと WASM の一致）、決定性（同じ入力で 2 回走らせて 1 tick も違わない）、見た目の確認の基準を、時間のために省いたり緩めたりしない。差分がそのゲートの入力に触れたら回し、触れていなければ回さない。
9. Rust の全部の試験、fmt、clippy は GitHub の CI に任せる（KJ が push を言ったあと）。KJPC では回さない。既知の失敗は `tools/known-failing-tests.txt`。一覧にある試験が通るようになると CI が赤になるので、直したコミットでその行を消す。
10. 報告に、走らせた確認とそれぞれの時間、走らせなかった確認とその理由（「変えていない」「上限を超えるので KJ 待ち」）を書く。

## 既定の値（KJ が変えてよい。変えたら Design Contract に KJ の言葉と日付を書く）
1. **結果は 1 ビットも変えない**: 形を直すコミットはどれも、製品プリセットのダイジェスト 7 種、第0段で足す組、S1〜S4 のアプリのダイジェストと見た目を変えない。変わったら、そのコミットに誤りがあると見なして直すか戻す。わざと変えてよいのは、KJ が「はい」と言った直しだけで、形の直しとは別のコミットにする。
2. **道は 1 本**（KJ の問いへの答え）: 形を直すコミットは、同じコミットで古いコードを消して置き換える。新旧を並べる分岐、`_v2`・`legacy_`・`old_` の名前、起動オプション、`Pb2Config` の項目を、形を直すために足さない。小さく分けるのは git の履歴の上だけで、全部を 1 つの作業ブランチに 1 列に並べる。一時のスイッチは、結果を変える直し（KJ の「はい」のあと）にだけ使ってよく、その段の終わりまでに消す。
3. **小さいコミット**: 1 コミット 1 つのこと（1 つの共通化、1 つの表への移し替え、1 つの関数の分割）。どのコミットも単独で `git revert` できる。コミットのたびにビルドが通り、関わる試験が通る。ダイジェストは数コミット（5 つまで）ごとにまとめて回してよく、違ったら間のコミットを二分して原因を見つける。
4. **コースの違いはデータへ**: コースごとに違う値は `assets/tracks/<id>.rules.json`（とその読み込み `sim-track/src/course_rules.rs`）か、コースの JSON に置き、コードの表や名前・ID・長さ・ハッシュでの分岐にしない。青山もほかのコースと同じ道を通る（青山だけの組み立て道を無くす）。コードの中にコースの ID を書いてよいのは、カタログ（`sim-track/src/catalog.rs`）の既定のコースを選ぶ所と、試験の中だけ。
5. **車・クラスの違いもデータへ**: クラスで数を選ぶだけの `match` / `if` は、クラスごとの表（1 か所）に集める。車ごとの寸法や番号での分岐（`Family==N`）は、車ごとの表か assets の車のデータに移す。クラスでまったく違う仕組み（例: Formula のピット作業）は、分岐のかたまりではなく、同じ形の口（関数の型）で差し替える形にする。
6. **共通化は、実際に使う所が 2 つ以上あるときだけ**: 使い手が 1 つしかない一般化、先回りの抽象、使わない引数・型の仮引数は作らない。
7. **短くしても読みやすさは落とさない**: 短いとは、同じことを書く行が少なく、一度で読めること。1 行に詰めること、巧妙な式、意味の分からない短い名前は「短い」に入れない。長い関数は、名前の付いた手順の関数に分ける（目安: 1 関数 150 行、1 ファイル 1,200 行。AGENTS.md 10 節と同じ）。
8. **試験を先に**: コードを動かす・まとめる前に、その所の振る舞いを押さえる試験が無ければ足す（今の結果を記録する形でよい）。今ある試験は消さない。名前や置き場所を変えるときは中身を保つ。
9. **速さを落とさない**: 変えた所に関わる速さだけを測る。Rust は第0段で決めた短い組の 1 tick あたりの時間（3 回の中央値）、UE は描き方・毎フレームの処理に触れた所だけ（`tools/perf/check_budget.py`。長いので 3 節のとおり先に聞く）。基準より 3% 以上遅くなったら、その変更は入れない。
10. **新しい crate・外のライブラリは足さない**。`crates/sim-vehicle` は 1 行も変えない。`crates/sim-driver` は第5段で、結果を変えない分割だけ（CLAUDE.md 2 節の独立レビューの承認のあと）。
11. **消すのは、使われていないと確かめたものだけ**: 参照が無いことを `git grep`、ビルド、試験で確かめてから消す。起動オプション、設定の項目、途中保存の形に載っているもの、ツールのファイルは、使われていなくても KJ の「はい」のあと（保存した設定や自動の手順が使っているかもしれないため）。
12. **FFI の ABI**: 作り方の関数を 1 つにまとめると ABI が変わる。ABI の版を 1 つ上げ、呼ぶ側の UE（と `tools/sim_ffi_smoke`）を同じ段で直す。古い関数は残さない（呼ぶのは UE だけなので）。
13. **途中保存（docs/snapshot）**: 保存の形に載っている項目（`checkpoint_schema.rs`）を変えるときは版を上げ、再開の一致の試験を回す。古い保存が読めなくなる変更は「はい」の表に載せる。
14. **会場（UE の `Venue*` と `IsAoyamaRing` の会場の分岐）には手を付けない**: 会場のプロンプト（#111〜#114）がコースごとの表で置き換える計画のため。棚卸しの表には載せる。
15. **土台は origin/master**。ほかの作業のブランチと作業フォルダは読むだけ。

## KJ の「はい」が要るもの（第1段で一覧にし、返事が無ければ手を付けない）
- 結果・画面・音が変わる直し（前回の監査の 6 節の残り、この監査で見つけたもの）。1 つずつ、変わる所と確かめ方を書く。
- 起動オプションを消すこと（とくに Revert 25 個。どれも「KJ が前と比べて新しい方だけでよいと決めたら」消してよいと書いてある）、`Pb2Config` の項目を消すこと（製品でいつも同じ値のものの一覧と、それを使う試験・examples・途中保存）。
- 途中保存の版が上がって、古い保存が読めなくなること。
- `tools/diagnostics` などの、参照の無いツールのファイルを消すこと（一覧と、最後に使われたコミット）。
- リモートのブランチを消すこと（前回の監査の残り）。この作業ではしない。一覧だけ更新する。

## 言葉の意味
- 形の直し: 結果を変えずにコードの形を変えること（共通化、データへの移し替え、分割、短縮、使われていないコードの削除）。
- つぎはぎ: 同じことをする道が 2 本以上ある所、機能を足すたびに増えた `_with_X` の関数や切り替え、あとから付け足した特別扱い（名前・長さ・番号での分岐）、古い道が生きたまま残るスイッチ。
- コース専用・車専用のロジック: コースや車の名前・ID・長さ・ハッシュ・番号で分ける分岐と、コースや車の数値をコードに書いた所。データそのもの（assets、生成された形の表 `.inl`、焼き込み）はロジックではない。ただし、コースや車を足すたびにコードを足さなければならない所（登録の並び、`mod` の列）は、つぎはぎに入れる。
- 結果が同じ: 下の「結果が同じことの確かめ方」のダイジェストが全部一致し、同じ入力で 2 回走らせて 1 tick も違わないこと。

## 結果が同じことの確かめ方
1. 製品プリセットのダイジェスト 7 種: `py -I tools/check/run_checks.py --only product-digests`（青山、前回約 322 秒）。
2. 足す組（第0段で作る）: 青山だけでは守れない道を、短いレースのダイジェストで押さえる。少なくとも、新しい 4 コースそれぞれ（GT3、短い周回）、新しいコースの 1 つで Road と Formula と混走、予選あり、設定画面から作るレース（人格・能力・作戦 v2 を on）、途中からの再開 1 つ。製品プリセットと同じやり方（300 tick ごとの状態とパスの記録のハッシュ）。`tools/check/product_digest` に足すか、同じ形の別の道具にし、`digests.json` に別の名前の欄で記録する（`product` の欄は変えない）。全部で 10 分を超えないように周回と台数を選び、時間を測る。
3. UE: S1〜S4 のアプリのダイジェスト（`digests.json` の `app`）と、描き方に触れた画面の固定視点の画像。
4. WASM: WASM が通る経路に触れたときだけ、ネイティブと WASM の一致。
5. 基準は第0段で、変える前の master から、この KJPC で取る（ダイジェストは CPU とコンパイラで違いうる）。

## 絶対にしないこと（KJ が言うまで）
- GitHub への push、PR の作成・更新・マージ、ブランチの削除。ローカルの master を変えること。
- 結果・画面・音を変えること（既定 1）。形の直しのために新旧の道やスイッチを足すこと（既定 2）。
- crates/sim-vehicle を変えること。sim-driver を第5段の外で、または独立レビューの承認なしに変えること。新しい crate や外のライブラリを足すこと。
- 起動オプション、`Pb2Config` の項目、ツールのファイルを「はい」なしに消すこと。UE の `Venue*` と会場の `IsAoyamaRing` の分岐を変えること（既定 14）。
- 合格の基準や閾値を、根拠と前後の差を残さずに変えること。既知の失敗の一覧に、理由なく試験を足すこと。試験を消す・`#[ignore]` にすること。
- 生成された形の表（`ue/Source/**/*.inl` の数値、`*_bakes.rs` の数値）を手で書き換えること。置き場所を変えるときは、数値がビット単位で同じことを確かめる。
- ほかのセッションの作業フォルダに書く・消す・動かすこと、そのブランチを切り替える・リベースすること。本体のフォルダのブランチを切り替えること。KJ のコミットしていない変更の stash・破棄・コミット。自分が起動していないプロセスを止めること。

## 止まる条件（止まって KJ に報告し、返事を待つ）
- コミットしていない変更が本体にある、作業フォルダが作れない、fetch が失敗した、今の master の関わる試験が自分の変更の前から落ちる（既知の失敗の一覧にあるものを除く）。
- 準備 4 で、ほかの Racing の作業が走っている（まだ master に入っていないブランチのうち直近 3 日にコミットがあるもの、コミットしていない変更がある作業フォルダ、ほかのフォルダで動いている cargo・UnrealBuildTool・UnrealEditor）。第0段の前で止まり、一覧を報告する。KJ が「並べてよい」と言ったものだけ並べる。
- どれかのダイジェストが、形の直しで変わった。すぐ戻し、原因のコミットと最初に違う tick を記録する。同じ所で 2 回続いたら止まる。
- 同じ seed・同じ入力で 2 回走らせた結果が 1 tick でも違う。
- 速さが基準より 3% 以上遅い変更しか見つからない所（その所は直さずに残し、報告に書く。止まるのは、それが段の中心の変更のとき）。
- 独立レビューが同じ設計を 2 回 REJECTED にした（CLAUDE.md 4 節のとおり 1 回目は自分で直す）。
- sim-vehicle を変えないと済まない。sim-driver の意味（結果）を変えないと済まない。
- 10 分を超える確認が要る（3 節）。
- 第0〜7段の終わり（KJ が「止まらずに最後まで」と言ったときは、ここでは止まらない）。

## 準備（本体のフォルダは何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel`、`git remote -v` に github.com/oh12kj-dot/Racing）。CLAUDE.md の冒頭どおり `py -I tools/clean_workspaces.py check` を実行する。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧とブランチ名を報告する。
3. 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`、`git fetch origin` のあとの `git rev-list --left-right --count master...origin/master` を記録する。
4. 走っているほかの作業を調べる（この作業はほぼ全部のファイルに触れるので、1 つだけで走らせる）:
   - `git worktree list` の作業フォルダごとに、ブランチ、HEAD、`git -C <作業フォルダ> status --porcelain`（読むだけ）、`git log -1 --format=%ci`。
   - `git for-each-ref --sort=-committerdate --format="%(refname:short) %(committerdate:iso)" refs/heads refs/remotes/origin` のうち、直近 3 日にコミットがあり `git merge-base --is-ancestor <ブランチ> origin/master` が偽のもの。それぞれ `git diff --name-only origin/master...<ブランチ>` で触っているファイル。
   - ほかのフォルダで動いている cargo、rustc、UnrealBuildTool、UnrealEditor、UnrealEditor-Cmd（`Get-Process` とそのパス。読むだけ）。
   - とくにセーフティカー（safety-car-*、#95）、ピットの作業員（pit-crew-*、#104）、ハヤカゼの会場（venue-hayakaze-* や会場の作業）、ピット入口の追突の直しが master に入ったかを書く。
   - 走っているものがあれば、止まる条件のとおり止まる。
5. 作業フォルダとブランチを作る: `powershell -ExecutionPolicy Bypass -File tools\worktree\new_worktree.ps1 -Name audit-2 -Branch audit-2-YYYYMMDD`（YYYYMMDD は今日。同じ名前があれば -2 などを付ける）。docs/worktrees.md の手順どおり作業フォルダに移り、`.session-env.ps1` を読み込む。続けて `git fetch origin code-audit-2-prompt-2027-01-02` と `git checkout origin/code-audit-2-prompt-2027-01-02 -- docs/audit-2/` でこのプロンプトを取り込み、最初のコミットにする。`git rev-parse HEAD` を基準のコミットとして記録する。build\.keep-workspaces.json に印を付ける（docs/retention.md の手順）。
6. 結果の置き場所: target\audit-2-YYYYMMDD\（git の外）。文書と小さい CSV（1 つ 200 KB 以下）だけを docs\audit-2\YYYY-MM-DD\ に置いてコミットする。

## 最初に読むもの
1. CLAUDE.md、AGENTS.md（2 節の設計の承認、4 節、5 節の不変条件、6 節の座標、9 節の検証、10 節の UE の作り方、ビルドの再利用）、HANDOFF.md、TODO.md、ARCHITECTURE.md、docs/ue-architecture.md。
2. 前の監査: docs/audit/2026-12-21/REPORT.md（3 節の表、6 節の KJ の判断待ち、7 節の残り 5〜9）。findings は、その区域の段で関わる所だけ読む。
3. コースの作業のまとめ: docs/circuits/ の最新の報告、docs/driving/ のコース依存の報告（RETURN-TO-CIRCUITS.md があれば）。会場のプロンプト（ハヤカゼ #111 が master に入っていれば docs/circuit-venues/hayakaze/ の報告、無ければ `git show origin/venue-hayakaze-prompt-2027-01-01:docs/circuit-venues/hayakaze/VENUE-PROMPT.md`）の「共通の土台」の所（会場の分岐を誰が持つか）。
4. 検証の道具: tools/check/run_checks.py（`product_digests` 242 行）、tools/check/product_digest/src/main.rs、tools/check/digests.json、docs/snapshot/README.md、tools/check_ue_structure.py とその基準 docs/optimize/structure-baseline.json。

## 読む場所（2027-01-02 に origin/master `1b7daa74` で確かめた。行は目安。ずれていたら関数や型の名前で探す。ここに無い所を広く探す前に、まずここを読む）
- **コースのデータ（第2・3段）**
  - `crates/sim-track/src/course_rules.rs`: 10-77 `CourseRules` / `GridRules` / `Calibration` / `ClassCalibration`、79 `AOYAMA_RULES`、122 `aoyama_legacy`、130-152 `from_json`（136 と 146 が青山の特別扱い）、154-185 `validate`（`road_models` の 17、`ClassCalibration<5>/<1>/<17>` の車の数）、189-200 `validate_pit`（192 が青山の特別扱い）。
  - `crates/sim-track/src/catalog.rs`: 8 `DEFAULT_TRACK_ID`、`TrackEntry`、`select`。`assets/tracks/tracks.json` と `<id>.rules.json` 5 つ。
  - `crates/sim-core/src/start_turn.rs`: 5-45 `Entry` と `ENTRIES`（5 コースの `exit_m`、`asphalt_grip`）、48-60 `attach_course_values`。呼ぶ所 `world.rs:561`、`lib.rs:61`。`ground.rs:164` の 0.97。
  - 焼き込みの登録: `crates/sim-core/src/lib.rs:37-50`（`mod *_bakes`）、`racing_line.rs:192-246`（`fnv`、`BAKED_LINE_TABLES`、`find_baked_line`、`track_hash`）、`world.rs:756 attach_baked_route_lines`、`781-832 attach_selected_course_lines`（787-791 指紋の並び）、`833 attach_spectator_road_lines`、`843 attach_road_grid_lines`、`902 attach_reserved_lines`、`349-351` と `755` の `baked_dive_bonus_disabled`、`baked_dive_limits.rs:40-70`、`baked_lines.rs`、`*_bakes.rs` の頭（`GEOMETRY_FINGERPRINT`、`LINES`、`LIMITS`）。
- **sim-session（第3段）**
  - `crates/sim-session/src/lib.rs`: 100-135 `ROAD_FAMILY_COUNT`・`ROAD_GRID`・`road_family_for_slot`・`road_specs`、263 `GRID_D_LAT_M`、1110-1215 `Pb2Config`（41 項目）、1217-1262 `Default`、1269 から `pb2_current` ほかの組み立て、1394-1400 環境変数の off、1587 `from_course`、1595 `LEGACY_FIRST_CORNER_EXIT_S`、1598-1640 `IncidentCapture::supported_layout` と `IncidentLayout::Legacy`、1763-1865 `new` / `new_with_overtaking` / `new_with_config` / `new_on_course`、1864-1895 `new_on_course_with`（1873 が青山の別の道）、1898 `new_course_probe`（1907）、1917 `build_selected_course`、1964 `new_attack_on_course`、1987 `new_from_resolved`、2020 `build`、2035 `build_on_course`（約 545 行）、2916 `step_one`（約 408 行）。
  - `crates/sim-session/src/race_setup.rs`: 25 `RaceClass`、330-380 `Measured` と `measured()`（青山の値）、643 `resolve`、649 `resolve_qualified`、653 `resolve_for_course`、733 `resolve_class`、1235 付近の `Pb2Config` の組み立て。
  - `crates/sim-session/src/mixed.rs`: 67 `course_field_lap_s`、98-107 `field_lap_s`（青山の値）、110 `slower_class_laps`、192 `resolve_mixed`、371 `build_mixed`（約 289 行）。`RaceClass::` 56 か所。
  - `crates/sim-session/src/strategy_course.rs`（3-20 の説明、44、67-102 `of_class` と `CourseStrategy::of`）、`team_strategy_v2.rs`（`RaceClass::` 22 か所）、`strategy_planner.rs:146 profile`（約 426 行）、`strategy_tyres.rs`、`qualifying.rs:60`、`checkpoint.rs:471,508,565,631`、`checkpoint_schema.rs:6,60`。
- **sim-ffi と sim-wasm（第4段）**
  - `crates/sim-ffi/src/lib.rs`: 916 `SIM_PRESET_DEFAULT` の `Pb2Config`、1228 `sim_race_create`、1921 `_with_setup`、1942 `_with_weather`、2698 `_from_setup`、2815 `_from_setup_with_incidents`、2844 `_from_setup_with_options`、2877 `_from_setup_with_strategy`、2990-3015 `rules_of`（3006 が青山の特別扱い）、3023 `_on_course`、3806 `_with_personas`、3835 `_with_abilities`、3897 `_from_setup_with_personas`、4239-4243 試験の環境変数。ABI の版の定数とヘッダ `crates/sim-ffi/include/sim_ffi.h`（1,730 行。再生成とヘッダ一致の試験）。
  - 呼ぶ側: UE の `SimWorker.h`・`SimWorker.cpp`・`RaceStartup.cpp`・`RacePenaltyAbi.h`・`RaceStrategyAbi.h`（`sim_race_create` を grep）、`tools/sim_ffi_smoke/smoke_test.py`、`tools/ue_python/bake_sim_ffi.py`。
  - `crates/sim-wasm/src/lib.rs`（1,774 行、`wasm_bindgen` 9 か所）: sim-ffi と同じ組み立てを二重に持っていないか（前回の残り 8）。
- **sim-driver（第5段）**
  - `crates/sim-driver/src/driver.rs`: 726 `Driver::update`（約 2,361 行）、`pub fn set_*` 52 個（ほかの crate からの呼び出しは sim-core の world.rs と sim-session の lib.rs を grep）。`rejoin.rs:456 update_attitude`、`engagement.rs:1653 step_engagement`、`2142 try_attack`、`2648 try_setup`、`3154 attack_step`、`engagement/release_pace.rs:297 apply_release_pace`、`controller.rs:635 update_with_bounds`、`green_preparation.rs:87 update`、`racecraft.rs:1536 compare`、`ownership.rs:560 ownership_prediction_steps`。
- **sim-race と sim-core の残り（第2段）**
  - `crates/sim-race/src/pit.rs:453 update_running`（約 261 行）、`crates/sim-track/src/pit.rs:258` 付近（`sim-race/src/pit.rs:948` 付近と同じ並び）、`crates/sim-core/src/world.rs:2480 step_sim_tick_overrides_observed`（約 310 行）、`contact.rs:514` と `wake.rs:146`（同じ並び）。
- **UE C++（第6段。`ue/Source/RaceSpectator/`）**
  - クラスの分岐の多いファイル: `RaceField.cpp`（46）、`RaceStartup.cpp`（39）、`RaceAudio.cpp`（31）、`RaceGarageRoom.cpp`（27）、`RaceAudioMix.cpp`（19）、`RaceSpectatorQa.cpp`（16）、`RaceHudDesk.cpp`（12）、`RaceSetupSelfTest.cpp`（11）、`RaceMenuFlow.cpp`（10）、`RaceAudioTone.h`（10）、`PitCrewSetup.cpp`（10）、`RaceSetup.cpp`（9）、`RaceRunConfig.h`（7）。`RaceLineup.h:6` `ERaceClass`。
  - 車の番号の分岐: `RoadCarGrid.cpp:112, 267-314`、`RoadMidEngineApproxArt.cpp:198-199`、`RoadPressTools.h`、`RoadProductionDetail.h`、`RoadNewCoupeArt.h`、`RaceAudioMix.cpp`（`Family==` / `Model==` を grep）。同じ並びの多い組 `RoadCivicApproxArt.cpp` と `RoadMidEngineApproxArt.cpp`、`RoadGR86MeasuredArt.cpp` と `RoadZApproxArt.cpp`。
  - クラスごとの同じ役目: `RoadCarGrid.cpp`・`FormulaGrid.cpp`（521 `Bind`、852 `Apply`）、`RoadHumanV2.cpp`（296 `Apply`、1240 `Report`）・`HumanDriverV2.cpp:219 Apply`・`FormulaHumanV2.cpp`、`PitCrewPlayback.cpp:158 Apply`・`PitCrewFormula.cpp:9 FormulaService`。
  - 長い関数: `RaceAudioSpeechRace.cpp:396 DispatchSpeech`、`RaceAudioSpeechTopics.cpp:377 DispatchScored`、`RaceAudioMix.cpp:30 Generate`、`RaceAudio.cpp:376 Update`、`RaceAudioSpeechPlay.cpp:505 PlaySpeech`、`GT3Cockpit.cpp:1855 WriteReport`、`RaceDirectorV1.cpp:26 BuildCandidates`、`RoadCarGrid.cpp:1228 Apply`。
  - コースの見分け（会場以外）: `TrackMesh.h:86 IsAoyamaRing`、`TrackMesh.cpp:392-407`（青山の材質）と `494-497, 771, 799`（`bAoyamaRubber`、長さで判定）、`RaceAudio.h:391 bAoyama()` と `RaceAudioSpeechTopics.cpp:205, 219, 239, 543, 598, 609, 630`、`RaceGridShow.cpp:156`、`RaceFiles.h:15, 55`（名前の文字で判定）、`RaceAudioSpeechEvents.cpp`（aoyama を grep）、`PitCrewSetup.cpp`、`CourseHeatShimmer.h`、`RaceQaSurfaceId.cpp`。会場の所（`VenueFacilities.cpp:197, 587, 772, 792, 810, 1038, 1067`、`VenueScene.cpp:367, 395`、`RaceVenueStage.cpp:159`）は表に載せるだけで変えない（既定 14）。
  - 起動オプション: `SimAppOptionTable.inl`（265 行の表。196 から Revert の行、1-40 の書き方）、`tools/list_simapp_options.py`、`docs/simapp-options.md`。
- **ツール（第7段）**
  - `tools/diagnostics/`（540 本）、`tools/check_trackside_crowd.py`・`check_trackside_sight.py`・`check_spectator_banks.py`、`tools/ue_python/build_gt3_instruments.py`・`build_gt3_race_display.py`、`tools/overtaking_opportunity.py`・`overtaking_passes_sector.py`、`tools/blender/build_vehicle.py`（1108 `build_grid_body`、1835 `build_grid_details`、2569 `build_vehicle`）、`tools/check_ue_structure.py`、`.github/workflows/ci.yml`。

## 役割の読み替え
CLAUDE.md の Opus・Sonnet の役割は、使っている AI に読み替える。独立レビューは、別のモデルか、この会話を知らない別のセッション（サブエージェント）に、対象・理由・影響範囲・今の契約・候補・検証計画・反証の条件だけを渡して頼む。どちらもできない道具なら、自分で項目表を作って 1 項目ずつ確かめ、そう報告に書く。サブエージェントに区域を分けて読ませるときは、このプロンプトの検証の決まりと「絶対にしないこと」をそのまま渡す。

## 第0段: 棚卸しと基準（製品のコードは変えない）
1. 棚卸しの表 docs\audit-2\YYYY-MM-DD\00-inventory.md と candidates.csv を作る。上の「今のコードで分かったこと」は手がかりで、数え直し、見落としを探す。列: 区域、場所（ファイル:行、関数）、種類（コースの分岐／コースのデータの二重持ち／コースを足すたびに足すコード／クラスの分岐／車の分岐／同じ役目の二重実装／`_with_X` のつぎはぎ／生きている古い道／使われていないコード／長い関数／長いファイル／重複した並び）、今の振る舞い、直し方の案、結果が同じと言える理由、確かめ方、見込みの大きさ、「はい」が要るか。
   - 数える道具は `tools/audit/scan.py`（標準ライブラリだけ、試験 `tools/test_audit_scan.py` 付き）として足す（製品のコードは変えない）。あとの定期の監査（docs/audit-2/AUDIT-PERIODIC-PROMPT.md）が毎回これで全体を数えるので、種類ごとの数と場所の一覧を CSV（`--out <フォルダ>` に counts.csv と spots.csv）で出し、前回の CSV と比べる `--compare <前回のフォルダ>` を持たせる。数えるもの: コースの名前・ID・長さ・ハッシュでの分岐、クラスの分岐、車の番号の分岐、`_with_X` の関数の組、`_v2`・`legacy_` の名前、150 行を超える関数、1,200 行を超えるファイル、8 行以上同じ並び、起動オプションの Revert と読む所の無い行、参照の無いツールのファイル。試験と examples と生成物（`.inl`、`*_bakes.rs`）は分けて数える。全体で数分以内に終わること。
   - `Pb2Config` の 41 項目について、製品の 7 プリセット、設定画面の道（`race_setup.rs`）、FFI の各作り方で実際に入る値の表を作り、「製品でいつも同じ値」「試験と examples だけが別の値」を分ける。
   - 起動オプション 265 個について、読んでいる所の数と、製品・ショートカット・tools・CI が使っているかの表を作る。
2. 基準を取る（変える前の master、この KJPC で）:
   - 製品プリセットのダイジェスト 7 種（入力が同じなら使い回し）。
   - 足す組（「結果が同じことの確かめ方」2）を作り、1 回取り、`digests.json` の新しい欄に記録する。同じ入力で 2 回目を短く走らせ、決定性を確かめる。時間を測り、10 分を超えないように分ける。
   - S1〜S4 のアプリのダイジェスト: `digests.json` の `app` が今の master のビルドと合うか（UE のビルドが要るなら、その時間を見込んでから。10 分を超えるなら聞く）。
   - 速さの基準: Rust は足す組のうち 2 つ（青山の GT3 と新しいコースの混走など）の 1 tick あたりの時間を 3 回測って中央値。
3. 報告: 表の要約（種類ごとの数、ひどい所の上位 15、前回の監査から直ったもの・悪くなったもの）、基準の値と時間、足した組。→ 止まる

## 第1段: 計画、試験、Design Contract、独立レビュー
1. 区域ごと（土台の crate とコースのデータ、sim-session、sim-ffi/sim-wasm、sim-driver、UE、ツール）に、コミットの並び（1 コミット 1 つのこと）を書く。各コミット: すること、消す古いコード、新しい形、結果が同じと言える理由、足す・使う試験、回す確認とその見込みの時間。効き目が大きく壊す心配が小さい順に並べる。
2. 試験を先に足す（既定 8）。とくに: コースのデータの読み込み（5 コースの rules.json から今のコードの値と同じ数がビット単位で出ること）、クラスの表（今の `match` と同じ値）、FFI の作り方（今の 12 通りと同じレース）、UE のクラスの表（今の分岐と同じ値。C++ の単体試験 `tools/check/compile_cpp.py` の形か、QA の自己試験）。
3. Design Contract（docs\audit-2\YYYY-MM-DD\DESIGN-CONTRACT.md）: 区域ごとの新しい形（部品の地図、データの置き場所と項目、クラスの表の形、FFI の新しい作り方の関数と ABI の版）、道は 1 本（既定 2）をどう守るか、反証の条件、検証の計画と見込みの時間。既定の値で KJ が変えたものは、KJ の言葉と日付を書く。
4. 「KJ の「はい」が要るもの」の一覧 docs\audit-2\YYYY-MM-DD\NEEDS-KJ.md（項目ごとに、何を、なぜ、消す・変えると何が起きるか、戻し方）。
5. 独立レビュー（CLAUDE.md 2 節。複数のサブシステムの契約と FFI を変えるので必須）。APPROVED か APPROVED WITH NOTES になってから第2段へ。sim-driver の分割は、この時点で別に承認を受ける（第5段の前提）。
6. 報告: 計画の要約、足した試験、レビューの結論、NEEDS-KJ の一覧。→ 止まる

## 第2段: 土台の crate とコースのデータ（sim-track、sim-core、sim-race、sim-line、sim-math）
1. コースのデータを 1 か所に: `start_turn.rs` の `ENTRIES` の値（1 コーナーの出口、路面のグリップ）を rules.json の項目として読み、表とハッシュでの引き当てを消す（同じ意味の項目が既にあれば二重に作らない。意味が違うなら名前で分ける）。rules.json に足すのは今の値そのまま。
2. 焼き込みの登録を 1 か所に: コースを足すたびに足す所（`mod *_bakes`、`BAKED_LINE_TABLES`、指紋の並び、`baked_dive_limits` の並び）を、1 つの表（コースごとに 1 行）から引く形にする。焼き込みの数値をデータのファイル（`include_str!` で読む JSON など）に移すかは、数値がビット単位で同じで、読み込みの速さが落ちないときだけ。移さない判断もあり、その理由を書く。
3. 同じ並びの重複（sim-race と sim-track の pit、contact と wake、sim-core の長い関数）を、使い手が 2 つ以上あるものだけ共通にする。
4. 青山の特別扱い（`course_rules.rs:136, 146, 192`）は、第3段で青山が同じ道を通るようになってから消す（この段では、消せる形にするところまで）。
5. 確かめ: 関わる crate の試験、ダイジェスト（製品 7 種と足す組）、速さ。→ 止まる

## 第3段: sim-session
1. 組み立て道を 1 本に: 青山も `resolve_for_course` と `build_selected_course` の道を通るようにし、`new_on_course_with` の青山の分岐、`race_setup::resolve` と `new_from_resolved` の重なりを消す。青山の値（`measured()`、`field_lap_s()`、`ROAD_GRID`、`GRID_D_LAT_M`、`LEGACY_FIRST_CORNER_EXIT_S`）は aoyama_ring.rules.json から読む。`aoyama_legacy()` と「コードの値と同じか」の確かめ、`supported_layout` の形の比べは、要らなくなったら消す（途中保存の形に載っているものは既定 13）。
2. クラスの表: `RaceClass` で数を選ぶだけの `match` を、クラスごとの表（1 か所）に集める。クラスで仕組みが違う所は、同じ形の口にする。`spectator_road` などのクラス別の印は、クラスから決まるなら表に入れる（`Pb2Config` の項目を消すのは「はい」のあと。この段では、消せるようにするところまで）。
3. `lib.rs`（4,724 行）を部品に分ける（組み立て、1 tick の進め方 `step_one`、ピットの配線、作戦の配線、事故の記録など）。`build_on_course` と `step_one` は名前の付いた手順に分ける。`mixed.rs` と `lib.rs` の同じ並びをまとめる。
4. 確かめ: sim-session の試験、ダイジェスト（製品 7 種と足す組。とくに予選、設定画面、途中からの再開）、速さ。→ 止まる

## 第4段: sim-ffi と sim-wasm と、それを呼ぶ UE の所
1. レースの作り方を 1 つに: 12 通りの `sim_race_create*` を、1 つの設定の構造体（コース、設定画面の中身、天気、事故の記録、作戦、人格、能力、予選の結果）を受け取る 1 つの関数にする。ABI の版を 1 つ上げ、ヘッダを再生成し、UE の呼ぶ所と `tools/sim_ffi_smoke` を同じ段で直す。古い関数は残さない（既定 12）。
2. `rules_of` の青山の特別扱いを消す（第3段のあと）。sim-ffi の `lib.rs` の重複（203 か所）を、共通の手順にまとめ、ファイルを部品に分ける。
3. sim-wasm が sim-ffi と同じ組み立てを二重に持っていれば、sim-session の同じ関数を呼ぶ形にする。WASM の外への形は変えない。
4. 確かめ: sim-ffi の試験（ヘッダ一致、panic を捕まえる試験、製品の GT3 設定の一致）、FFI を通したダイジェスト、WASM に触れたならネイティブと WASM の一致、UE のビルドと `run_checks.py --level quick --changed`、S1〜S4。→ 止まる

## 第5段: sim-driver（結果を変えない分割だけ）
1. 第1段で承認を受けた範囲だけ。`Driver::update`（約 2,361 行）を、名前の付いた手順の関数（観測、発進、譲り合い、追い抜き、ピット、操作の出力など、今の順番どおり）に分ける。計算の順番、浮動小数の式、分岐の順番は変えない。
2. 52 個の `set_*` を、1 つの設定の構造体で渡す形にするかは、呼ぶ側（sim-core、sim-session）が同じ段で直せて、結果が同じときだけ。
3. ほかの長い関数（`update_attitude`、`attack_step`、`try_attack`、`update_with_bounds` など）も同じやり方。1 関数 1 コミット。
4. 確かめ: sim-driver の関わる試験、ダイジェスト（製品 7 種と足す組）、同じ入力で 2 回、速さ。実装のあと bounded な監査を 1 回（CLAUDE.md 3 節）。→ 止まる

## 第6段: UE C++
1. クラスの表: `ERaceClass` / `bRoadRace` / `bFormulaRace` などで数を選ぶだけの分岐を、クラスごとの表（1 か所、たとえば `RaceClassProfile.h`）に集める。画面・音・起動の流れで、クラスで仕組みが違う所は同じ形の口にする。
2. 車の寸法の表: `Family==N` / `Model==N` の式の中の数字を、車ごとの表に移す（値はそのまま）。同じ役目の二重実装（グリッド、ドライバーの体、ピットの作業員）は、第0段で測った重なりが大きいものだけ共通の部品にし、違いは表か口で渡す。
3. コースの見分け（会場以外）: `IsAoyamaRing()` の長さでの判定、`bAoyama()`、`bAoyamaRubber`、`RaceFiles.h:55` の名前の文字での判定を、コースの ID（カタログ）とコースのデータ（rules.json か会場の JSON の項目。実況のコーナーの名前や数など）で決める形にする。会場の所は変えない（既定 14）。会場のプロンプトが使う `IsAoyamaRing()` は、会場の所から呼ばれている間は消さず、中身を ID での判定にしてよいか独立レビューに聞く。
4. 長い関数（`FRoadHumanV2::Apply`、`FPitCrewPlayback::Apply`、`DispatchSpeech`、`DispatchScored`、`Generate` など）を名前の付いた手順に分ける。1 行に詰めた式（例 `RoadCarGrid.cpp:112`）は、読める形に書き直す（既定 7）。
5. 起動オプション: 読む所の重なりを整理する。消すのは NEEDS-KJ で「はい」をもらったものだけ。消すときは表の行、読む所、スイッチの後ろの古い道を同じコミットで消し、`docs/simapp-options.md` を再生成する。
6. 確かめ: ビルド、`run_checks.py --level quick --changed`、`py -I tools/check_ue_structure.py`（大きさの基準を下げる `--update` は、小さくなったときだけ）、S1〜S4 のダイジェスト、描き方に触れた画面の固定視点の画像、毎フレームの処理に触れたなら速さ（長いので先に聞く）。→ 止まる

## 第7段: ツールと CI の検査
1. 似た検査・ビルドの道具の重複を、共通の関数にまとめる（使い手が 2 つ以上）。その道具の試験を回す。
2. `tools/diagnostics` ほかの参照の無いファイルは、NEEDS-KJ で「はい」をもらったものだけ消す（docs と証拠の文書が名前を挙げているものは残すか、その文書を直すかを一覧に書く）。
3. 元に戻らないための検査を CI に足す（`check_ue_structure.py` と同じ考え方、理由を書けば外せる）:
   - Rust の大きさ: 1 ファイル 1,200 行、1 関数 150 行を超えるものは今の大きさを基準に記録し、増えたら落ちる。生成物と試験は除く。
   - コースの見分けの禁止: 製品のコード（crates/ と ue/Source、試験とカタログを除く）でコースの名前・ID・長さ・ハッシュと比べる所を新しく足したら落ちる。
   - 車・クラスの分岐の上限: 第6段のあとの数を基準にし、増えたら警告。
   - 検査の道具には試験を付ける。CI の時間（今は約 27 分）を大きく延ばさない。
4. 確かめ: 足した検査の試験、ci.yml の構文。→ 止まる

## 第8段: まとめと master の前の確認
1. 最新の origin/master を取り込み（ほかの作業が入っていたら、ぶつかった所を直し、関わる確認だけを回し直す）、`run_checks.py --level merge --changed`（10 分を超える見込みなら止まって聞く）。
2. docs\audit-2\YYYY-MM-DD\REPORT.md: 土台とコミットの一覧（区域ごと）、種類ごとの前後の数（コースの分岐、クラスの分岐、車の分岐、`_with_X`、長い関数、長いファイル、重複した並び、行数）、ダイジェストと速さの前後、独立レビューの結果、直さなかったものとその理由、NEEDS-KJ の残り、確かめていないこと。
3. HANDOFF.md と docs/ue-architecture.md（部品の地図が変わったら）を更新する。
4. 次の定期の監査（docs/audit-2/AUDIT-PERIODIC-PROMPT.md）のための基準を残す:
   - `py -I tools/audit/scan.py --out docs/audit-2/YYYY-MM-DD/scan-after` で終わりの数を取り、第0段の数と並べて REPORT.md に書く。
   - docs/audit/bases.md を作る（無ければ）。1 行に 1 回の監査: タグの名前、コミット、日付、この監査の REPORT.md の場所、scan の CSV の場所（上の scan-after）、種類ごとの数、直さずに残したものの一覧の場所、NEEDS-KJ の残りの場所。最後の行にこの監査を書き、コミットする。
   - そのコミットに注釈付きのタグ `audit-base-YYYYMMDD` を付ける（`git tag -a audit-base-YYYYMMDD -m "全体のコード監査 2 の終わり"`。同じ名前があれば `-2` などを付ける）。タグはローカルだけに作り、push はしない（KJ が push を言ったとき、ブランチと一緒に `git push origin audit-base-YYYYMMDD` を頼む）。このブランチが master に入ると、タグのコミットは master の祖先になり、定期の監査はそこからの差分だけを見る。
5. push はしない。KJ に push と PR を頼む一言を報告の最後に書く（CI で全部の試験を回すため。タグの push も頼む）。まだ貼っていないプロンプト（会場 #112〜#114 など）の「読む場所」の行番号がずれることも書く。
6. 報告。→ 止まる

## 報告の書き方（どの段も）
- 最初の 1 文で、その段の結果と、KJ がすることがあるかを書く。
- 種類ごとの前後の数、走らせた確認とそれぞれの時間、走らせなかった確認とその理由。
- 合格しなかったもの、緩めたもの、直さなかったもの、確かめていないものは隠さず書く。
- 長い表とログは docs\audit-2\YYYY-MM-DD\ と target\audit-2-YYYYMMDD\ に置き、報告にはその場所を書く。
