# タイヤと燃料の作戦がレースに効くようにするプロンプト（ピットの周、タイヤの選び分け、攻めと温存で順位が動く）

2026-12-26 作成。KJ の依頼「2,3,4のプロンプトを作成して」のうち、提案 4「タイヤと燃料の作戦: タイヤが減って遅くなり、何周目にピットに入るかで順位が変わる形」を受けて書いた。2（セーフティカーと黄旗）と 3（接触の判定とペナルティ）は別のプロンプトにする。Claude Code、Codex、そのほかのコーディング用 AI のどれに貼っても同じように動く共通版（ツールごとの版は作らない）。このプロンプト自体はまだ実行していない。

## これは何か
タイヤの温度・摩耗・グリップ、燃料、ピット、作戦係（アンダーカット、攻め・温存）は、もう Racing に入っている。ただし設計は約 39 周・60 分のレースを前提にしていて、製品のレースは 5 周（ピットなし）と 8 周（3〜5 周目に 1 回の義務ストップ）しかない。しかも、

- タイヤは全車同じ 1 種類（Formula も GT と同じタイヤ）で、ピットでも同じタイヤの新品に替えるだけ。
- 攻め・温存とアンダーカットを決める作戦係（`StrategyAi`）は、製品の 8 周では動いていない（8 周の入る周は別の `TeamPit` が決める）。
- 燃料は全車 70 kg（60 分向け）で始まり、短いレースでは燃料の作戦が無い。

そのため、作戦で順位が動く場面は少ないと見込まれる（測った値ではない）。このプロンプトは、KJPC の AI に次を作らせる。

1. 今の作戦が 8 周で本当にどれだけ順位を動かしているかを測る（何も変えない）。→ 止まる
2. 設計: タイヤ 3 種（GT と Formula に別々）、15 周のレース、「2 種類のタイヤを使う」決まり、チームの作戦係の選び方、攻め・温存、燃料の量、見せ方、合格の基準。独立した点検を受ける。→ 止まる
3. レースの計算の側を、スイッチの後ろに作る（切れている間は製品プリセットのダイジェスト 7 種が 1 ビットも変わらない）。ピットで別のタイヤに替えるには凍結クレート `sim-vehicle` に 1 項目足す必要があり、その前で止まって KJ の「はい」を待つ。短い場面で測る。→ 止まる
4. 画面: スタートメニューの 15 周、順位表のタイヤの印（S・M・H）とピットの回数、ピットの窓、ピットの前後の比較、見ている車のパネル。→ 止まる
5. 実況と場内アナウンス: 作戦の出来事が記録にあるときだけ話す。→ 止まる
6. 全体の確認を 1 回。製品で有効にするのは KJ が言ってから。→ 止まる

push、PR、マージ、配布版の更新は KJ が言うまでしない。

## 走っている作業との関係と、貼る時期
- **走行ロジック（PR #87 のプロンプト、KJPC で作業中）**: `crates/sim-session/src/lib.rs`、`crates/sim-core/src/world.rs`、`crates/sim-driver/` を変える。この作業も `lib.rs`（ピットと作戦の配線）と `world.rs`（車ごとのタイヤ）を変えるので、**走行の作業が master に入ってから貼る**。早く貼った場合は、AI が準備で気づき、第0段と第1段（読むだけと文書だけ）まで進めて止まって聞く。
- **最適化（PR #88、KJPC で作業中）**: UE のコード（GameMode の分割など）と作業フォルダの仕組みを整える。第3段・第4段はその後。速さを測っている最中に UE やレースを回さない。
- **車の音（PR #85、KJPC で作業中）**: `RaceAudio.*` を変える。第4段（実況）は音の作業が master に入ってから。
- **順位表の下のパネルの作り直し（PR #92）**: 4 輪のタイヤの温度・摩耗を読む FFI（`sim_race_tyres`）と、見ている車のパネルを作る。この作業の第3段は、それが master に入っていればそれを使い、二重に作らない。**パネルの作業のあとに第3段**がよい。
- **途中から再開する仕組み（PR #91）**: master に入っていれば、ピットの窓の 1 周前から再開して測れるので、フルレースが減る。この作業の Rust の段より先に入れるのがおすすめ（同じ `sim-session` を変えるので、同時には走らせない）。
- **ドライバーの個性（PR #93）**: `sim-session/src/lib.rs` の能力値の所を変える。タイヤの達人の型は `tyre_management` を使う。この作業は `tyre_management` を作戦の判断に使わない（二重に効かせない）。同時に Rust の段を走らせない。
- **セーフティカーと黄旗、接触のペナルティ（同じ日に書いている別のプロンプト）**: どちらも `sim-session`・`sim-race` のピットとレースの状態に触る。**どれか 1 つずつ順に**走らせる。セーフティカーの作業が先に master に入っていれば、この作業は「セーフティカーの間のピットは安い」を作戦係に入れる。入っていなければ、入り口だけ用意する。ペナルティはこの作業では作らない。
- **F1（PR #71）**: 車の見た目だけなので、ぶつからない。Formula の新しいタイヤの数字は、F1 の作業で車が変わっても測り直せる手順にしておく。
- おすすめの順: 走行 → 最適化 → （途中から再開）→ 順位表の下のパネル → このプロンプト → 個性・セーフティカー・ペナルティのどれかと順に。車の音が master に入るまで第4段は待つ。

## このプロンプトが触るファイル
- 変える: `assets/tyres/`（新しいファイル: GT のソフト・ハード、Formula の 3 種。今の 3 ファイルは変えない）、`crates/sim-core/src/consumables.rs`（新しいコンパウンドの読み込み）、`crates/sim-core/src/world.rs`（車ごとの初期のタイヤを渡す小さな道。渡さなければ今と同じ）、`crates/sim-vehicle/src/consumable.rs`・`vehicle.rs`（ピットで付けるタイヤの 1 項目。KJ の「はい」のあとだけ）、`crates/sim-race/src/pit.rs`・`strategy.rs`（窓と決まり、攻め・温存）、`crates/sim-session/src/lib.rs`・`team_pit.rs`（スイッチ、15 周、作戦係、燃料の量）、`crates/sim-ffi/src/lib.rs`・`include/sim_ffi.h`（新しい関数だけ。今の関数と構造体の形は変えない）、UE の `RaceStartMenu.cpp`、`SimWorker.*`、`SimRecording.*`、`RaceHud.cpp`、`PitComparison.cpp`、`RaceDirectorV1.cpp`、`VenueScreens.cpp`（順位表の印）、`RaceAudio.*`・`RaceVenuePA.cpp`・`CommentaryMemory.h`（第4段）、`tools/ue_build/`（文の表、音声）、`docs/simapp-options.md`、`DECISIONS.md`（ADR）、`docs/strategy/`、試験。
- 触らない: `crates/sim-driver/**`、今ある 3 つのタイヤのファイルの数字、車の諸元、コース、走行ライン、ぶつかりの箱、タイヤの物理の式、シリーズの点数、配布版とデスクトップのショートカット。

