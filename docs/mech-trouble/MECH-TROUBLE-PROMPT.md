# メカニカルトラブルのプロンプト（オーバーヒート、ギアの不調、パンクを、負荷と損傷の理由つきで起こす）

2026-12-29 作成。KJ の依頼「以下をそれぞれ分けてプロンプトにして」の 2 つ目（「メカニカルトラブル：オーバーヒート、ギア不調、タイヤのパンクなど。発生には必ず負荷や損傷による理由を持たせる。」）。同じ依頼のチーム代表モード、能力の個性、サーキットの特性は別のプロンプトになる。Claude Code、Codex、そのほかのコーディング用 AI のどれに貼っても同じように動く共通版（ツールごとの版は作らない）。このプロンプト自体はまだ実行していない。

## これは何か
今の Racing で、車が「壊れる」仕組みは 1 つだけある。**強い接触のあと、エンジンの駆動トルクが 6〜12% 落ちたままになる**（`World::set_contact_consequence`、レースの設定の Contact damage の行、既定は off）。リタイアにはならず、ピットでも直らない。タイヤは 4 本ごとに温度と摩耗を持ち（作戦の作業で S/M/H もある）、燃料が尽きるとエンジンは止まる。

**エンジンの温度、ギアボックスの傷み、タイヤの空気（パンク）は、どこにも無い。** リタイアの理由には「その他」（3 番）があり、点検用の `schedule_retire` が「機械の故障のように」車を止められるが、理由は無い。

このプロンプトは、KJPC の AI に次を作らせる。トラブルは乱数で起こさず、負荷と損傷が積み重なって線を越えたときだけ起こし、理由の内訳を記録する。同じ seed なら同じトラブルになる。
1. 棚卸しと、今のレースで車が受けている負荷の量を短い走行で測る（何も変えない）。
2. 設計と独立した点検（`world.rs` の物理の入口に触れるので必須）。
3. Rust の見積もりだけ（記録するが走りに効かせない。スイッチを入れてもダイジェストが同じ）。
4. 効き目とチームの対応（出力の制限、ギアの不調、パンクでピットへ、リタイア）。
5. FFI、設定の行、画面、音、カメラ。
6. 実況と字幕。
7. まとめの確認（フルレースの一括は KJ の「はい」のあと）。

各段のあとで止まって報告する。貼るときに「止まらずに最後まで」と書き足せば、止まらずに第6段まで進む（凍結クレートの「はい」、ダイジェストの変化、測った値が合わない、10 分を超える確認、ほかの作業とぶつかるファイル、のときだけ止まる）。push、PR、マージ、配布版の更新は KJ が言うまでしない。

## 調べて分かったこと（2026-12-29、origin/master `17703f31`）
- **接触の損傷**: `crates/sim-core/src/world.rs` の `set_contact_consequence`。接触の計算（`contact.rs`）が 100 kN 以上・近づく速さ 8 m/s 以上・24 kJ 以上の接触を選び、`sim-vehicle` の `Vehicle::record_contact_power_loss`（上限 0.12）に渡す。効き目は `powertrain.rs` の `drive_scale`（15 m/s 以下では効かず、30 m/s で最大）。ブレーキ、ステア、ピット、リタイアには触れない（docs/contact-consequence.md）。UE の `RaceSetup.h` の `Damage`（既定 0）→ `RaceSetup.json` の `contact_damage` → FFI → `RaceSession::configure_contact_consequence`。
- **使える負荷の材料**: 4 輪ごとのタイヤの温度と摩耗（`consumable.rs` の `TyreThermalState`、摩耗の崖 `w_cliff`）、`AeroWake`（前の車の乱れた空気）、`powertrain.rs` の `gear`・`shift_timer`・回転とリミッター、接触の力と接触点（`contact.rs`、`IncidentLog`）、路面の種類（`sim-core/src/ground.rs`、縁石・砂利・芝）。
- **受け皿**: リタイアの理由の番号（0 なし、1 Beached、2 ピット手続き、3 その他）、止まった車の hazard と 120 秒の撤去（docs/stopped-car-on-track.md）、`World::set_pit_call`（車をピットに呼ぶ）、`World::set_pace_bias` と `PaceMode::Save`（ペースを落とす）、`IncidentLog`（`incidents.rs`）、ペナルティ（`stewards.rs`）、保存と復元（docs/snapshot/README.md、各 `checkpoint_schema.rs`）、UE の `CastRetired`・`CastRetiredGravel`・`CastSlowCar`、`RaceHudCarPanel`、煙の仕組み（`BrakeLockSmoke`、`CourseSmoke`、`GT3Effects`）。
- **壁**:
  - `crates/sim-vehicle/**` と `crates/sim-driver/**` は凍結クレート。`ControlInput` の説明は「ドライバーが出せるのはこの操作だけ」。このプロンプトは、ドライバーの出力は変えずに、`sim-core` の `world.rs` で「車の機械が受け付ける範囲」（スロットルの上限、入らないギア、変速の保持）を狭める形にしている。独立した点検で決まりと両立するかを確かめる。
  - パンクには本当はタイヤごとの空気の状態が要り、それは `sim-vehicle` の中にある。まず `sim-core` の中で、パンクした車の路面の問い合わせ（`GroundProbe`）をそのタイヤの所だけ包み、グリップ・転がり抵抗・接地点を変える形で試す。足りなければ `sim-vehicle` に 1 つの値を足す案を出して KJ の「はい」を待つ。
  - ドライバーはトラブルを知らない（凍結）。ペースを落とす・ピットに入るは、チームの側（`sim-session`）から今ある口で指示する。ブレーキの過熱は、ドライバーが合わせられず不自然な事故になるので入れない。
  - 今の接触の損傷は出力の低下だけで、どこに当たったかを使っていない。このプロンプトは、車の前の 4 分の 1 → ラジエーター、後ろ → ギアボックス、タイヤの近く → パンク、と当たった場所を理由に使う。