## 段の一覧
- 準備: 作業フォルダ `build\wt-strategy-YYYYMMDD` とブランチ `strategy-YYYYMMDD` を origin/master から作り、ほかの作業を調べる（本体のフォルダは変えない）
- 第0段: 棚卸しと、今の効き方の測定（何も変えない） → **止まる**
- 第1段: Design Contract、独立した点検 → **止まる**
- 第2段: レースの計算の側（`sim-vehicle` を変える前にも **止まる**） → **止まる**
- 第3段: 画面 → **止まる**
- 第4段: 実況と場内アナウンス → **止まる**
- 第5段: 全体の確認 1 回 → **止まる**（製品で有効にするのは KJ が言ってから）

## 渡し方
1. KJPC で、使うコーディング用 AI を Racing の作業フォルダ（いつものもの、`C:\AI\App_Dev\Racing`）で起動する。AI は自分で作業フォルダ `build\wt-strategy-YYYYMMDD` を作り、そこで作業する（本体のフォルダのブランチは切り替えない）。
2. 下の「プロンプト」の節の中身（```text から ``` の間）を、最初のメッセージとしてそのまま貼る。貼り付け用のファイル（STRATEGY-prompt.txt）は同じ中身。
3. 各段のあとで止まって報告するので、読んで「続けて」と答える。止まらずに進めたいときは、貼るときに「止まらずに最後まで」と書き足す（`sim-vehicle` の変更の前と、ほかの作業とぶつかる所では、それでも止まる）。
4. 第3段・第4段と第5段は UE のビルドと音声の生成が要るので、GPU と UE が使える KJPC で行う。

## 渡す前に KJ が決めること
プロンプトの中の「KJ が決めること」の 18 項目が既定値。決めなければそのとおりに進む。とくに決めておくとよいもの:
1. **新しいレースの長さ**: 既定は 15 周だけ足す（約 23 分の見込み、ピット 1 回が義務、窓は 5〜10 周目）。25 周なども欲しければ書き換える。
2. **タイヤの種類**: 既定は GT と Formula にソフト・ミディアム・ハード。今のタイヤをミディアムとして中身を変えない。Road Sport と雨は 1 種類のまま。
3. **タイヤの差の大きさ**: 既定は新品でソフトがミディアムより 0.5 秒速く、ハードが 0.4 秒遅い。どれか 1 つが常に正解にならないこと。
4. **決まり**: 既定は 15 周で「2 種類のタイヤを使う」が義務、8 周は替えてもよい、5 周はスタートのタイヤを選ぶだけ。
5. **`sim-vehicle`（凍結クレート）に 1 項目足すこと**: ピットで別のタイヤに替えるのに要る。既定は「第2段でその前に止まって聞く」。断ると、ピットでは同じタイヤの新品に替え、15 周の「2 種類」の決まりは外れる。
6. **燃料**: 既定はスタートの燃料を周回数に合わせる（周回 × 1 周の消費 + 2 周分）。燃料を節約する走り方は作らない。
7. **見せ方**: 既定は順位表にタイヤの印（S 赤・M 黄・H 白）とピットの回数、ピットの窓の表示、見ている車のパネルに今のタイヤとその周回と PUSH / SAVE。実在のタイヤメーカーの印は使わない。
8. **実況の量**: 既定は作戦の文が 1 レースで 6 回まで。記録にある出来事だけ。
9. **製品で有効にする時期**: 既定は KJ が言ったとき。それまでは製品のプリセットでスイッチを切ったまま master に入れてよい（ダイジェストは変わらない）。

## リポジトリで確かめた前提（2026-12-26、origin/master `8b4b8918`）
- **タイヤ**: `assets/tyres/` に `gt_slick_medium`・`gt_rain`・`road_summer` の 3 つ。`ConsumablesConfig`（`crates/sim-core/src/consumables.rs`）は全車に 1 つのコンパウンドを付ける。製品では Road Sport が `road_summer`、雨が `race_rain`、それ以外（GT3 と Formula）が `race_default`（`gt_slick_medium`、燃料 70 kg、タイヤ 60 ℃で開始）。`SimCarStatus` に車ごとの `compound_id` がある。
- **ピット**: `Pb2Config::with_desktop_pits` が 5 周を `PitCallPolicy::Disabled`、8 周を `PitCallPolicy::Laps { first: 3, last: 5 }` にする。8 周の GT3 の広げた場と Road Sport はタイヤだけの短い交換（最小 9.5 秒）、Formula は 3 秒。入る周は `team_pit.rs` の `TeamPit` が、自分のタイヤの摩耗・温度、最近のラップの落ち、前の遅い車に詰まった損、合流の渋滞の見込みから車ごとに決める（docs/pit-team-strategy.md）。5 周目までに入っていない車は必ず呼ばれる。
- **ピットで付けるタイヤ**: `crates/sim-vehicle/src/consumable.rs` の `ServiceRequest` は、タイヤの交換時間、給油の量、付けるタイヤの温度だけ。コンパウンドの項目は無いので、同じコンパウンドの新品になる。
- **作戦係**: `crates/sim-race/src/strategy.rs` の `StrategyAi`（アンダーカット、カバー、Push・Normal・Save、`World::set_pace_bias` の ±0.10）は、`PitCallPolicy::Laps` の間は作られない（`sim-session` の `strategy` の条件）。製品の 8 周では攻め・温存が使われていない。
- **見込みの数字**: docs/phase-6-tyres-fuel.md の表で、タイヤだけなら 1 周 +0.04〜+0.12 秒、燃料だけなら -0.06〜-0.012 秒、両方で -0.02〜+0.09 秒（60 分の 1 台の走り）。8 周では差が小さいと見込まれる（測った値ではない。第0段で測る）。
- **5 周と 8 周だけを前提にしている所**: `sim-session` の `formula_grid`・`road_grid`・`brisk_pits`・`formula_stop`・`team_strategy`、`sim-ffi` の周回数の確かめ、UE の `RaceStartMenu.cpp`（`SetLaps` が 5 と 8 だけ受ける）。
- **UE**: `PitComparison.cpp`（ピットに入った 2 台の前後の比較）、`RaceDirectorV1.cpp`（ピットの見せ方）、`RaceVenuePA.cpp`（先頭のピット、残り周回）、`RaceAudio.cpp`（ピットの無線の呼び）がある。
- **セーフティカー**: `RaceState::SafetyCar` は定義だけで、まだ入らない。
- **`tyre_management`**: `sim-driver` の `driver.rs` と `grip_belief.rs`（A1）で、タイヤが熱いときに労わる度合いとして使われている。
- **CI**: 既知の 2 件（`paired_handover_keeps_a_real_shoulder_open`、`formula_narrow_outward_wall_can_recover_when_clear`）は手元の `cargo test --release` では落ちる。CI は `tools/known-failing-tests.txt` の 2 件を数えずに緑（PR #90、master `04e0cb84`）。この作業で 2 件のどちらかが通るようになったら、その行を消す。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）で、タイヤと燃料の作戦がレースの順位を動かすようにしてください。「何周目にピットに入るか」「どのタイヤで走るか」「どこで攻め、どこで温存するか」で順位が入れ替わり、それが見ている人に分かる形にします。この KJPC で作業し、対象は今の origin/master です。