## 走っている作業との関係と、貼る時期
master の記録では、作戦 #94、ペナルティ #96、保存と復元 #91、個性 #93、F1 #71、予選 #103（2026-12-29 20:24 に「master とデスクトップに入った」と記録）はもう master に入っている。
- **今すぐ貼ってよい段**: 準備、第0段（読むだけと短い走行）、第1段（文書だけ）。どの作業ともぶつからない。ただし第0段の短い走行は CPU を使うので、ほかのセッションが速さを測っている最中は避ける。
- **コースの地面（#102、KJPC で作業中）**: UE の素材とコースの見た目だけ。このプロンプトの Rust の段（第2・第3段）とはぶつからない。第4段の画像は、地面の作業が master に入ってから撮るほうが、前後の比べがずれない。
- **ドライバーの体と動き（#99、KJPC で作業中）**: `sim-ffi` の `lib.rs` と `sim_ffi.h`（読むだけのステアの関数と ABI）、`SimWorker.*`、`SimRecording.*` を変える。第2・第3段は並べてよい。**第4段（FFI と UE）は #99 が master に入ってから**（ABI の番号と `SimRecording` がぶつかる）。
- **予選（#103）**: master に入っている。もし KJPC でまだ仕上げが走っていれば、`race_setup.rs`、`lib.rs` の resolve、`RaceSetupDesk.*` がぶつかるので、第2段からは予選が終わってから。予選の計算ではトラブルを起こさない（既定）。
- **セーフティーカー（#95、まだ貼っていない）**: `sim-session/src/lib.rs`、`incidents.rs`、`world.rs`、`sim-ffi`、`RaceHud`、`RaceAudio` を両方が変える。**同時には走らせない**。先に入ったほうに、あとのほうが合わせる（`incidents.rs` は種類を足すだけ）。トラブルでコースの上に止まった車は、セーフティーカーの側から見れば普通の「止まった車」。
- **時刻と天気（#97、まだ貼っていない）**: `RaceConditions` を使う。先に master に入っていれば、その気温でエンジンの冷え方を決める。入っていなければ、晴れ 25 ℃・雨 15 ℃ の決めた値。`race_setup.rs` の条件の所を同時に変えないよう、同時には走らせない。
- **ドライバーの能力（#105）**: 2027-01-01 に master に入った（`01e22f8c`、ABI 12）。このプロンプトはその上に作り、ABI は 13 にする。
- **ピットの作業員（#104、まだ貼っていない）**: パンクの予定外の停止も、作業員は記録の出来事から動くので、ぶつかるファイルは無い。
- **作戦（#94、master）**: パンクのピットは、今の作戦の停止とは別の「予定外の停止」として足す。作戦の判断は変えない。

## 段の一覧
- 準備: 作業フォルダ `build\wt-mechtrouble-YYYYMMDD` とブランチ `mech-trouble-YYYYMMDD` を origin/master から作り、ほかの作業を調べる（本体のフォルダは変えない）
- 第0段: 棚卸しと負荷の量（何も変えない）→ 止まる
- 第1段: Design Contract と ADR、独立した点検 → 止まる
- 第2段: 見積もりだけ（走りに効かせない）→ 止まる
- 第3段: 効き目とチームの対応 → 止まる
- 第4段: FFI と画面と音 → 止まる
- 第5段: 実況と字幕 → 止まる
- 第6段: まとめ → 止まる（製品で有効にするのは KJ が言ってから）

「止まらずに最後まで」と書き足したときは、どの段のあとも止まらない（報告は各段で書く）。

## 渡し方
1. KJPC で、使うコーディング用 AI を Racing のいつものフォルダ（`C:\AI\App_Dev\Racing`）で起動する。AI は自分で作業フォルダを作り、そこで作業する（本体のフォルダのブランチは切り替えない）。
2. 下の「プロンプト」の節の中身（```text から ``` の間）を、最初のメッセージとしてそのまま貼る。貼り付け用のファイル（MECH-TROUBLE-prompt.txt）は同じ中身。
3. 止まらずに進めたいときは、貼るときに「止まらずに最後まで」と書き足す。
4. 第4段と第5段は UE のビルドと音声の生成が要るので、GPU と UE が使える KJPC で行う。

## 渡す前に KJ が決めること（決めなければプロンプトの中の既定で進む）
プロンプトの「KJ が決めること」の 13 項目が既定。主なもの:
1. 種類は 3 つ（オーバーヒート、ギアボックス、パンク）。ブレーキの過熱と電気系は入れない。
2. オーバーヒート: 105 ℃ で注意、115 ℃ から出力を下げ 125 ℃ で 80%、130 ℃ のまま 20 秒でエンジンが壊れてリタイア。理由は前の接触（ラジエーター）、砂利・芝（詰まり）、前の車の後ろを長く走ること、気温。
3. ギアボックス: 傷み 0.6 で変速が遅く（+0.15 秒）、0.8 で 1 つのギアが入らず、1.0 で今のギアから動かない。理由はシフトダウンの回し過ぎ、全開シフト、浮いた駆動輪の着地、後ろの接触。
4. パンク: タイヤの近くの 40 kN 以上の接触、縁石・砂利で縦の力が 2.5 倍、摩耗の崖を超えて熱いまま 10 秒。大きい損傷は 5 秒、小さいものは 60〜120 秒で空気が抜ける。チームは次の入口でピットに呼び、4 本替えて戻す。最終周は呼ばない。
5. 車ごとのばらつきは seed から決めた ±8% だけ。レース中に乱数は引かない。
6. 強さは Off（既定）/ Real / Often。Real は晴れ 24 台 8 周で、目に見えるトラブルがおよそ 2 レースに 1 回、トラブルのリタイアが 5 レースに 1 回。Often は線が 0.6 倍で 1 レース 2〜3 回。
7. 今の Contact damage の行はそのまま。Mechanical trouble を入れたら、接触はラジエーター・ギア・タイヤの損傷として数える。
8. 予選ではトラブルを起こさない。
9. `-SimAppMechTrouble=off|real|often`、`RaceSetup.json` の `mech_trouble`、設定の行、表示だけ消す `-SimAppNoMechTroubleDisplay`。
10. 画面は順位表の印、パネル、湯気と煙、つぶれたタイヤ、カメラは最初とリタイアを 1 回ずつ。ギアは音で。
11. 実況は記録の出来事ごとに 1 回、1 レース 8 回まで。理由は内訳の一番が 50% 以上のときだけ言う。
12. トラブルの車の遅さにペナルティを出さない。
13. 製品で有効にするのは第6段のあと、KJ が言ってから。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）のレースに、メカニカルトラブル（エンジンのオーバーヒート、ギアボックスの不調、タイヤのパンク）を入れてください。KJ の言葉は「メカニカルトラブル：オーバーヒート、ギア不調、タイヤのパンクなど。発生には必ず負荷や損傷による理由を持たせる。」です。この KJPC で作業し、対象は今の origin/master です。