今のコード（2026-12-26、origin/master 8b4b8918 で確かめたこと）:
- タイヤの温度・摩耗・グリップと燃料はもう入っている（crates/sim-core/src/consumables.rs、crates/sim-vehicle/src/consumable.rs、assets/tyres/ の gt_slick_medium・gt_rain・road_summer）。ただしコンパウンドは全車で 1 種類（ConsumablesConfig.compound）。Formula AX-26 に専用のタイヤは無く、GT と同じ gt_slick_medium を使っている。
- 製品のレースは 5 周（ピットなし、PitCallPolicy::Disabled）と 8 周（3〜5 周目に 1 回の義務ストップ、タイヤだけ交換、PitCallPolicy::Laps { first: 3, last: 5 }）。8 周の入る周は crates/sim-session/src/team_pit.rs の TeamPit が車ごとに決める（理由は CleanRejoin・TyreBenefit・EscapeTraffic・Wait・Deadline）。
- ピットでは同じコンパウンドの新品を付けるだけ。crates/sim-vehicle の ServiceRequest にコンパウンドの項目は無い。
- アンダーカット・カバー・攻め・温存を決める StrategyAi（crates/sim-race/src/strategy.rs）は、PitCallPolicy::Laps の間は動かない（sim-session の `strategy = (arm != None && !matches!(policy, Laps{..}))`）。つまり製品のレースでは攻め・温存（World::set_pace_bias の ±0.10）が使われていない。
- 燃料は全車 70 kg で始まり（約 60 分のレース向け）、短いレースでは給油も燃料の作戦も無い。
- 設計は約 39 周・60 分のレースを前提にしている（docs/phase-6-tyres-fuel.md の表で、タイヤだけなら 1 周 +0.04〜+0.12 秒、燃料の軽さで打ち消し合い、両方で -0.02〜+0.09 秒）。8 周では差が 0.2〜0.6 秒ほどと見積もられるが、測った値ではない。
- SimCarStatus には車ごとの compound_id がもうある。UE のスタートメニュー（RaceStartMenu.cpp）は 5 周と 8 周だけ。UE には FPitComparison（PitComparison.cpp、ピットの前後の 2 台の比較）がある。RaceState::SafetyCar は定義だけで、まだ入らない。DriverModel の tyre_management は、タイヤが熱いときにドライバーが労わる度合いとして sim-driver（driver.rs、grip_belief.rs の A1）でもう使われている。
この作業では、まず今の作戦が短いレースで本当にどれだけ順位を動かしているかを測り、そのうえで「作戦が効く」形を設計して作ります。

進め方は次のとおりです。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。各段の終わりで報告を書いて止まり、KJ が「続けて」と言ったら次の段へ進みます。KJ が「止まらずに最後まで」と言ったら、第5段の報告まで続けます（止まる条件に当たったら、そこで止まります）。
- 準備: 作業フォルダとブランチを作り、走っているほかの作業を調べる（本体のフォルダは何も変えない）。
- 第0段: 棚卸しと、今のタイヤ・燃料・ピットが短いレースで順位をどれだけ動かしているかの測定（何も変えない）。→ 止まる
- 第1段: 設計（Design Contract）と独立した点検。コンパウンドの目標値もここで決める。→ 止まる
- 第2段: レースの計算の側（コンパウンド、レースの長さ、決まり、チームの作戦、攻め・温存、燃料）をスイッチの後ろに作り、短い場面で測る。→ 止まる
- 第3段: 画面（スタートメニュー、順位表のタイヤの印、ピットの窓、ピットの前後の比較、見ている車のパネル）。→ 止まる
- 第4段: 実況と場内アナウンス（作戦の出来事に結び付けた文だけ）。→ 止まる
- 第5段: 全体の確認を 1 回。→ 止まる

## KJ が決めること（既定値。KJ が書き換えていなければこのとおりに進める）
1. レースの長さ: 5 周（ピットなし）と 8 周（3〜5 周目に 1 回）は今のまま残す。新しく 15 周を足す（GT3 で約 23 分の見込み）。15 周はピット 1 回が義務で、窓は 5〜10 周目。25 周以上は足さない。
2. コンパウンド: GT（GT3 と、旧来の GT の場）にソフト・ミディアム・ハードの 3 種。今の gt_slick_medium.tyre.json をミディアムとし、中身は 1 文字も変えない。ソフトとハードは新しいファイル（gt_slick_soft・gt_slick_hard）で、変えるのはグリップの倍率・摩耗の速さ・適温の 3 つの系統だけにする。
3. Formula AX-26 には専用の 3 種（formula_soft・formula_medium・formula_hard）を足す。数字は第0段で測った Formula の 1 周の長さと負荷から第1段で決める。Formula の専用タイヤも、レースの作戦のスイッチが on のときだけ使う（off の間は今の gt_slick_medium のまま）。
4. Road Sport は road_summer の 1 種のまま（選ばない）。雨のレースは今の雨タイヤのまま（選ばない。晴れのタイヤとの交換は作らない）。
5. コンパウンドの目標（第0段の測定を見て第1段で直してよい。直したら理由を書く）: 新品のタイヤでの 1 周の差は、ソフトがミディアムより 0.5 秒速く、ハードがミディアムより 0.4 秒遅い（どちらも ±0.15 秒）。1 人で走ったとき、ソフトはミディアムに 6〜8 周目で追いつかれ、ハードは 15 周を崖（w_cliff）の前で走り切る。どの組み合わせでも 15 周の合計の差が 3 秒の中に収まり、どれか 1 つが常に正解にならないこと。
6. 決まり: 15 周は「2 種類のコンパウンドを使う」を義務にする（ピットで別のコンパウンドに替える）。8 周はピットで替えてよいが義務にはしない。5 周はスタートのタイヤを選ぶだけ。義務のストップの最後の周は今と同じく飛ばせない（最後の周に入っていない車は必ず呼ぶ）。
7. ピットで別のコンパウンドに替えるには、凍結クレート crates/sim-vehicle の ServiceRequest に「付けるコンパウンド」を足す必要がある。足し方は、項目を 1 つ足すだけ（None なら今と 1 ビットも違わない）とする。このプロンプトは、その変更を書く前に止まって KJ の「はい」を待つ（下の止まる条件）。KJ が断ったら、ピットでは同じコンパウンドの新品を付け、15 周の「2 種類を使う」は外す。
8. 誰がタイヤとピットの周を決めるか: 車ごとのチームの作戦係。今の TeamPit の決まりのまま、見られるのは公開の情報（順位、周回、タイム、ピットレーンに見えている車、相手のコンパウンドの印）と自分の車のタイヤ・燃料だけ。相手のタイヤの温度・摩耗・予定の周は見ない。スタートのタイヤはグリッドの位置と、シードから引く各チームの好み（攻めの度合い）で決め、全員が同じにならないようにする。後ろからスタートする車ほど、外れたときに失うものが少ないので、賭けの選び方を取りやすくする（その度合いは第1段で数字にする）。
9. 攻め・温存: 今ある PaceMode（Push・Normal・Save、ペースの偏り ±0.10、定数 PACE_BIAS_PUSH・PACE_BIAS_SAVE）を、スイッチが on の短いレースでも使う。押すのはピットの前後（イン周・アウト周）、前の車に 1 秒以内、最後の 2 周の接戦。温存は前後 3 秒以上離れていて、タイヤが熱いか減っているとき。偏りの大きさは変えない。tyre_management はドライバーの側でもう効いているので、作戦係の判断には使わない（同じ値を二重に効かせない）。
10. 燃料: スイッチが on のとき、スタートの燃料を「周回数 × 第0段で測った 1 周の消費 + 2 周分」にする（15 周でも給油なし）。燃料を節約して走る作戦（燃料の温存の走り方）は作らない。
11. 見ている人に見せるもの: 順位表の各行にコンパウンドの印（S・M・H の 1 文字と色。ソフト赤、ミディアム黄、ハード白。実在のタイヤメーカーの印や名前は使わない）とピットの回数。ピットの窓が開いた・閉じたことの小さな表示。見ている車のパネルに、今のタイヤ、そのタイヤでの周回、PUSH / SAVE の表示。ピットの前後の比較は今の FPitComparison を使い、アンダーカットが成功したかを結果として出す。字幕の言葉は今の設定（RaceSettings）に従い、画面の文字は英語。
12. 実況: 作戦の出来事（スタートのタイヤの選び分け、アンダーカットの成功・失敗、2 種類目に替えた、最後に古いタイヤで粘る車）に結び付けた文だけ。1 レースで作戦の文は 6 回まで。記録に無い出来事は語らない。
13. セーフティカー: 別の作業（セーフティカーと黄旗のプロンプト）がまだ master に入っていなければ、このプロンプトではセーフティカーの中のピットを作らない。作戦係の点数に「レースが止まっている間のピットは安い」を足す入り口（関数の引数か設定の項目 1 つ）だけを用意し、使われていないことを報告に書く。master に入っていれば、その作業の状態を読み、セーフティカーの間のピットが安いことを点数に入れる。
14. ペナルティ: 接触のペナルティの作業（別のプロンプト）とは分ける。このプロンプトでは新しいペナルティを作らない。ピットレーンの違反（PitViolation の Speeding など）の扱いも今のまま。
15. シリーズの点数の付け方は変えない。15 周のレースもシリーズの 1 戦として選べるかは、第3段の報告で KJ に聞く（既定は選べない）。
16. 速さの予算: Rust の 1 ステップの時間は +2% まで、HUD の p95 は +0.1 ms まで、メモリは +5% まで。
17. 製品のプリセットでスイッチを on にするのは KJ が言ったときだけ。それまでは off で、off の間は製品のダイジェストが 1 ビットも違わない。
18. 何も push しない。
19. 2 回以上のピット（KJ 2026-12-27 追加）: 作戦として、義務の回数より多くピットに入れるようにする。今は 1 台 1 回が上限で、PitControl は一度 PitState::Done になった車を二度と呼ばない（crates/sim-race/src/pit.rs）。広げる所は、少なくとも PitControl の状態の戻り、TeamPit の services_done == 0 の条件、CheckerResults の義務の判定、pit.rs の停車の回数の違反（stops != 1）、順位表と記録のピットの回数。義務の回数は変えない。何回入るかは公開の情報と自車の状態からチームが決め、得が無ければ入らない。どの周回数で 2 回が意味を持つかは第0段で測り、基準は第1段で決める。
20. レースの構成の画面の作業（ブランチ race-setup-20261227、docs/race-setup/2026-12-27/DESIGN-CONTRACT.md）との合わせ方: そちらは 3〜30 周、ピットの「任意」（PitCallPolicy::Optional）、義務の窓の式（全体の 35〜65%）、長いレースの燃料を足す。先に master に入ったほうに、後のほうが合わせる。窓の式、燃料の決まり、Optional を二重に作らない。

## 検証の決まり（KJ の指示。どの段もこれに従う）
CLAUDE.md の 9 節（AGENTS.md も同じ中身）を全部守る。要点:
1. 走らせる前に、何をどの値で確かめるか、どの長さで足りるかをメモに書く。決めずに走らせない。
2. 走らせた回は target\strategy-YYYYMMDD\runs\<連番>_<名前>\ に、引数、コミット、ログ、CSV（車ごと・周ごとに、ラップタイム、4 輪の温度と摩耗とグリップの係数、燃料、コンパウンド、そのタイヤでの周回、PaceMode、順位、前後の車との差、ピットの呼びの周と理由、TEAMDECISION の now・wait の値）を残し、runs\index.csv に 1 行足す。あとで一部を見たいときは、まずこのログを読む。一部を見るためだけにレースを走らせ直さない。
3. タイヤの減り方とコンパウンドの差は、まず 1 台だけで走る短い場面で測る（1 台・15 周のスティント、他の車なし）。作戦の効き方は、ピットの窓の前後だけの場面で測る。途中から再開する仕組み（PR #91 のプロンプトが作るもの）が master に入っていれば、それでピットの窓の 1 周前から始める。フルレースの一括の測定は段の最後に 1 回だけ。
4. 測っている値が外れたら、その時点で打ち切る。残りは走らせない。
5. 製品プリセットのダイジェスト 7 種（下の「言葉の意味」）と cargo test --release の全部は、各段の最後に 1 回。
6. ゲートは緩めない。ダイジェストの完全一致、見た目の確認、耳での確認を省かない。
7. 報告に、走らせた回数と時間（フルレース、打ち切り、ログで済ませた回数）を書く。