一番大事な決まり: **トラブルは、さいころで起こさない。** どのトラブルも、その車が受けた負荷（回転、熱、前の車の乱れた空気、シフト、縁石）か損傷（接触、コース外の砂利や芝）が積み重なって、決まった線を越えたときにだけ起こる。起きたトラブルには、何が何割効いたかの理由を記録に残す。同じ seed なら、同じ車に同じ時刻に同じトラブルが起こる（決定的）。

今のコードにあるもの（このプロンプトを書いたとき、origin/master 17703f31 で確かめた。準備で今の master と照らし合わせる）:
- 接触の損傷: World::set_contact_consequence（crates/sim-core/src/world.rs）。強い接触（100 kN 以上、接触点の近づく速さ 8 m/s 以上、24 kJ 以上）で、エンジンの最大の駆動トルクが 6〜12% 落ちたままになる（sim-vehicle の Vehicle::record_contact_power_loss、上限 0.12、powertrain の drive_scale）。ピットでは直らず、リタイアにはならない。docs/contact-consequence.md。レースの設定の行 Contact damage（UE の RaceSetup.h の Damage、既定 0。RaceSetup.json の contact_damage、FFI の contact_damage → RaceSession::configure_contact_consequence）。
- タイヤの温度と摩耗: 4 輪ごとの TyreThermalState（temp_c、wear、grip_factor。crates/sim-vehicle/src/consumable.rs、摩耗の崖 w_cliff と熱い時の摩耗 k_hot）。どのレースでも consumables は入っている。作戦（S/M/H、ピットでの交換）は master に入っている。
- 燃料: 燃料が 0 になるとエンジンのトルクが 0。
- 受け皿: リタイアの理由の番号（0 なし、1 Beached、2 ピット手続き、3 その他）。RaceSession::schedule_retire（「機械の故障のように」理由 3 でリタイアさせる、点検用）。コースの上で止まった車は hazard になり、ほかの車は docs/stopped-car-on-track.md の決まりで減速して避け、120 秒で撤去される。crates/sim-session/src/incidents.rs の IncidentLog（接触の出来事）、stewards.rs（ペナルティ）。World::set_pit_call（車をピットに呼ぶ）、World::set_pace_bias、sim-race の PaceMode（Push / Normal / Save）。保存と復元（docs/snapshot/README.md と各 checkpoint_schema.rs）。UE の実況 CastRetired、CastRetiredGravel、CastSlowCar、順位表の下のパネル（RaceHudCarPanel）、煙の仕組み（BrakeLockSmoke、CourseSmoke、GT3Effects）。
- 無いもの: エンジン（冷却水）の温度、冷え方（空気の流れ、前の車の乱れた空気、ラジエーターの傷み）、ギアボックスの傷み（powertrain にあるのは gear、shift_timer、諸元の shift_time_s とリミッターだけ）、タイヤの空気圧とパンク、ブレーキの温度、車ごとの信頼性。
- 壁: crates/sim-vehicle/** と crates/sim-driver/** は凍結クレート。sim-vehicle の ControlInput の説明は「ドライバーが出せるのはこの操作だけ」。ドライバー（sim-driver）はトラブルを知らないが、実際に変わった車の動きは見る（グリップの見積もりや速さで）。

## 進め方
これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。各段の終わりで報告を書いて止まり、KJ が「続けて」と言ったら次の段へ進みます。KJ が「止まらずに最後まで」と言ったら、各段の報告を書いたうえで止まらずに次の段へ進み、第6段の報告まで続けます（画面の画像や実況の文は各段の報告に並べ、KJ があとで見る）。そのときも、下の「止まる条件」に当たったら、そこで止まります。
- 準備: 作業フォルダとブランチを作り、走っているほかの作業を調べる（本体のフォルダは何も変えない）。
- 第0段: 棚卸しと、今のレースで車が受けている負荷の量を短い走行で測る（何も変えない）。
- 第1段: 設計（Design Contract と ADR）と独立した点検。
- 第2段: Rust の見積もりだけ。温度・傷み・損傷を計算して「起きるはずのトラブル」とその理由を記録するが、走りには一切効かせない（スイッチを入れてもダイジェストが変わらない）。
- 第3段: Rust の効き目とチームの対応（出力の制限、ギアの不調、パンク、ピットに呼ぶ、ペースを落とす、リタイア）。スイッチの後ろ。
- 第4段: FFI、レースの設定の行、画面（順位表の印、パネル、湯気、つぶれたタイヤ）、車の音、カメラ。
- 第5段: 実況と字幕。
- 第6段: まとめの確認（差分が触れたものだけ。フルレースの一括は、見込みの時間を書いて KJ の「はい」のあと）。製品の設定で有効にするのは KJ が言ってから。
push、PR、マージ、配布版の更新は KJ が言うまでしない。

## 検証の決まり（KJ の指示 2026-12-26、2026-12-28 改訂。CLAUDE.md の 9 節と AGENTS.md の中身。どの段もこれに従い、この文書のほかのどの行よりも優先する）
- 確かめるのは、変えた所だけ（KJ「変更していない部分については検証の必要はない」）。走らせる前に `git diff --stat origin/master...HEAD`（直している間は前に確かめたコミットからの差分）を見て、差分が触れたものの確認だけを選ぶ。変えていない部分（ほかの crate、UE、素材、音、画面、コース、車）は確かめ直さない。前に合格して入力が変わっていないものも走らせない。
- 1 回の確認の目安は数分（KJ「検証なんか数分で終わらない？」）。上限は 10 分（KJ が 2026-12-28 に決めた）。超えそうな確認（フルレース、`run_checks.py --level merge` の全部、`visual-all`、速さの測定、`accept-run.sh`、長い証明の組）は、走らせる前に止まり、何を・なぜ・見込みの時間（何分）を書いて KJ の「はい」を待つ。見込みが分からないときも聞く。
- Rust を変えたら、変えた crate の試験だけ（`cargo test --release -p <crate> -- <関わる試験の名前>`）。ほかの crate が使う公開の型・関数を変えたときだけ `run_checks.py --only rust-changed`。レースの結果が変わりうる所を変えたら、製品プリセットのダイジェスト 7 種を 1 回（`run_checks.py --only product-digests`。初回は時間を測って報告に書く）。`cargo test --release` の全部、fmt、clippy は KJPC で回さない。push すると GitHub の CI が回す（既知の失敗は tools/known-failing-tests.txt）。
- UE の C++ を変えたら、ビルドと `run_checks.py --level quick --changed`。画像は描き方を変えた画面だけ。
- 短い場面で確かめる: トラブルを見るために、レースを最後まで走らせない。docs/snapshot/README.md の保存と復元で、確かめたい場面（接触、縁石、前の車の後ろを長く走る所、すり減ったタイヤ）の少し前から走らせる。保存点と確認した区間を記録する。作ったトラブルの場面は fixture にして残す。
- ログを詳しく残す: 走らせた回は target\mechtrouble-YYYYMMDD\runs\<連番>_<名前>\ に、引数、コミット、CSV（車ごと・sim tick ごとの温度、傷み、損傷、理由の内訳）、ログを残し、runs\index.csv に 1 行足す。あとで一部を見たいときは、まずこのログを読む。走らせ直さない。
- 早めに止める: 測っている値が外れたら、その時点で打ち切る。直したあとは、直した所に関わる確認だけを走らせ直す。同じ失敗が 2 回続いたらやり方を変え、さらに 2 回失敗したら止まって報告する。
- ゲートの基準は緩めない。スイッチが切れている間、製品プリセットのダイジェスト 7 種と SIMAPP のダイジェスト（S1〜S4）が 1 ビットも変わらないこと。第2段はスイッチを入れても変わらないこと。この 2 つは省かない。
- 報告に、走らせた確認とそれぞれの時間、走らせなかった確認と理由（「変えていない」「上限を超えるので KJ 待ち」）を書く。

## KJ が決めること（既定値。KJ が書き換えていなければこのとおりに進める）
1. 種類: KJ が挙げた 3 つ。エンジンのオーバーヒート、ギアボックスの不調、タイヤのパンク。ブレーキの過熱と電気系は入れない（凍結のドライバーがブレーキの弱りに合わせられず、不自然な事故になるため）。
2. オーバーヒートの理由と進み方:
   - 冷却水の温度を 1 つの数で持つ。上がる分はエンジンの出している力（スロットル × その回転のトルク × 回転）、下がる分は空気の流れ（速さ）× ラジエーターの健康 ×（1 − 前の車の乱れた空気の強さ。今ある AeroWake を使う）、外の気温（晴れ 25 ℃、雨 15 ℃。時刻と天気の作業（PR #97）が気温を持って master に入っていれば、それを読む）。
   - ラジエーターの健康を下げるのは、車の前の 4 分の 1 に当たった強い接触と、コース外の砂利・芝を速い速さで走った時間（詰まり）。
   - 段階: 105 ℃ で注意（効き目なし、記録と表示だけ）。115 ℃ から出力を下げ始め、125 ℃ で 80% まで。130 ℃ を超えたまま 20 秒でエンジンが壊れ、リタイア。
   - 目安: 傷みの無いラジエーターで、前の車の後ろを長く走らなければ、どのクラスも 100 ℃ を超えない（第2段で全クラス・晴れと雨の短い走行で確かめる）。つまり、損傷か、長いあいだの乱れた空気が無いと起こらない。
3. ギアボックスの不調の理由と進み方:
   - 傷みの数（0〜1）を積み上げる。増やすのは、シフトダウンで回転がリミッターを超えたとき（超えた量に比例）、全開のままのシフト、駆動輪が浮いて空転してから縁石や路面に着いたときの衝撃、車の後ろの 4 分の 1 に当たった強い接触。
   - 段階: 0.6 でシフトが遅くなる（変速の間 +0.15 秒、入力を保持して表す）。0.8 で一番よく使っているギアが 1 つ入らなくなる（そのギアの要求を隣のギアにする）。1.0 で今のギアから動かなくなる。動かないまま 15 m/s 未満が 30 秒続いたらリタイア。
4. パンクの理由と進み方:
   - タイヤごとに損傷を持つ。増やすのは、接触点がそのタイヤの近く（タイヤの中心から 0.6 m 以内）で 40 kN 以上の接触、縁石や砂利の上でそのタイヤの縦の力が止まっている時の 2.5 倍を超えた衝撃、摩耗が崖（w_cliff）を超え温度が最適 + 25 ℃ を 10 秒超えたこと（破裂）。
   - 損傷が線を越えたら、空気が抜ける。損傷が大きいとき（接触、破裂）は 5 秒、小さいとき（縁石、摩耗）は 60〜120 秒で抜ける（大きさで決まる値）。抜けたタイヤは、グリップ 50%、転がり抵抗 3 倍、車高が 3 cm 下がる。
   - チームは次のピットの入口で車を呼び（World::set_pit_call）、それまでペースを落とさせる（PaceMode::Save か set_pace_bias）。ピットでは 4 本とも同じコンパウンドの新しいタイヤに替えて戻す。最終周に入っていたら呼ばずにそのまま走らせる。
5. 車ごとのばらつき: 線（温度の上限、傷みの上限、パンクの損傷の上限）は、車ごとにスタート前に seed から決めた倍率（±8%）を掛ける。レースの間に乱数は引かない。倍率はレースの初めに記録する。
6. 強さの設定: 「Mechanical trouble」の 3 段。Off（既定）、Real、Often。Real は、晴れの 24 台・8 周のレースで、目に見えるトラブル（出力の低下、ギア、パンク）がおよそ 2 レースに 1 回、トラブルでのリタイアが 5 レースに 1 回くらい（多くは接触とコース外から起こる）。Often は線を 0.6 倍にして、1 レースに 2〜3 回。合わせるために乱数を足さない。少なすぎ・多すぎのときは、どの線を変えるかを書いて KJ に聞く。
7. 今の Contact damage の行: 今のまま残す（強い接触で出力 6〜12% 減）。Mechanical trouble を入れたときは、Contact damage の行が切れていても、接触は上の損傷（ラジエーター、ギア、タイヤ）として数える。
8. 予選: 予選の計算（qualifying.rs）ではトラブルを起こさない。
9. 起動オプションと設定: `-SimAppMechTrouble=off|real|often`、RaceSetup.json の mech_trouble、レースの設定の行（Contact damage の下）。表示だけを消す `-SimAppNoMechTroubleDisplay`（走りは変わらない）。製品プリセットは off のまま。CLI の指定はその回だけで、保存しない。
10. 画面: 順位表のその車に小さな印（温度、ギア、タイヤのどれか。リタイアは今の DNF の表示に理由 MECH を足す）。パネルに、注目している車の冷却水の温度、ギアボックスの状態、4 本のタイヤの空気。オーバーヒートの出力低下からは車の前から白い湯気、エンジンが壊れたら白い煙。パンクしたタイヤは記録の車高どおり低く、少しつぶれた形に。ギアの不調は見た目ではなく音（変速の間が長い、入らないギアで回転が上がる）。カメラは、各トラブルの最初とリタイアを 1 回ずつ映す（今のディレクターの出来事の扱いに足す）。
11. 実況: 記録にその出来事があるときだけ、1 つのトラブルの段階ごとに 1 回、1 レースで多くて 8 回（「X が出力を落としています、温度のようです」「X は右後ろのパンク、ピットに向かいます」「X はギアが入らないようです」「X はエンジンのトラブルでリタイア」）。理由（「さっきの接触のあと」「前の車の後ろを長く走って」）は、記録の理由の内訳で一番大きいものが 50% 以上のときだけ言う。英語の声と日本語の字幕は今の仕組み（render_race_speech.py の BANNED の点検も通す）。
12. ペナルティ: トラブルが記録された車が遅いことには、ペナルティを出さない。その車にぶつかった車は今の決まりどおり。
13. 製品で有効にする時期: 第6段のあと、KJ が言ったとき。それまでは製品のプリセットで off のまま master に入れてよい（ダイジェストは変わらない）。

## 絶対にしないこと（KJ が言うまで）
- 乱数でトラブルを起こすこと（1 tick ごと、1 周ごと、1 レースごとのさいころ）。理由の無いトラブル。
- crates/sim-vehicle/** と crates/sim-driver/** の変更（止まる条件を見る）。車の諸元（assets/vehicles/*.spec.json）、コースと走行ライン、当たり判定の箱、今の接触の判定の値と Contact damage の決まりの変更。
- FFI の今ある関数と構造体の形の変更（足すだけ）。
- 製品プリセットでスイッチを入れること。push、PR、マージ、配布版の更新。
- 準備で見つけた「ほかの走っている作業が変えているファイル」の変更（止まる条件を見る）。

## 止まる条件（止まって KJ に報告し、返事を待つ）
- 凍結クレート（sim-vehicle、sim-driver）を変えないと形にならない。パンクは、まず sim-core の中で路面の問い合わせ（GroundProbe）をその車のタイヤの所だけ包む形（グリップと転がり抵抗と接地点を変える）で試し、それで第3段の合格の基準を満たせないときに限り、sim-vehicle に 1 つの値（タイヤごとの空気の状態）を足す案を、変える行と影響と点検の結果を書いて KJ の「はい」を待つ。
- 自分の変更で、スイッチが切れている間の製品プリセットのダイジェストか SIMAPP のダイジェストが 1 つでも変わった。第2段でスイッチを入れて変わった。すぐ戻し、原因を記録してから止まる。
- 第1段の独立した点検が REJECTED で、承認された範囲の中で作り直せない。
- 第0段の測定で、Real の線のままでは傷みの無い車でもトラブルが起きる（理由の無いトラブルになる）のに、線を上げると損傷があっても起きない。案を 2 つ書いて止まる。
- 第3段で、トラブルの車をよけるために、ほかの車の接触かスピンが同じ短い場面の第2段（効き目なし）より増える。
- 測っている値が外れて、2 回直しても合わない（上の早めに止める）。
- 10 分を超える確認が要る。何を・なぜ・見込みの時間を書いて止まる。
- 準備で見つけた、ほかの作業が変えているファイルを、その段で変える必要がある。

## 準備（本体のフォルダは何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel`、`git remote -v` に github.com/oh12kj-dot/Racing）。CLAUDE.md の冒頭どおり `py -I tools/clean_workspaces.py check` を実行する。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧とブランチ名を報告する。
3. 次を記録する（最後に変わっていないことを確かめる）: 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`、`git fetch origin` のあとの `git rev-list --left-right --count master...origin/master`（差があれば一覧にする。直さない）、`dist\RaceSpectator\SOURCE_COMMIT.txt`、デスクトップのショートカットの TargetPath と Arguments（読むだけ。Save しない）、`py -I tools/worktree/content_lock.py status`。
4. 走っているほかの作業を調べる。`git branch -a --no-merged origin/master` と `git worktree list` で、まだ master に入っていないブランチと作業ツリーを並べ、それぞれが origin/master から変えているファイルのうち、このプロンプトが変えるファイル（下の「触るファイル」）に入るものを一覧にする（`git diff --name-only origin/master...<ブランチ>`）。作業ツリーのコミットしていない変更も `git -C <作業ツリー> status --porcelain` で見る（読むだけ）。特に、コースの地面（course-ground-*、PR #102）、ドライバー（driver-*、PR #99）、予選（qualifying-*、PR #103）、セーフティーカー（safety-car-*、PR #95）、時刻と天気（weather-time-*、PR #97）、ピットの作業員（pitcrew-* / pit-crew-*、PR #104）、ドライバーの能力（abilities-*、PR #105）。いま UE のビルドやゲームやレースの計算が動いているかも見る（読むだけ。止めない）。結果は docs/mech-trouble/YYYY-MM-DD/00-inventory.md の最初の節に書く。
5. 作業フォルダとブランチを作る。本体のフォルダのブランチは切り替えない。
   - `powershell -ExecutionPolicy Bypass -File tools\worktree\new_worktree.ps1 -Name mechtrouble -Branch mech-trouble-YYYYMMDD`（YYYYMMDD は今日。同じ名前があれば -2 などを付ける）。docs/worktrees.md の手順どおり、作業フォルダに移って `.session-env.ps1` を読み込む。
   - 続けて `git fetch origin mech-trouble-prompt-2026-12-29` と `git checkout origin/mech-trouble-prompt-2026-12-29 -- docs/mech-trouble/` で、このプロンプトを作業ブランチに取り込み、最初のコミットにする。
   - 以後の作業はこの作業フォルダで行う。`git rev-parse HEAD` を「基準のコミット」として記録する。
   - tools/clean_workspaces.py が消す対象にならないよう、build\.keep-workspaces.json の書き方（docs/retention.md）に合わせて印を付ける（既存の印は消さない）。
6. 結果の置き場所: target\mechtrouble-YYYYMMDD\（git の外。ログ、CSV、画像）。文書と、KJ に見せる画像の縮小版（1 枚 300 KB 以下）だけを docs\mech-trouble\YYYY-MM-DD\ に置き、作業ブランチにコミットする。

## 触るファイル
- 変える: crates/sim-core/src/（新しく mechanical.rs に温度・傷み・損傷の計算。world.rs には、ドライバーの出した操作が車に届く前に車の機械の限界（スロットルの上限、ギアの置き換え、変速の保持）を掛ける所と、パンクの車だけ路面の問い合わせを包む所。どちらもスイッチの後ろで、切れていれば今と同じ道を通る）、crates/sim-session/src/（新しく mech_trouble.rs にチームの対応と記録、lib.rs と race_setup.rs の配線、incidents.rs に出来事の種類を足す（今ある種類と順番は変えない）、checkpoint の schema に新しい状態）、examples/（短い場面の道具）、crates/sim-ffi/src/lib.rs と include/sim_ffi.h（関数を足し、ABI を 1 つ上げる）、UE の SimWorker.*、SimRecording.*、RaceSetup.*、RaceSetupDesk.*、RaceHud.*、RaceHudCarPanel.*、新しく RaceMechTrouble.*（湯気、煙、つぶれたタイヤ）、RaceDirector*、RaceAudio*、SimAppOptionTable.inl、tools/ue_build/render_race_speech.py、docs/simapp-options.md、DECISIONS.md（ADR 1 つ）、docs/mech-trouble/、試験。
- 触らない: crates/sim-vehicle/**、crates/sim-driver/**、assets/vehicles/、コース、qualifying.rs の中身、今の接触の判定（contact.rs の値）。

## 最初に読むもの
1. CLAUDE.md（2 節の設計の権限、5 節の不変条件、9 節の検証の進め方、10 節の観戦アプリの作り方）、AGENTS.md、HANDOFF.md、ARCHITECTURE.md、DECISIONS.md、docs/worktrees.md、docs/snapshot/README.md、docs/simapp-options.md。
2. 今の損傷と消耗: docs/contact-consequence.md、crates/sim-core/src/contact.rs、world.rs の set_contact_consequence と step の接触の所、crates/sim-core/tests/contact_consequence.rs、crates/sim-vehicle/src/vehicle.rs（record_contact_power_loss、drive_scale）、powertrain.rs（gear、shift_timer、リミッター、drive_scale）、consumable.rs、docs/phase-6-tyres-fuel.md、docs/strategy/。
3. 受け皿: crates/sim-session/src/lib.rs（update_track_hazards、schedule_retire、configure_contact_consequence、Pb2Config）、incidents.rs、stewards.rs、team_pit.rs、team_strategy_v2.rs、crates/sim-race/src/state.rs（retire）と pit.rs と strategy.rs、docs/stopped-car-on-track.md、docs/penalty/、docs/race-setup/、docs/qualifying/。
4. 路面: crates/sim-core/src/ground.rs（GroundProbe の実装、表面の種類）、crates/sim-vehicle/src/ground.rs（GroundHit の grip、rolling_resistance）。
5. 画面と音: ue/Source/RaceSpectator/ の SimWorker.*、SimRecording.h（FSimFrame）、RaceHud.*、RaceHudCarPanel.*、RaceIncidentLog.*、RaceAudioSpeechEvents.cpp（CastRetired、CastSlowCar）、BrakeLockSmoke.*、CourseSmoke.*、GT3Effects.*、RaceSetup.*、RaceSetupDesk.*、docs/commentary/、docs/sound/。

## 読む場所（2027-01-01 に origin/master `01e22f8c`（能力 #105 が入ったあと）で確かめた。行は目安。ずれていたら関数や型の名前で探す。ここに無い所を広く探す前に、まずここを読む）
- 機械の限界を操作に掛ける所: `crates/sim-core/src/world.rs` 2111 行 `World::step` → 2115 行 `step_observed`。各車の `inputs[i]` を取り、`TrackGround` を作って `entry.vehicle.step_with_constraint(&input, &ground, …)` に渡すのは 2305〜2312 行（並列の道）と 2325〜2335 行（順番の道）。スロットルの上限とギアの置き換えはこの `input` を渡す直前、パンクの路面の包みはこの `ground` の所（2 つの道の両方）。
- 接触の損傷: `world.rs` 648 行 `set_contact_consequence`、323 行の項目、`step_observed` の 2161〜2185 行（`record_contact_power_loss` を呼ぶ）。`crates/sim-vehicle/src/vehicle.rs` 416 行 `record_contact_power_loss`、645〜662 行 `drive_scale`（読むだけ）。`crates/sim-core/tests/contact_consequence.rs`。
- 車の中の量（読むだけ。sim-vehicle は変えない）: `crates/sim-vehicle/src/powertrain.rs` 54 行 `gear`、56 行 `shift_timer`、58 行 `limiter_active`、185 行 `limiter_rpm`、146 行と 207 行 `drive_scale`。タイヤは `crates/sim-vehicle/src/state.rs` 92 行 `TyreThermalState`、`consumable.rs` 24 行 `TyreCompoundParams`（52 行 `k_hot_per_c`、56 行 `w_cliff`、100 行 崖、123 行 摩耗の式）。前の車の乱れた空気は `world.rs` 317 行 `last_aero_wakes` と 1820 行 `aero_wake`。
- 路面: `crates/sim-vehicle/src/ground.rs` 18 行 `GroundHit`、32 行 `trait GroundProbe`。`crates/sim-core/src/ground.rs` 65 行 `impl GroundProbe for TrackGround`。
- 受け皿: `crates/sim-session/src/lib.rs` 1070 行 `Pb2Config`、2341 行 `schedule_retire`、3169 行 `update_track_hazards`、3260 行 `configure_contact_consequence`、227〜233 行 `dnf_reason` の番号（`DNF_NONE`〜`DNF_OTHER`）。`world.rs` 1061 行 `set_pit_call`、1069 行 `set_pace_bias`。`crates/sim-race/src/state.rs` 196 行 `retire`。出来事は `crates/sim-session/src/incidents.rs` 105 行 `IncidentLog`（119 行 `new`、200 行 `observe_with_vehicles`）、ほかに `incident_events.rs`、`incidents_checkpoint.rs`。罰則は `stewards.rs` 784 行 `evaluate`。
- 保存と復元: `crates/sim-session/src/checkpoint.rs`、`checkpoint/inputs.rs`（7 行 `ResumeInputs`）、`checkpoint_schema.rs`、`*_checkpoint.rs` の先例（`incidents_checkpoint.rs`、`stewards_checkpoint.rs`）。
- 量を測る道具: `crates/sim-session/examples/drive_review.rs`（CSV の見出し 213 行と 226 行）、`examples/snapshot.rs`。
- FFI と構成: `crates/sim-ffi/src/lib.rs` 778 行 `SIM_FFI_ABI_VERSION`（能力が 12 にした。このプロンプトは 13 にする）、`contact_damage` の受け渡しは 2078 行の項目と 2556 行 `create_from_setup`（2613 行）。UE の行は `ue/Source/RaceSpectator/RaceSetup.h` 30 行 `Damage`、`RaceSetupTable.inl` 51〜56 行（RULES。Contact damage の下に能力の行 Driver Abilities がある）。
- 画面と音（`ue/Source/RaceSpectator/`）: `SimRecording.h` 42 行 `FSimFrame`。`RaceAudioSpeechEvents.cpp` 344 行 `DispatchIncidents`（`CastRetired`、`CastRetiredGravel`、`CastSlowCar` は 419〜421 行）。パネルは `RaceHudCarPanel.*`（と `RaceCarPanel.*`）、出来事の表示は `RaceIncidentLog.*`、煙は `BrakeLockSmoke.*`、`CourseSmoke.*`、`GT3Effects.*`。

## 役割の読み替え（CLAUDE.md の Opus・Sonnet）
CLAUDE.md の役割の名前は、使っている AI に読み替える。点検を別のセッションや別のモデルに頼めない道具なら、自分で点検の項目表を作って 1 項目ずつ確かめ、そのことを報告に書く。

## 第0段: 棚卸しと、負荷の量（何も変えない）
1. 上の「今のコードにあるもの」を今の master と照らし合わせ、違いがあれば表にする。
2. 理由になる量が、今の記録（drive_review の CSV、IncidentLog、consumables、AeroWake）から読めるかを 1 つずつ表にする: スロットル、回転、速さ、前の車の乱れた空気、シフトの前後の回転、全開シフト、駆動輪の空転と着地、接触の力と接触点（車のどの 4 分の 1、どのタイヤの近く）、縁石・砂利・芝の上のタイヤの縦の力、タイヤの温度と摩耗。読めないものは、第2段で記録に足す、と書く。
3. 短い走行で量を測る: GT3・Road・Formula の晴れと、GT3 の雨で、24 台を 2 周ずつ（1 回の確認が 10 分を超えるなら、台数か周回を減らすか、保存点から始める）。車ごとに、上の量の 1 周あたりの値と、接触と縁石の衝撃の回数と大きさを CSV にする。
4. その値から、既定の線（Real と Often）で、8 周と 15 周のレースに、どの車にいつごろ何が起きそうかを見積もる（周回に比例する量は掛け算、接触は回数の割合）。傷みの無い車で起きてしまう線が無いかを確かめる。
5. 結果を docs/mech-trouble/YYYY-MM-DD/00-inventory.md に書く。→ 報告して止まる（「止まらずに最後まで」なら続ける）。

## 第1段: 設計と独立した点検
1. docs/mech-trouble/DESIGN-CONTRACT.md に決める: 3 つのトラブルの式と値（上の既定、第0段の数で直した所はその理由）、状態の置き場所（sim-core の mechanical.rs と sim-session の mech_trouble.rs の分け方）、計算の順番（決定性のため、車の番号の順、接触の計算のあと）、スイッチ（Pb2Config の mech_trouble、切れていれば今と同じ道）、機械の限界を操作に掛ける所が「ドライバーが出せるのは操作だけ」の決まりとどう両立するか（ドライバーの出力は変えず、車の機械が受け付ける範囲だけを狭める、と書く）、パンクの路面の包み方、保存と復元に入れる状態、FFI に足す関数と ABI、記録の理由の内訳の形、画面と音と実況の出来事、合格の基準（下）。
2. DECISIONS.md に ADR を 1 つ足す。
3. 独立した点検を受ける（world.rs の物理の入口と、シミュレーションの正しさと決定性に触れるので、CLAUDE.md 2 節どおり必須）。結果は APPROVED / APPROVED WITH NOTES / REJECTED。
4. 合格の基準（契約に数で書く）:
   - スイッチ off: 製品プリセットのダイジェスト 7 種と S1〜S4 が今と同じ。
   - 第2段（見積もりだけ）: スイッチを入れても同じ。
   - 傷みの無い車（接触なし、コース外なし）で、前の車の後ろを長く走らない走行では、どのクラスも晴れ・雨ともトラブルなし。
   - 各トラブルの fixture（前の接触のあとのオーバーヒート、後ろの接触とシフトダウンの回し過ぎのあとのギア、タイヤの近くの接触・縁石・すり減ったタイヤのパンク）で、決めた段階が決めた順に起き、理由の内訳の一番が仕掛けた原因になる。
   - 同じ seed で 2 回走らせて、トラブルの時刻と内容がビット一致。保存点から再開しても同じ。
   - パンクした車がピットに入って新しいタイヤで戻る。最終周は呼ばない。
   - トラブルの車のまわりで、ほかの車の接触とスピンが第2段の同じ場面より増えない。
5. → 報告して止まる。

## 第2段: 見積もりだけ（走りには効かせない）
1. crates/sim-core/src/mechanical.rs に、温度・傷み・損傷・空気の計算と、車ごとの倍率（seed から）を置く。第0段で読めなかった量を記録に足す（World の外に返すだけで、World の計算には書き戻さない）。
2. crates/sim-session/src/mech_trouble.rs に、「起きるはずのトラブル」と理由の内訳の記録（tick、車、種類、段階、理由ごとの割合）と、incidents.rs の出来事の種類（足すだけ）。保存と復元の schema に入れる。
3. 確かめる: 変えた crate の試験と新しい試験、スイッチ off と on のダイジェスト 7 種を 1 回ずつ、短い場面（各 fixture と、第0段の 2 周の走行のうち 1 クラス）。見積もった頻度を第0段の表と並べる。
4. → 報告して止まる。

## 第3段: 効き目とチームの対応
1. world.rs: スイッチの後ろで、ドライバーの出した操作が車に届く前に、車の機械の限界を掛ける（オーバーヒートのスロットルの上限、ギアの置き換えと変速の保持、壊れたときのスロットル 0）。パンクの車だけ、路面の問い合わせを包む。override の車（今ある仕組み）にも同じ限界を掛ける。
2. mech_trouble.rs: チームの対応（パンクでピットに呼ぶ、出力低下とパンクでペースを落とす、壊れたらリタイア。理由の番号を 1 つ足して「機械」にする（今の 0〜3 は変えない））。ペナルティの「遅い車」の扱いから外す。
3. 確かめる: 変えた crate の試験、スイッチ off のダイジェスト 7 種、各 fixture と、保存点から始めた短い場面（パンクからピット、オーバーヒートからリタイア、ギアの不調で走り続ける）。合格の基準の表を埋める。
4. → 報告して止まる。

## 第4段: FFI と画面と音
1. sim-ffi: 車ごとのトラブルの状態と理由を返す関数を足す（今ある関数と構造体は変えない）。ABI を 1 つ上げ、ヘッダーを生成し直す。レースの設定（RaceSetup.json の mech_trouble、行、起動オプション）。
2. UE: SimRecording にフレームごとの状態、RaceHud の印、RaceHudCarPanel の表示、新しい RaceMechTrouble（湯気、煙、つぶれたタイヤ）、車の音（変速、出力低下）、ディレクターの出来事。早送りと巻き戻しで見た目が同じこと。
3. 確かめる: UE のビルドと `run_checks.py --level quick --changed`、描き方を変えた画面だけの画像（トラブルの場面の保存点から）。
4. → 報告して止まる（画像の縮小版を並べる）。

## 第5段: 実況と字幕
1. 上の既定 11 の文の表（英語と日本語の字幕）、出来事と理由の結び付け、1 レース 8 回の上限。音声の生成と点検（render_race_speech.py、check_voice_semantics.py）。
2. 確かめる: 文の表の点検、トラブルの場面の短い再生で、言うべき時に 1 回だけ言うこと。
3. → 報告して止まる。

## 第6段: まとめ
1. `git diff --stat` の基準のコミットからの差分で、触れた確認だけを `run_checks.py --level merge --changed` で回す（10 分を超えるなら、見込みの時間を書いて KJ の「はい」のあと）。
2. 頻度の確認（Real と Often、晴れと雨、24 台 8 周を数レース）はフルレースの一括になるので、見込みの時間を書いて KJ の「はい」のあと。
3. docs/mech-trouble/README.md に、使い方、起動オプション、値の表（KJ が変えたい値を言えるよう 1 か所に）、残った弱いところ。
4. → 報告して止まる。製品の既定を入れるのは KJ が言ってから。

## 報告の形（どの段も）
- 最初の 1 文に、その段で分かったことと KJ にしてほしいこと。
- 合格の基準の表、走らせた確認と時間、走らせなかった確認と理由。
- 準備で記録したもの（ブランチ、master、ショートカット）が変わっていないこと。
- 最後に HANDOFF.md の書き方で、次のセッションが続けられるよう、作業フォルダ、ブランチ、基準のコミット、次の段、止まっている理由を書く。
```