## 言葉の意味
- 作戦のスイッチ: このプロンプトで Pb2Config に足す 1 つの項目（例 `strategy_v2: bool`）。既定は false。on のときだけ、コンパウンドの選び分け、15 周、決まり、短いレースの攻め・温存、燃料の量が働く。Pb2Config::default と製品のプリセット（app、app_gt3、app_road_laps）は false のまま。
- 製品プリセットのダイジェスト 7 種: master にある docs/audit/2026-12-21/audit_digest.rs.txt を crates/sim-session/examples/audit_digest.rs に一時的に写し、`cargo run --release -p sim-session --example audit_digest -- <case> <ticks>` を app5 30000、gt3_5 30000、gt3_5_rain 30000、gt3_8 48000、legacy 9000、road 30000、road_rain 30000 で取ったもの。基準のコミットと各段の最後で取る。作戦のスイッチが off の間は 1 ビットも違わないこと。写したファイルは終わったら消し、コミットしない。
- 作戦で動いた順位: ピットの窓の前の最後の周と、全員がピットを終えて 2 周たったあとの順位を比べ、その間にコースの上で抜いた・抜かれた（RaceSession::passes の記録）では説明できない入れ替わりの数。レースの終わりの順位の入れ替わりのうち、タイヤの差（同じ周回でのラップタイムの差がタイヤの摩耗・温度・コンパウンドから来たもの）で起きたものも別に数える。
- 偽の比較: 同じシードの組で、作戦係の判断だけを決まった周（窓の真ん中）とミディアム固定に替えたもの。作戦に意味がなければ、本物の差もこの程度にしかならない。本物の差がこれを超えることを確かめる。

## 絶対にしないこと（KJ が言うまで）
- GitHub への push、PR の作成・更新・マージ、ブランチの削除。ローカルの master を変えること。
- 配布版（dist\）、デスクトップのショートカット、reflect_to_desktop.ps1。package_app.ps1 は作業フォルダの検証用の出力（target\app1\package_*）にだけ使い、ショートカットを変えない。
- crates/sim-driver/** の変更。crates/sim-vehicle/** の変更は「KJ が決めること」7 の 1 か所だけで、KJ の「はい」のあと。それ以外の凍結クレートの変更をしたくなったら、案として報告に書く。
- 今ある 3 つのタイヤのファイル（gt_slick_medium・gt_rain・road_summer）の数字、車の諸元（assets/vehicles/*.spec.json）、コース、走行ライン、ぶつかりの箱。
- タイヤの物理の式（摩耗・温度・グリップ）を変えること。コンパウンドの違いは、新しいファイルの数字だけで出す。
- 作戦のために v_max、ラップタイム、エンジンの出力を直接変えること（CLAUDE.md 5 節）。速さの違いはタイヤ・燃料の物理と、今ある PaceMode の偏りだけから出す。
- 作戦係に、相手の見えない情報（タイヤの温度・摩耗、予定の周、ピットの呼び）や未来のフレームを渡すこと。
- FFI の今ある関数と構造体（SimRaceSetup、SimCarStatus ほか）の形を変えること。足すのは新しい関数だけ（例: レースを作ったあと、走り出す前に作戦の設定を渡す関数と、車ごとの作戦の状態を読む関数）。
- 実況で、記録に無い出来事を語ること。実在のタイヤメーカー・チーム・人物を思わせる呼び名や話。
- 準備で見つけた「ほかの走っている作業が変えているファイル」の変更（止まる条件を見る）。
- ほかのセッションの作業フォルダを消す・動かす・ブランチを切り替えること。本体のフォルダのブランチを切り替えること。KJ のコミットしていない変更の stash・破棄・コミット。
- 新しい外部のクレートやソフトを入れること。要るなら止まって聞く。
- 自分が起動していないプロセスを止めること。

## 止まる条件（止まって KJ に報告し、返事を待つ）
- コミットしていない変更が本体にある、作業フォルダが作れない、fetch が失敗した。
- 準備 4 で、走行ロジックの作業（driving-v2-* など）が origin/master にまだ入っておらず、crates/sim-session/src/lib.rs、crates/sim-core/src/world.rs、crates/sim-driver/ を変えている。このときは第0段と第1段（読むだけと文書だけ）まで進めて止まり、「走行の作業が master に入ってから第2段に進むか、今の master で進めて後で取り込み直すか」を聞く。途中から再開（snapshot-*）、ドライバーの個性（personality-*）、セーフティカー、接触のペナルティの作業が master に入らずに同じファイルを変えているときも同じ。
- 第2段で ServiceRequest（crates/sim-vehicle）に手を入れる直前。変更の形（足す項目、None のときに同じであることの確かめ方、Opus の点検の結果）を見せて、KJ の「はい」を待つ。
- 第3段の前に、最適化（optimize-*）や順位表の下のパネルの作り直し（hud-panel-* など）の作業ブランチが、master に入らずに同じ UE のファイルを変えている。第4段の前に、車の音の作業（sound-*）が master に入らずに RaceAudio.* を変えている。
- 自分の変更で、スイッチが off のままの製品プリセットのダイジェストが 1 つでも変わった。すぐ戻し、原因を記録してから止まる。
- 第0段で、今の 8 周のピットがもう十分に順位を動かしている（作戦で動いた順位が、偽の比較の 2 倍以上ある）と分かった。このときは設計を小さくする案（見せ方だけ、など）を添えて止まる。
- 第2段で、コンパウンドの目標（「KJ が決めること」5）に、ファイルの数字を 3 回直しても届かない。合格の基準を緩めたくなったときも止まる。
- 作戦が偽の比較を超えず、作戦係の数字を範囲の中で 2 回直しても届かない。
- 作戦のスイッチを on にしたとき、ピットレーンの違反、接触の強さの合計、スピン、リタイアが合格の基準を超え、2 回直しても下がらない。
- 15 周を足すと、5 周と 8 周だけを前提にしている所（下の「最初に読むもの」4）で、走行ラインやグリッドを焼き直さないと動かない所が見つかった。焼き直しは走行ラインの変更なので、案を書いて止まる。
- 第1段の点検で REJECTED になり、直しても通らない。
- 外部のクレートやツールを入れないと続けられない。

## 準備（本体のフォルダは何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel`、`git remote -v` に github.com/oh12kj-dot/Racing）。CLAUDE.md の冒頭どおり `py -I tools/clean_workspaces.py check` を実行する。
2. `git status --porcelain` が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧とブランチ名を報告する。
3. 次を記録する（最後に変わっていないことを確かめる）: 今のブランチ名、`git rev-parse master`、`git rev-parse HEAD`、`git worktree list`、`git fetch origin` のあとの `git rev-list --left-right --count master...origin/master`（差があれば一覧にする。直さない）、`dist\RaceSpectator\SOURCE_COMMIT.txt`、デスクトップのショートカットの TargetPath と Arguments（読むだけ）。
4. 走っているほかの作業を調べる。`git branch -a --no-merged origin/master` と `git worktree list` で、まだ master に入っていないブランチと作業ツリーを並べ、それぞれが origin/master から変えているファイルのうち、crates/sim-session/、crates/sim-race/、crates/sim-core/src/world.rs と consumables.rs、crates/sim-vehicle/、crates/sim-driver/、crates/sim-ffi/、assets/tyres/、ue/Source/RaceSpectator/ の RaceStartMenu.*・SimWorker.*・SimRecording.*・RaceHud.*・PitComparison.*・RaceDirectorV1.*・RaceAudio.*・RaceVenuePA.*・RaceSpectatorGameMode*.cpp・VenueScreens.cpp、tools/ue_build/ に入るものを一覧にする（`git diff --name-only origin/master...<ブランチ>`）。作業ツリーのコミットしていない変更も `git -C <作業ツリー> status --porcelain` で見る（読むだけ）。特に走行ロジック（driving-v2-*）、車の音（sound-*）、最適化（optimize-*）、途中から再開（snapshot-*）、順位表の下のパネル（hud-*、panel-* など）、ドライバーの個性（personality-*）、セーフティカー（safety-car-*、sc-* など）、接触のペナルティ（penalty-* など）、F1 の作り直し（f1-*）。それぞれが master に入っているかを、`git log origin/master --oneline` と HANDOFF.md で確かめて記録する。結果は docs/strategy/YYYY-MM-DD/00-inventory.md の最初の節に書く。ここで止まる条件に当たったら、決められた所まで進めて止まる。
5. 作業フォルダとブランチを作る。本体のフォルダのブランチは切り替えない（ほかのセッションが同じフォルダを使っていることがある）。
   - tools/worktree/ に作業フォルダを作るスクリプト（最適化の作業 PR #88 が作る予定のもの）が origin/master にあれば、それで作る。無ければ `git worktree add build\wt-strategy-YYYYMMDD -b strategy-YYYYMMDD origin/master`（YYYYMMDD は今日。同じ名前があれば -2 などを付ける）。
   - 第3段からは UE を使うので、ue\Content は複製せず、`New-Item -ItemType Junction -Path build\wt-strategy-YYYYMMDD\ue\Content -Target <本体の ue\Content>` でつなぐ。どちらの ue\Content をつなぐか（本体か build\release-trunk か）は HANDOFF.md の記述で決め、理由を書く。build\distribution と build\race-speech-generated も、要るならジャンクションでつなぐ。素材（ue\Content、音声バンク）を書き換えるのは第4段の音声の生成だけで、そのときは最適化の作業が決めた素材の印（build\locks\ など。あれば）に従う。
   - 続けて `git fetch origin strategy-prompt-2026-12-26` と `git checkout origin/strategy-prompt-2026-12-26 -- docs/strategy/` で、このプロンプトを作業ブランチに取り込み、最初のコミットにする。
   - 以後の作業はこの作業フォルダで行う。`git rev-parse HEAD` を「基準のコミット」として記録する。
   - tools/clean_workspaces.py が消す対象にならないよう、build\.keep-workspaces.json の書き方（docs/retention.md）に合わせて印を付ける（既存の印は消さない）。
   - cargo の target は作業フォルダの中にする（ほかのセッションのビルドとロックを取り合わないため）。
6. ほかのセッションとの重なり: KJPC で最適化の作業が速さを測っている間に cargo や UE を回すと、その測定が汚れる。長く回す前に `Get-Process` で UnrealEditor・RaceSpectator・UnrealBuildTool・ShaderCompileWorker を見て、測定中らしければ 5 分待つか、短い作業を先に進める。ほかのセッションのプロセスは止めない。
7. 結果の置き場所: target\strategy-YYYYMMDD\（git の外。ログ、CSV、画像、音声の確認用の束）。文書は docs\strategy\YYYY-MM-DD\ に置き、作業ブランチにコミットする。

## 最初に読むもの
1. CLAUDE.md（2 節の Opus の判断が要るもの、5 節の不変条件、9 節の検証の進め方）、AGENTS.md、HANDOFF.md、ARCHITECTURE.md、DECISIONS.md の ADR の書き方、TESTING.md、docs/product-preset.md、docs/simapp-options.md、docs/environment-switches.md。
2. タイヤと燃料: docs/phase-6-tyres-fuel.md（とくに 3.2、3.8 と、F1〜F7 の表）、docs/phase-6a-calibration.md、crates/sim-vehicle/src/consumable.rs（TyreCompoundParams、ServiceRequest、REFUEL_RATE_KG_S）と vehicle.rs の request_service、crates/sim-core/src/consumables.rs、crates/sim-core/src/world.rs の set_consumables と spawn の所（Vehicle::new_with_init、CompoundBrief::from_series）、assets/tyres/ の 3 ファイル。読むだけ。
3. ピットと作戦: docs/phase-6b-pits.md、docs/phase-6b-pit-procedure.md、docs/phase-6c-strategy.md、docs/pit-team-strategy.md、docs/desktop-pit-formats.md、docs/gt3-pit-timing.md、crates/sim-race/src/pit.rs（PitCallPolicy、PitPlan、PitViolation）と strategy.rs、crates/sim-session/src/lib.rs（race_rules、with_desktop_pits、PitWiring、StrategyWiring、brisk_pits・formula_stop・team_strategy の決め方、CheckerResults）、team_pit.rs、pit_timing_tests.rs（gt3_pit_timing_matrix と TEAMDECISION の出力）、crates/sim-session/examples/gt3_consumables.rs と drive_review.rs。
4. 5 周と 8 周だけを前提にしている所: `grep -rn "5 | 8\|== 8\|== 5\|SelectedLaps" crates ue/Source tools` で全部を一覧にする（今わかっているのは sim-session の formula_grid・road_grid・brisk_pits・formula_stop・team_strategy、sim-ffi の total_laps の確かめ、UE の RaceStartMenu.cpp）。走行ラインやグリッドが周回数に結び付いているかを確かめる。
5. FFI と UE の受け取り: crates/sim-ffi/src/lib.rs（SIM_FFI_ABI_VERSION、SimRaceSetup、SimCarStatus の compound_id・stint_laps・pit_phase）、crates/sim-ffi/include/sim_ffi.h、UE の SimWorker.*、SimRecording.*、RaceSpectatorGameMode*.cpp（HUD に詰める所、シリーズ）。
6. 画面: RaceStartMenu.cpp、RaceHud.cpp（順位表と見ている車のパネル）、PitComparison.cpp、RaceDirectorV1.cpp（ピットの見せ方）、VenueScreens.cpp、RaceSettings.cpp。順位表の下のパネルの作り直し（PR #92 のプロンプト）が master に入っていれば、そのタイヤの読み出し（sim_race_tyres など）と表示を使い、二重に作らない。
7. 実況と場内アナウンス: RaceAudio.cpp・RaceAudio.h（ピットの呼びの所 CastRadioBox など）、RaceVenuePA.cpp（残り周回と最後の周、LeaderPits）、CommentaryMemory.h、docs/commentary/design-contract.md と design-contract-2.md、docs/commentary-common-gaps.md、tools/ue_build/README-speech.md、render_race_speech.py、check_voice_semantics.py。
8. ほかの作業が master に入っていれば: 走行ロジック（docs/driving/、World のスイッチ）、途中から再開（docs/snapshot/）、ドライバーの個性（docs/personality/。タイヤの達人の型が tyre_management をどう使っているか。同じ値を二重の意味で使わない）、セーフティカー、接触のペナルティ。

## 役割の読み替え（CLAUDE.md の Opus・Sonnet）
- 調べるのも直すのも、この作業をしている自分が行う。
- この作業は CLAUDE.md 2 節の「複数サブシステムの契約を変える変更」（sim-vehicle、sim-core、sim-race、sim-session、sim-ffi、UE、実況）に当たり、凍結クレートにも触れるので、第1段の Design Contract を実装の前に独立した点検に回す。Claude Code なら Opus のサブエージェントに、Codex なら別のセッションかサブエージェントに、Contract と第0段の結果を渡して APPROVED / APPROVED WITH NOTES / REJECTED で答えてもらう。本当の Opus が使えないときはそう書く。sim-vehicle の変更の前と、第2段〜第4段の報告の前にも、同じ形で点検を受ける。
- 凍結範囲・不変条件・Contract の外に及ぶ変更は、自分で決めずに止まって KJ に聞く。
- コミットは小さく分ける。説明に、何を・なぜ・どう確かめたかを書く。

## 第0段: 棚卸しと、今の効き方の測定（何も変えない）
1. 「最初に読むもの」2〜4 を読み、docs/strategy/YYYY-MM-DD/00-inventory.md に、今のタイヤ・燃料・ピット・作戦の流れを 1 枚にまとめる（どの場で何が on か、誰が何を決めるか、どの数字がどこにあるか、5 周と 8 周だけを前提にしている所の一覧）。
2. 測る前に、01-measure-plan.md に、測る値・場面・長さ・打ち切りの条件を書く。
3. 1 台だけの場面（他の車なし、ドライ、Aoyama Ring）: GT3（app_gt3 の場の代表の 1 台）と Formula AX-26 と Road Sport の 1 台で、今のタイヤ（gt_slick_medium、road_summer）で 15 周を走り、周ごとのラップタイム、4 輪の温度・摩耗・グリップの係数、燃料を CSV に残す。燃料あり・なし（燃料を周回分だけ積んだ場合も）で 1 周の落ち方を分けて出す。ここから 1 周の燃料の消費と、燃料 1 kg あたりのタイムの差を出す（第1段の燃料の量に使う）。
4. 今の 8 周の製品の場（GT3 の広げた場、Formula、Road Sport、ドライ）を、シード 6 個ずつで走らせる。これがこの段のフルレースの一括の 1 回。CSV に上の検証の決まり 2 の列を全部残す。そのうえで、ログから次を出す（走らせ直さない）: 作戦で動いた順位の数、TEAMDECISION の理由の内訳、入った周ごとの最終順位の差、ピットの前後で順位が変わった組と、その差がアウト周のタイヤの冷たさ・合流の渋滞・タイヤの新しさのどれから来たか、最後の 3 周で古いタイヤと新しいタイヤの差が何秒あったか。偽の比較（窓の真ん中の周に固定）は、同じシードで同じ数だけ。
5. 5 周の場は新しく走らせない。4 のログの最初の 5 周から、5 周でタイヤの差がどれだけ出るかを読む。
6. 02-findings.md に、今の作戦が順位をどれだけ動かしているか、何が効いていて何が効いていないか、15 周とコンパウンドの選び分けで何が変わりそうかを、数字で書く。
7. 報告して止まる。

## 第1段: 設計（Design Contract）
1. docs/strategy/YYYY-MM-DD/10-design-contract.md を書く。中身:
   - 作戦のスイッチの名前と、on で変わるもの・変わらないものの全部。off の間にダイジェストが同じになる理由。
   - コンパウンドのファイルの数字（GT のソフト・ハード、Formula の 3 種）と、その決め方（第0段の 1 台の測定から、目標「KJ が決めること」5 に合わせる手順）。変えるのはグリップの倍率（mu_scale）、摩耗の速さ（k_wear_per_j）、適温と幅（t_opt_c、d_t_cold_c、d_t_hot_c）の系統だけ。崖（w_cliff・d_cliff）を変えるなら理由を書く。
   - 車ごとのコンパウンド: World に「車ごとの初期のコンパウンド」を渡す道（今は全車 1 種類）。world.rs への足し方は小さくし、渡さなければ今と同じ。ドライバーの CompoundBrief（グリップの見積もり）も車ごとのコンパウンドに合わせる。ダッシュの compound_id も車ごと。
   - ピットで付けるコンパウンド（sim-vehicle の ServiceRequest に 1 項目、None なら同じ）。KJ の「はい」が要ることをここにも書く。
   - レースの長さ 15 周: race_config、with_desktop_pits の窓（5〜10 周目）、ピットの最小の停車時間（今の短いタイヤ交換のまま）、5 周と 8 周だけを前提にしている所の直し方。グリッドと走行ラインに周回数が効いていないこと。
   - 決まり: 15 周の「2 種類を使う」をどこで確かめるか（ピットの呼びの最後の周で、まだ 1 種類なら必ず別のコンパウンドに替える）、守らなかった車の扱い（このプロンプトでは起きないようにする。ペナルティは作らない）、結果の表（CheckerResults）との関係。
   - チームの作戦係: スタートのタイヤの選び方、ピットの周の選び方（今の TeamPit の点数に、コンパウンドの残りの寿命と、替えるコンパウンドの速さを足す。見られる情報の一覧）、攻め・温存（PaceMode をどの場面でどう決めるか、StrategyAi を使うか、短いレース用に小さく作るか、その理由）。セーフティカーの入り口。
   - 燃料: スタートの量の決め方（第0段で測った 1 周の消費 + 2 周分）。
   - FFI: 足す関数の形（作戦の設定を渡す、車ごとのコンパウンド・そのタイヤでの周回・ピットの回数・使ったコンパウンドの種類・PaceMode・ピットの窓の状態を読む）。ABI の番号の上げ方。
   - 画面と実況で見せるもの（第3段・第4段の設計の要点）。
   - 合格の基準（下）を具体的な値で。測り方と場面（1 台の場面、ピットの窓の前後の場面、段の最後の一括）。
2. 独立した点検を受け、結果を 11-review.md に残す。
3. 報告して止まる。

## 合格の基準（第1段で具体的な値にする。既定の考え方）
- スイッチ off: 製品プリセットのダイジェスト 7 種が基準のコミットと 1 ビットも違わない。cargo test --release が全部通る（手元で今落ちている 2 つの試験、paired_handover と formula_narrow_outward_wall は、今と同じ落ち方なら可。落ち方が変わったら止まる。CI は tools/known-failing-tests.txt の 2 件を数えないので、どちらかが通るようになったらその行を消す）。
- コンパウンド: 1 台の場面で「KJ が決めること」5 の目標に入る。
- 作戦が効く: スイッチ on の 15 周で、作戦で動いた順位の数が偽の比較の 2 倍以上、かつ 1 レースあたり 2 回以上。8 周でも偽の比較より多い。どの場でも、ある 1 つのコンパウンドの組み合わせが勝ちの 70% 以上を占めない。
- 安全: スイッチ on で、ピットレーンの違反、危ない合流（UnsafeRelease）、接触の強さの合計、スピン、リタイアが off のときより増えない（増えるなら、その幅を第1段で決める）。
- 速さ: 「KJ が決めること」16 の予算の中。

## 第2段: レースの計算の側
1. 新しいコンパウンドのファイルを assets/tyres/ に足し、1 台の場面で目標に合わせる（数字は 3 回まで直す。外れたら止まる）。
2. 車ごとの初期のコンパウンドを World に渡す道を作る（渡さなければ今と同じことを試験で確かめる）。
3. ServiceRequest の変更の前で止まり、KJ の「はい」を待つ（止まる条件）。はいのあとに、1 項目を足し、None のときに今と同じことを試験で確かめる。断られたら飛ばし、15 周の「2 種類を使う」を外す。
4. 15 周、窓、決まり、チームの作戦係、攻め・温存、燃料の量を、作戦のスイッチの後ろに作る。
5. FFI に新しい関数を足す（今の関数と構造体の形は変えない）。
6. 短い場面で測る: ピットの窓の 1 周前から（途中から再開が無ければ、窓の前の最短の長さで）、スイッチ on と偽の比較。値が外れたら打ち切る。
7. 段の最後に一括の 1 回: スイッチ on の 15 周と 8 周、GT3 の広げた場と Formula、ドライ、シード 6 個ずつ。合格の基準の表を埋める。ダイジェスト 7 種と cargo test --release。
8. 点検を受けて報告し、止まる。

## 第3段: 画面
1. スタートメニュー: 15 周の選択肢（作戦のスイッチが on のときだけ出る）と、その説明の 1 行（"One required stop / laps 5-10 / two compounds"）。今の 5 周と 8 周の表示は変えない。
2. 順位表の各行にコンパウンドの印とピットの回数。ピットの窓が開いた・閉じたことの小さな表示。見ている車のパネルに、今のタイヤ、そのタイヤでの周回、PUSH / SAVE。順位表の下のパネルの作り直しが master に入っていれば、その中に入れる。
3. FPitComparison で、アンダーカットの成功・失敗を結果として出す（今の見せ方の流れに足す）。
4. 4K と 1080p で、見ている車を変えながら画像を残し、文字の大きさ（14 pt 以上）と重なりを確かめる。HUD の p95 を測る。
5. 15 周をシリーズの 1 戦にするかを KJ に聞く（既定は選べない）。
6. 点検を受けて報告し、止まる。

## 第4段: 実況と場内アナウンス
1. 作戦の出来事を記録から作る（スタートのタイヤの選び分け、アンダーカットの成功・失敗、2 種類目に替えた、古いタイヤで粘る車）。記録に無いことは語らない。1 レースで作戦の文は 6 回まで。
2. 15 周でも、残り周回と最後の周の場内アナウンスが正しく出ることを確かめる。
3. 英語と日本語の文を足し、音声を作る場合は今の手順（README-speech.md）に従う。check_voice_semantics.py を通す。
4. 1 レース分の音声を耳で確かめる束を target\strategy-YYYYMMDD\listen\ に作る（KJ が聞く）。
5. 点検を受けて報告し、止まる。

## 第5段: 全体の確認
1. 製品のプリセットはスイッチ off のまま、ダイジェスト 7 種、cargo test --release、UE のビルド、作業フォルダの package_app.ps1 の出力で 1 レースずつ（5 周・8 周・15 周、GT3・Formula・Road Sport）を起動して確かめる。
2. スイッチ on のレースを 1 回ずつ見て、画像と短い動画を残す。
3. HANDOFF.md と docs/strategy/ に結果をまとめ、ADR を DECISIONS.md に足す。
4. 製品で on にするかを KJ に聞く（既定は off のまま）。
5. 報告して止まる。

## 各段の報告の書き方
- 最初に、その段で分かったこと・できたことを 2〜3 行。次に、合格の基準の表（値と合否）、走らせた回数と時間、変えたファイル、残りの気になる点、KJ に決めてほしいこと（あれば、選択肢と既定）。
- 不合格や緩めた基準があれば、はっきり書く。
- 報告は docs/strategy/YYYY-MM-DD/ の段ごとのファイルにも残し、作業ブランチにコミットする。
```
