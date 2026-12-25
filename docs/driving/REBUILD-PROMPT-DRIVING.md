# 走行ロジックを刷新するプロンプト（全クラス、KJPC 用）

KJPC の Racing フォルダで Claude Code か Codex を開き、下の「プロンプト」の節を丸ごと貼る。どちらの道具でも同じ文で動く。AI が自分でこのブランチ（`driving-prompt-2026-12-25`）から docs/driving/ を取り込み、origin/master から作業用ブランチ `driving-v2-YYYYMMDD` を作る。

## 直したい症状（KJ、2026-12-25）
- 前の車の後ろで順番待ちになり、一列に並ぶ。
- 要らない減速・ブレーキが出る。
- スタート直後は混戦になるはずなのに、仲良く一列になる。ほぼ全員が同じ走行ラインに戻ろうとする力が強い。
- 後ろの車の方が速いのに、横にかわして抜く動きが出ない。

## どう進むか
- 段階 0: 何も変える前に、テスト・digest と、症状を数える道具を作って今の走りを測る（3クラス × 晴れ・雨 × 8 seed、当たり判定の比較と同じ GT3 40レースなど）。
- 段階 1: 症状の1件ごとに「何がその減速・その一列を決めたか」を数え、原因の表と新しい走行判断の Design Contract を書く。**ここで一度止まり、KJ に報告する。**
- 段階 1b: Formula の壁からの復帰（下の「2つの課題」）だけを先に直す。止まって報告。
- 段階 2: スタートと1周目（グリッドからの合流、同じラインへ寄せる力）。止まって報告。
- 段階 3: 追従と、ブレーキの代わりに横へ出る判断（順番待ちと要らないブレーキ）。止まって報告。
- 段階 4: 抜く・守る・ドライバーごとの違い（ライン、積極性）。止まって報告。
- 段階 5: 全体の確認（全レース、雨、8周のピット、決定性、WASM、性能、アプリで見る映像）。止まって報告。製品の設定で新しい走りを有効にするのは、KJ が OK と言ってから。
- 新しい走りは World のスイッチの後ろに作る。スイッチが切れている間は、今の走りとビット単位で同じ（digest が同じ）。

## 当たり判定を実寸にしたあとの2つの課題（KJ 決定 2026-12-25、TODO.md「走行ロジックの改善」）
この作業は、TODO.md で「走行ロジックは別セッションで直す」とされた次の2つも直す。当たり判定の箱は変えない（KJ の決定）。
- **GT3 の1周平均が 0.6% 遅い**（40レースで 89.14 → 89.69 秒、基準 0.3%）。毎周の遅れではなく、2〜5周目に1台のもたつきで後ろの5台以上がまとめて3秒を超えて失う出来事が、30レースで 12回 → 19回（失った合計 747 → 1,574 秒）。動けない車も 0 → 2台（seed 856）。順番待ちの症状と同じ形なので、段階 3 の数字で見る。
- **Formula が狭い路肩で鼻先を壁に当てると抜け出せない**（`crates/sim-session/tests/formula_runoff.rs` の `formula_narrow_outward_wall_can_recover_when_clear`、25通り中 25回 → 0回成功）。`rejoin.rs` が車体の中央を重心とみなして後退の可否を決めるため（箱の中心は今、重心より 36.6 cm 前）。段階 2 の前に、これだけを先に直す（段階 1b）。
- 一般車（Road Sport）も同じ比較でリタイア 3 → 6台、動けない車 2 → 4台に増えた（接触 → スピン → 砂利で埋まる流れ）。これも報告の表に入れる。
- 出典: docs/car-references/gt3/measurements/STAGE2-COLLISION.md の6節、HANDOFF.md の「GT3 5車種の実車化」の節、道具は crates/sim-session/examples/collision_eval.rs。

## ほかのプロンプトとの順番
- **市販車4台の追加（ADD4）は master に入っている**（2026-12-25、GitHub の master `d13c63e9`）。Road Sport は17車種になり、Road の走りの数字はそれまでと変わった。基準はこの master の上で取る。その後に Road の車の並びがまた変わったら（たとえば Charger の位置）、Road の基準だけ取り直してから判定する。
- ADD4 のあと、登録済みの失敗テスト `paired_handover_keeps_a_real_shoulder_open` は、激しい接触ではなく「600 m 地点で幅 1.5 m の帯に 20 台（上限 19 台）」で失敗するようになった（TODO.md）。これはこの作業が直す「一列」そのものなので、段階 2 の確かめに使う。
- **車の音（SOUND、draft PR #85）** は UE の RaceAudio だけを変え、crates/ には触らないので、ファイルはぶつからない。ただし音の作業は「digest 7件が変わらない」ことを合格条件にし、車ごとの録音を同じ seed で比べている。この作業の新しい走りを **製品の設定で有効にして master に入れるのは、音の作業が終わってから**にする（スイッチを切ったまま master に入れるのは構わない。digest は変わらない）。
- 時間を測る作業（CPU、フレーム時間）は、同じ PC で UE のビルドや別のレースが動いていないときに行う（同じ PC で別のアプリが動くと測定は無効、HANDOFF.md）。
- コースの見た目（COURSE-VFX、PR #86）、実況（COMMENTARY-2）、会場（VENUE-2）は描画と音だけなので、ぶつからない。ただし実況・会場の計測は走りの上で行っているので、新しい走りを有効にしたあとは、そちらの基準（話す量、映りの一致など）が変わることがある。
- KJPC には、今日（2026-12-25）までの走行の調査が master に入っていない形で残っている可能性がある（docs/race-driving-cause-ledger.md の「laboratory, not distributed」の節、build/shared-driving-1225/ の記録）。この作業はそれを勝手に取り込まない。見つけたら名前を書いて KJ に伝え、記録（JSON）は読んで使う。

## プロンプト

Racing リポジトリ（github.com/oh12kj-dot/Racing）のレース中の走り（追従、横の位置取り、スタートからの合流、抜く・守る判断）を刷新してください。今の走りには、KJ が見て気づいた次の症状があります。

- 前の車の後ろで順番待ちになり、一列に並ぶ。
- 要らない減速・ブレーキが出る。
- スタート直後は混戦になるはずなのに、仲良く一列になる。ほぼ全員が同じ走行ラインに戻ろうとする力が強い。
- 後ろの車の方が速いのに、横にかわして抜く動きが出ない。

あわせて、当たり判定を実寸にしたあと（2026-12-25、KJ の決定で箱は変えない）に出た、次の2つの走行側の課題も直します（TODO.md「走行ロジックの改善」、docs/car-references/gt3/measurements/STAGE2-COLLISION.md の6節）。

- GT3 の1周平均が 0.6% 遅い（40レースで 89.14 → 89.69 秒、基準 0.3%）。2〜5周目に1台のもたつきで後ろの5台以上がまとめて3秒を超えて失う出来事が、30レースで 12回 → 19回に増えた。動けない車も 0 → 2台（seed 856）。上の「順番待ち」と同じ形です。
- Formula が狭い路肩で鼻先を壁に当てて止まると、抜け出せない（`crates/sim-session/tests/formula_runoff.rs` の `formula_narrow_outward_wall_can_recover_when_clear`、開始位置を ±20 cm 動かした25通りで 25回 → 0回成功）。`crates/sim-driver/src/rejoin.rs` が車体の中央を重心とみなして後退の可否（`margin`、`shoulder`）を決めるのに、箱の中心は今、重心より 36.6 cm 前にあるため。

同じ比較で、一般車（Road Sport）もリタイア 3 → 6台、動けない車 2 → 4台に増えています（接触 → スピン → 砂利で埋まる流れ）。これも測って報告してください。

目標は CLAUDE.md の1節のとおり「実際のモータースポーツ中継に見え、よく見ると各 AI が本当にレースをしている」ことです。速い車は横に出て並びかけ、遅い車は守り、スタートでは何台も並んで1コーナーへ向かう。ただし、ぶつけ合いのピンボールにはしない。

今までの走りの直し方は、1つの場面・1台の組を見つけて、その場面の制限を1つずつ外す形でした（docs/race-driving-cause-ledger.md）。そのやり方では、外した制限の代わりに別の制限が効き、全体の一列は残っています。この作業では、**横の位置取りと追従の判断を1か所にまとめて作り直す**ことを考えてください。ただし作り直す前に、今の走りを測り、症状の1件ごとに原因を数えてから決めます。

最初は段階 0 と段階 1 だけを行い、段階 1 の終わりで止まって報告してください。そのあとも各段階の終わりで止まって報告し、KJ が続けるよう言ったら次の段階へ進みます。これはユーザー（KJ）の指示なので、CLAUDE.md 4節の「次の明確な作業へ自動で進む」より優先します。

## KJ が決めること（既定値。KJ が書き換えていなければこのとおりに進める）
1. どこまで攻めるか: 「実際のレースに近い」程度。後ろの車は、自分のペースが前の車より速く、横に出て時間が得になる見込みがあれば、ブレーキで待たずに横へ出る。並んだら、取れないと分かるまでは引かない。取れないと分かったら、前の車の後ろへ戻る。追い抜きの数そのものを目標にはせず、下の「合格の基準」の順番待ち・一列・要らないブレーキで判定する。もっと激しく、またはもっと控えめにしたいときはこの行を書き換える。
2. 接触: 少しは増えてよい。既定は、接触の強さの合計（drive_review の score）が基準の 1.2 倍以内、100 kN を超える接触の件数が基準以下、スピン・リタイア・コース外の時間が基準以下。接触を増やしたくないときは「1.0 倍」に書き換える。
3. ラップタイム: レースの中のラップタイムは変わってよい（交通の流れが変わるため）。1台だけで走ったときの走り（他の車が近くにいないとき）はビット単位で変えない。車の速さ（spec、タイヤ、エンジン、空力）も変えない。
4. digest: 新しい走りは World のスイッチ（名前は Design Contract で決める。例 `set_racecraft_v2`）の後ろに作る。スイッチが切れている間、製品プリセットの digest 7件は全部一致すること。製品のプリセット（`Pb2Config::app`、`app_gt3`、`app_road`、`app_road_laps`）でスイッチを入れるのは段階 5 のあと、KJ が OK と言ったときだけで、そのとき digest は変わる（設計どおりの変化として新しい値を記録する）。
5. クラス: Formula、GT3、Road Sport の3クラスすべて、晴れと雨の両方を同じ仕組みで直す。クラス名・天候・車番・seed・コースの場所で分ける条件は作らない（今までの台帳と同じ決まり）。クラスごとに違ってよいのは、車の性能から計算される値だけ。
6. スタートの方式: 今の停止スタート（グリッド2列）のまま。ローリングスタートに変えない。
7. ラインのばらつき: ドライバーごとに、少しずつ違うラインの好み（ブレーキを始める位置、ターンインの横位置、立ち上がりの使い方を、コースの幅の中で ±0.5 m 程度、遅くならない範囲で）を持たせる。決め方は DriverModel の値と seed から（乱数は原因に作用させる、CLAUDE.md 5節の3）。全員が同じ1本のラインに戻るのをやめるため。要らなければ「なし」に書き換える。
8. 抜く源: 前の車のミスに加えて、ペースの差（車とドライバーの差、タイヤの新しさ、後流）でも抜けるようにする。2026-12-08 の KJ の決定「抜きを増やす源は前車のミス」と、以前の設計「直線で並ぶ抜き方 A は採らない」は、この作業では変える（KJ の今回の要望が「速いのにかわして抜かない」ため）。元のままにしたいときはこの行を書き換える。コーナーごとの抜きの目標（T3 ≥ 10 など）は前の決定どおり使わない。
9. 守る側: 1回だけ進路を変えて守ってよい（ブレーキを始めてから横へ動かない、並ばれたら相手の車1台分の幅を残す。今の room の規則 `room.rs` を使う）。DriverModel の `defending_skill`（今はどこにも使われていない）を守る強さに使う。
10. ドライバーの性格: `aggression`、`overtaking_skill`、`risk_tolerance`、`defending_skill`、`racecraft` を、横に出るかどうか・どこまで並ぶか・どのくらい守るかの判断に使う。同じ場面でも人によって違う判断になる。今の値（assets にある 24 人の値）は変えない。
11. 古いコード: 置き換えた古い判断（グリッドの固定距離の合流、StartYield、攻めの入口の条件など）は、スイッチが切れたときのために残す。消すのは KJ が新しい走りを製品で採用し、さらに消すことを言ったときだけ。
12. 止まり方: 各段階の終わりで止まって報告する。KJ が「止まらずに最後まで」と言ったら、段階 5 の終わりまで続け、段階 5 の終わりでだけ止まる（それでも製品の設定でスイッチを入れるのは KJ の OK のあと）。
13. ブルーフラッグ、ピット、黄旗、停止車・事故車をよける動き、チェッカー後の動きの決まりは変えない。新しい判断はそれらより優先度が低い（安全の制限は必ず残る）。
14. Formula の壁からの復帰（段階 1b）: 新しい走りのスイッチの後ろには置かず、今の走りの不具合の修正として直す（`rejoin.rs` が車体の位置を spec の `collision` の箱の中心から見るようにする）。そのため、復帰の動きが起きるレースだけ digest が変わってよい。変わったレースは、最初に違う tick が復帰の場面であることを確かめて記録する。スイッチの後ろに入れたいときはこの行を書き換える。
15. GT3 の遅れ: 当たり判定の箱を縮めたりずらしたりして速さを戻さない（KJ の決定 2026-12-25）。走りの判断で、当たり判定を実寸にする前（`4f60216c`）の 1周平均 89.14 秒の 0.3% 以内（89.41 秒以下）に戻すことを目標にする。

## 最初にすること（準備は自分で行う。KJ はこのプロンプトを貼るだけ）
1. 今開いているフォルダが Racing の作業ツリーか確かめる（`git remote -v` に github.com/oh12kj-dot/Racing があること）。違えば KJPC の中で Racing の作業ツリーを探して、そこで作業する。見つからなければ止まって、どのフォルダか KJ に聞く。
2. `git status` で、コミットしていない変更や途中のマージ・リベースがないか確かめる。あれば何も変えずに止まり、変更のあるファイルの一覧を KJ に報告する（消したり退避したりしない）。
3. `py -I tools/clean_workspaces.py check` を実行し、FAIL があれば CLAUDE.md の規則どおり容量を是正してから進める。
4. `git fetch origin` のあと、`git checkout -b driving-v2-<今日の日付 YYYYMMDD> origin/master` で作業用のブランチを作る（同じ名前があれば末尾に -2 などを付ける）。続けて `git fetch origin driving-prompt-2026-12-25` と `git checkout origin/driving-prompt-2026-12-25 -- docs/driving/` で、このプロンプトを作業ブランチに取り込み、最初のコミットにする。master へのマージ、master への push、配布版（dist/）やデスクトップのショートカットの変更はしない。作業ブランチを origin へ push するのは、KJ が言ったときだけ。
5. ほかのブランチ・作業ツリーで crates/sim-driver/、crates/sim-core/src/world.rs、crates/sim-session/src/lib.rs を変えていて、まだ master に入っていないものを探す（`git branch --no-merged origin/master`、`git worktree list`、各作業ツリーの `git status`）。特に 2026-12-25 の走行の調査（docs/race-driving-cause-ledger.md の「Opening traffic」の節の基点 `8e10f5e0` から先の試作）と、ADD4（`road-add4-*`）。取り込まずに、名前と変えているファイルを docs/driving/baseline.md に書き、報告で KJ に伝える。build/shared-driving-1225/ などに残っている計測の記録（JSON・CSV）は、読んで使ってよい（場面の再現と、前に否定された案を繰り返さないため）。
6. 市販車4台の追加（ADD4、GitHub の master `d13c63e9` に入っている）と GT3 の当たり判定の第2段（`7d3c4039`）が作業ブランチに入っていることを確かめ、baseline.md に書く。Road Sport は17車種。KJPC のローカルの master が GitHub の master より新しければ（push していない反映がある）、`git log origin/master..master` を baseline.md に書き、作業ブランチはローカルの master から作り直す（KJPC で配布版を作っているのはローカルの master のため）。どちらを使ったかを書く。
7. ビルド、テスト、レースの計測、集計、アプリのビルドと映像の書き出しは自分で行う。KJ に頼むのは、止まると書いたところと、映像を見る確認だけ。

## 最初に読むもの
1. CLAUDE.md、HANDOFF.md、TODO.md（特に「追い抜き」「後で」「ユーザーの判断待ち」「既知の失敗テスト」）、TESTING.md。このリポジトリには AGENTS.md がないので、CLAUDE.md をこの作業の規則として読み、守る。凍結範囲、CRITICAL の不変条件（5節）、座標系（6節）、テスト、stop rule（4節）、環境の落とし穴（py を使う、PowerShell 5.1、clean_workspaces など）は、このプロンプトより優先する。ただし Opus と Sonnet の役割分担は、下の「役割の読み替え」に従う。グローバル規則（~/.claude/CLAUDE.md）は読めなくてよい。
2. **docs/race-driving-cause-ledger.md（走行ロジックの原因台帳）を全部**と、docs/race-driving-stage2-research-20261225.md。既知の原因の ID（F1-START-01、F1-YIELD-02、F1-ENG-03、F1-HAZ-04、GT3-YIELD-01、ROAD-ABORT-01、ROAD-PATH-02、ROAD-PACE-03、ROAD-ENTRY-04 ほか）、不採用の案とその理由、使う seed と場面、測り方の落とし穴が書いてある。**前に否定された案（車間やブレーキを一律に緩める、早い固定の分岐、ローリングスタートへの変更、予測だけの得、相手の制限を外すだけ、など）を、何が違うかを書かずに繰り返さない。**
3. 追い抜きの設計と結果: docs/overtaking-v3-design.md、docs/overtaking-inventory.md、docs/overtaking-v3-realistic.md、docs/overtaking-v3-mechanism.md（実レースの抜きの起き方と実データとの比べ方）、docs/overtaking-v3-gap.md、docs/phase-5-overtaking.md、docs/predictive-safety.md。スタート: docs/phase-3-grid-spawn.md、docs/road-grid-shoulder.md、docs/road-grid-closure-witness.md、docs/gt3-launch-corridor.md。隊列: docs/rolling-queue-release.md、docs/rolling-queue-combined.md、docs/spectator-queue-release.md、docs/gt3-wet-side-queue.md。
4. 今の走行のコード（crates/sim-driver/src/、約5万行。全部読む必要はない。下の順で、判断の流れを追う）:
   - 全体: `lib.rs` の冒頭（4層 Perception → Decision → Planner → Controller、出力は ControlInput だけ）、`driver.rs` の `Driver::update` の流れ。
   - 見え方: `perception.rs`、`traffic_view.rs`（遅れと雑音つきの他車の見え方。ADR-0009: ドライバーは自分の見え方だけを使い、他のドライバーと共有しない）。
   - 追従: `interaction.rs`（前の車が「進路の上にいる」かの判定、車間の法則 `GapLaw`、安全の上限）、`predictive.rs`（前の車がどこでどのくらいブレーキするかの予測の上限）、`pace_decision.rs`（最後の速度の決定と、その原因の記録）、`braking.rs`。
   - 攻め: `engagement.rs`（Assess → Pressure → Attack → Alongside → Complete/Abort。`HeldUpWindow` は同じ前の車に5秒抑えられてから、`PRESSURE_ENTER_FRACTION` 50% など）、`attack.rs`（ブレーキ区間と横に出る側の幾何、Gate G）、`ownership.rs`（コーナーをどちらが取るかの予測）、`dive_limits.rs`、`hot_wide.rs`、`look.rs`。
   - 守り: `room.rs`（並ばれたら幅を残す、G1 の譲り）、`risk.rs`。
   - 横の経路: `lateral.rs`（`LateralPath` と持ち主 `PathOwner`、`LanePath`、`LaneMerge`、`SettlingPath` と割り込み）、`lateral_control.rs`、`planner.rs`（`OffsetPath`、`lane_merge_wanted`、`lane_trigger`、`extend_grid_lane`、`REJOIN_*`）。
   - スタート: `launch_line.rs` と `launch_line/`（ペアのグリッドからの最初の離れ方、肩の使い方）、`driver.rs` の `start_yield`（`START_V_YIELD_MPS` 以上で、ラインへ戻る途中に横切る相手へ譲る）と `start_merge_clear`、`green_preparation.rs`。
   - そのほか横を決めるもの: `yielding.rs`（ブルーフラッグの譲り）、`rejoin.rs`、`pit.rs`、`decision.rs`（回避 `AvoidanceRequest`、危険の判断）、`traffic_gate.rs`（Gate T）、`wet_room.rs`。
   - DriverModel: `model.rs`（`aggression`、`overtaking_skill`、`risk_tolerance`、`defending_skill` など。今どこで使われているかを grep で確かめる。`defending_skill` はどこからも使われていない）。
5. 世界の側: crates/sim-core/src/world.rs（`set_attack_ownership`、`set_follow_gap_fix`、`set_optimal_lines_enabled` などのスイッチの作り方）、crates/sim-core/src/racing_line.rs と baked のライン、crates/sim-session/src/lib.rs の `Pb2Config`（`pb2_current`、`app`、`app_gt3`、`app_road`、`app_road_laps`、`with_desktop_pits`）。アプリは `Pb2Config::app*` の設定で走る。
6. 当たり判定のあとの課題: TODO.md の「既知の失敗テスト」と「走行ロジックの改善」、docs/car-references/gt3/measurements/STAGE2-COLLISION.md（特に6節）、crates/sim-session/tests/formula_runoff.rs、crates/sim-session/tests/launch_shoulder.rs（600 m の「single file」の判定）、crates/sim-driver/src/rejoin.rs、assets/vehicles/*.spec.json の `collision`。
7. 測る道具: crates/sim-session/examples/collision_eval.rs（当たり判定の比較に使った道具。`collision_eval <gt3|road|formula> <最初の seed> <本数>` で1レース1行の CSV）、crates/sim-session/examples/drive_review.rs（同じ設定での走りの比較。1行のまとめ `m=... passes= slow= fastslow= hit= hitTicks= hard= peak= score= ...` と、CSV に車ごとの s、t、v、ペダル、`restriction`・`thSource`・`brSource`（ペダルを決めた原因）、`lead`、`attack` など）、diag_lap1_contacts.rs、straight_diag.rs、passes.rs、battle_diag.rs、tools/overtaking_*.py、tools/race_digest_wasm.mjs。drive_review の説明の文書 docs/driving-review.md はリポジトリに無いので、使い方はソースから読む。

## 作業の前に決めること（Design Contract）
- 段階 1 の終わりに、Design Contract を docs/driving/DESIGN-CONTRACT.md に書く。中身: 段階 1 の原因の表から何を直すか、新しい判断の形（下の「刷新の方向」を出発点に、段階 1 の証拠で決める）、スイッチの名前と範囲、変えないもの（下の「変えないもの」）、合格の基準（下の「合格の基準」をそのまま使い、段階ごとに当てはめる）、確かめ方、段階ごとの止まるところ。
- sim-driver は凍結クレートで、意味を変えるには Opus の設計判断が要る（CLAUDE.md 2節）。KJ の今回の依頼は、この Design Contract の範囲で sim-driver を変えてよいという指示として扱う。ただし Contract は下の「役割の読み替え」のとおり独立した点検を受けてから実装に入る。

## 刷新の方向（出発点。段階 1 の証拠で直してよい。直したら理由を Contract に書く）
今の走りでは、横の位置を決めるものがいくつもある（グリッドのレーンと固定距離の合流、StartYield、攻めの OffsetPath、譲り、復帰、回避、ピット）。それぞれが自分の条件で横の経路を持ち、ほかの経路の候補を止める（台帳の「Opening traffic」1番: 1区間の 206 回の判断がすべて「ブレーキだけの回避」と「登録済みのグリッドのレーン」で候補から外れた）。速度の上限も、選んでいない経路や古い相手の上で計算されることがある（ROAD-PATH-02、ROAD-ABORT-01）。考える形の例:
1. **横の位置取りを1か所で決める**: 10 Hz ごとに、各ドライバーが自分の遅れた見え方だけから、横の候補（今のまま・左・右、そして自分の好みのライン）を同じ物差しで比べる。物差しは「次のブレーキ区間の終わり（または数秒先）までに得られる時間」から「ほかの車とぶつかる見込み・コースの幅・車の限界」を引いたもの。候補の経路は、検査・速度の計画・操舵が**同じ車体の経路**を使う（ROAD-PATH-02 の教訓）。
2. **選んだ経路には持ち主と約束の時間を付ける**: 一度横に出たら、理由（相手が並んだ、取れないと分かった、危険）があるまで続ける。毎 tick ころころ変えない。ほかの持ち主（回避、ブルーフラッグ、ピット）は優先度で上書きできるが、通常の合流が下の経路を勝手に変えない（台帳「Opening traffic」2番）。
3. **ブレーキの前に横を考える**: 前の車に詰まったとき、速度を落とす前に、横に出れば落とさずに済むかを比べる。速度の上限は、自分が実際に走る経路の上にいる車だけで決める（進路の上にいない車は速度を縛らない。`interaction.rs` の今の原則と同じ）。
4. **スタートで同じラインへ寄せる力を弱める**: 固定の距離で共通の理想ラインへ合流するのをやめ、合流は「前が空いていて、合流した方が速い」ときだけにする（F1-START-01）。1周目は、ほかの車がいる間、自分のレーンや外のラインを使ってよい。
5. **攻めの入口を短くする**: 同じ前の車に5秒抑えられてから攻める（`HeldUpWindow`）、後流で空気抵抗が3%以上下がってから、などの入口の条件は、ペースの差がはっきりしているときは待たない。ただし、遅れた見え方では相手がまだ速く見えることがある（F1-ENG-03）ので、見え方の遅れを正しく扱う。
6. **ドライバーごとの違い**: 「KJ が決めること」の7・9・10。
7. **CRITICAL の不変条件を守る**: 出力は ControlInput だけ、乱数は原因にだけ、Rng::derive は update の中で呼ばない、位置は連続量 s、固定刻み、sim-core を知らない。

## 変えないもの
- CLAUDE.md 5節の CRITICAL の不変条件と6節の座標系。ADR-0009（ドライバーは自分の見え方だけを使う。分析用の全車の記録をドライバーに渡さない）。
- crates/sim-vehicle/**（物理、タイヤ、エンジン、当たり判定）と assets/vehicles/*.spec.json（`collision` の箱を含む。KJ の決定 2026-12-25）、コース、ライン（baked の基準ライン、ダイブの限界）。直すのは走りの判断で、車の速さではない。ラインのばらつき（「KJ が決めること」の7）は、基準ラインからのずれとしてドライバー側で持ち、baked のラインは変えない。
- スイッチが切れているときの走り（digest 7件が全部一致）と、他の車がいないときの1台の走り（ビット単位で一致）。
- ブルーフラッグ、ピット、旗、事故・停止車の回避、チェッカー後の動き。
- ネイティブ ABI（sim_ffi.h、SimRaceSetup の形）。新しいスイッチをアプリから試すときは、ABI を変えずに、プリセットの中で入れた候補のパッケージを作る（下の段階 5）。
- 実況・会場・カメラ・見た目のコード。

## 役割の読み替え（CLAUDE.md の Opus・Sonnet の役割）
- 「Opus の Design Contract を先に確定する」→ 段階 1 で自分で書き、実装の前に**独立した点検**を受ける。Claude Code なら Opus のサブエージェントに、Codex なら別のセッションかサブエージェントに、Contract・原因の表・変えないものを渡して APPROVED / APPROVED WITH NOTES / REJECTED で答えてもらう。本当の Opus が使えないときはそう書く（以前の作業と同じ）。REJECTED なら直して点検を受け直す。
- 「Sonnet が実装する」→ この作業をしている自分が実装する。
- 「実装後に1回の bounded Opus audit」→ 段階 2〜4 のそれぞれの終わりと段階 5 で、差分と証拠を同じ独立した点検に渡す。
- stop rule の「Opus が次の修正を決めて事前登録する」→ 不合格の原因の証拠（どの場面・どの車・どの制限が速度を決めたか）を取り、次の修正を docs/driving/notes.md に先に書いてから直す。同じ基準で2回不合格になったら、次の修正の前に設計全体を見直して notes.md に書く。同じ段階で5回直しても合格しなければ、そこで止めて KJ に報告する。
- 合格の基準を緩めるとき、不合格のまま受け入れるとき、Contract や「変えないもの」の外に及ぶ修正（sim-vehicle、物理、ライン、ABI など）が要るときは、自分で決めずに止まって KJ に聞く。

## 段階 0（何も変える前に測る。KJ の確認を待たずにしてよい）
結果は target/driving/baseline/ に置き、要点を docs/driving/baseline.md に書く。
1. `cargo test --release` を流し、失敗したテスト名と、それが TODO.md に登録済みの既知の失敗（`paired_handover_keeps_a_real_shoulder_open` と `formula_narrow_outward_wall_can_recover_when_clear`）かどうかを記録する。paired_handover は、どちらの失敗の内容（激しい接触か、600 m の一列か）かも書く。CI の `cargo fmt --check` が crates/sim-session/src/lib.rs で赤なら、それも書く（この作業で直してよい。直すならコミットを分け、書式だけの変更であることを確かめる）。
2. 製品プリセットの digest を取る。下のプログラムを crates/sim-session/examples/audit_digest.rs として置き（コミットしない。最後に消す）、`cargo run --release -p sim-session --example audit_digest -- <case> <ticks>` を case と ticks の組 legacy 9000、app5 30000、gt3_5 30000、gt3_5_rain 30000、gt3_8 48000、road 30000、road_rain 30000 で実行して記録する。gt3_5 は2回流して同じ値になることも確かめる。
   ---- audit_digest.rs ここから ----
   use sim_session::{Pb2Config, RaceSession, StrategyArm};
   use std::collections::hash_map::DefaultHasher;
   use std::hash::{Hash, Hasher};
   const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
   const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
   const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
   fn main() {
       let a: Vec<String> = std::env::args().collect();
       let case = a.get(1).map(String::as_str).unwrap_or("app5");
       let ticks: u64 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(9000);
       let seed = 0x6C0A_0051u64;
       let mut cfg = match case {
           "legacy" => Pb2Config::default(),
           "app5" => Pb2Config::app(true, 5).with_desktop_pits(),
           "gt3_5" | "gt3_5_rain" => Pb2Config::app_gt3(true, 5).with_desktop_pits(),
           "gt3_8" => Pb2Config::app_gt3(true, 8).with_desktop_pits(),
           "road" | "road_rain" => Pb2Config::app_road(),
           c => panic!("unknown case {c}"),
       };
       if case.ends_with("rain") {
           cfg.surface_condition = sim_track::surface::SurfaceCondition::LightRainWithWets;
       }
       let mut race = RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, &cfg).expect("race");
       let mut h = DefaultHasher::new();
       let mut done = 0u64;
       while done < ticks { race.step(300); done += 300; format!("{:?}", race.car_status()).hash(&mut h); }
       format!("{:?}", race.passes()).hash(&mut h);
       println!("case {case} ticks {ticks} digest {:016x} passes {}", h.finish(), race.passes().len());
   }
   ---- ここまで ----
   今の master の API と合わずにビルドできなければ、意味を変えずに直し、直した点を baseline.md に書く。
3. 症状を数える道具を作る（これは製品の走りを変えないので段階 0 でしてよい。コミットを分ける）:
   - drive_review に、雨をどのクラスにも付けられる形（例: モード F5W・G5W・R5W。今は GT3 の W5/W8 だけ）を足す。今のモードの出力は変えない。
   - drive_review の CSV（`CSV_STEP` 6 で 10 Hz）を読む集計 tools/driving_metrics.py を、numpy と標準ライブラリだけで作る（numpy がなければ標準ライブラリだけで書く。パッケージは入れない）。足りない列（ペースから見た自由な速度、車体の幅と長さなど）があれば、drive_review の CSV に列を足す（既存の列の意味と順番は変えない）。数えるもの（定義は baseline.md にそのまま書き、あとで変えない）:
     - **M1 一列度**: 1周目の s = 300・500・700・900・1000 m と、各周の主なブレーキ区間の始まりで、そこを通った車の横位置 t を集め、いちばん多くの車が入る幅 1.5 m の帯の台数（台帳の「横幅1.5m内集中」と同じ）。あわせて、横位置の広がり（標準偏差）と、使われた帯の数。
     - **M2 順番待ち**: 前の車との差が 1.0 秒以内に続く車が3台以上つながった「列」の中にいた時間（台・秒）のうち、後ろの車の自由な速度（ペースから見たその場所の速度）が前の車の実際の速度より 2 m/s 以上速い状態が5秒以上続いたもの。あわせて「速いのに抜きにいかない」時間: 後ろの車の方が速い状態が10秒以上続き、その間に横に出る・並ぶ・攻めの段階に入ることが一度もなかった件数と時間。
     - **M3 要らないブレーキ**: ブレーキ 10% 以上の区間のうち、ペダルを決めた原因（`brSource`・`restriction`）が他の車なのに、そのあと 2 秒間に実際に自分が通った経路（車体の幅 + 0.3 m）の上に、どの車の車体も入らなかったもの（あとから見て、どの車のためにも要らなかったブレーキ）の件数・合計時間・失った速度。あわせて drive_review の fastslow（速い区間で 60 km/h 未満の台・秒）と、台帳の「同一地点・同じ車の低速群」（25〜80 km/h、自由速度 100 超、3台以上、1秒持続、ピット除外）。
     - **M4 スタートの混戦**: スイッチの前後で同じ定義で、青信号から60秒の間に横に並んでいた時間（縦に車1台分以内で重なり、横の間隔が車体の端どうしで 0〜1.5 m の組の台組・秒）、1周目の順位の入れ替わり（グリッドの順位と1周目の終わりの順位の差の絶対値の合計）、1コーナーのブレーキの始まりで使われた横の帯の数。
     - **M5 抜き**: 持続した抜き（車体を抜き切って1秒以上、5秒以上その順位を保った）の数、並びかけた回数と、そのうち抜き切った割合、抜いた場所の分布（コーナー名ごと。ヘアピンだけに偏っていないか）、ペースの差で抜いたものとミスのあとの抜きの区別（できる範囲で）。
     - **安全**: drive_review の hit、hitTicks、hard、peak、score、off（コース外）、spin、stuck、dnf、bad（違法なピット）、完走と規定のピット。100 kN を超える接触の件数。
     - **流れ**: 先頭と最後尾のゴール時刻、レースの中のラップタイムの中央値。
   - 道具が正しく数えるか、台帳に書かれた場面（たとえば R5/42 #6、F5/137 #23→#22、GT3 晴れ G5/8 の #2）で数え、台帳の記述と合うか確かめる。合わなければ定義か道具を直す（定義を直したら理由を書く）。
4. 今の走りを測る（基準）。モードと seed:
   - 5周: F5・F5W・G5・G5W（=W5）・R5・R5W、seed 8、42、137、12345、66231、88579、9317、20261219 の8本ずつ（48レース）。
   - 8周（ピットあり）: F8・G8・R8、seed 42、66231、20261219（9レース）。
   - 1レース全部（全車ゴールまで）。CSV は 10 Hz。レースは並べて走らせてよい（PC のコア数に合わせる）。置き場所は target/driving/baseline/<mode>/<seed>/。
   - 実際のレースと比べる目安（報告だけ）: docs/overtaking-v3-mechanism.md と HANDOFF.md の「実データとの区間比較」（接近区間の順位逆転は今 12.0%、VIR の資料 4.9%）を同じ方法で取る。
   - 当たり判定の比較と同じ測り方: `collision_eval gt3 836 40`、`collision_eval road 836 40`、`collision_eval formula 836 10`（seed の範囲は STAGE2-COLLISION.md の6節に合わせる。違えばそちらに合わせて書く）。1周平均、「2〜5周目に5台以上がまとめて3秒を超えて失う出来事」の回数と失った合計、動けない車、リタイア、接触、追い越しを表にする。STAGE2-COLLISION.md の数字と合うか確かめる（合わなければ理由を調べて書く）。GT3 の「まとめて失う出来事」は1件ずつ、先頭でもたついた車と、そのときペダルを決めた原因（段階 1 の分類）を出す。
5. ばらつきの大きさ（プラセボ）: 走りの判断に意味のない小さな揺らし（たとえば1台の最初の判断を 1 tick 遅らせる。製品には入れない試験用の変更）を入れた腕を、同じ 48 レースで走らせ、M1〜M5 と安全の数字がどれだけ動くかを測る。このレースは小さな違いで大きく変わるので、改善と呼べるのは、この揺らしの幅を超えて動いたときだけ（台帳の「プラセボでも総抜きは 126→117 と動く」）。
6. 1台だけの走り: 各クラス・晴れと雨で、他の車がいない1台の5周の記録（全 tick の状態のハッシュ）を取る。新しい走りでもビット単位で一致させる基準にする。
7. 性能: sim の 24台のレースの CPU 時間（1 tick あたり、同じ順番を ABBA で入れ替えて3回ずつの中央値。台帳の測り方に合わせる）。
8. 今の走りを見る映像: アプリの Shipping 版（今の配布版と同じ master のビルド。tools/ue_build/ の手順、HANDOFF.md の注意に従う。パッケージは target/app1/package_Shipping_* に置き、dist/ には置かない）で、Road Sport・GT3・Formula それぞれ seed 42 の、スタートから1周目の終わりまでと、レースの中盤の2分を、自動中継で録画する（録画は ffmpeg の ddagrab。HANDOFF.md）。target/driving/video/baseline/ に置く。KJ があとで比べるため。

## 段階 1（原因を数える → Design Contract → 止まって報告）
1. 段階 0 の M2・M3・M4 の1件ごとに、その減速・その列・その「並ばない」を決めたものを、CSV の原因の列と、必要なら試験用の記録（`OWN_DIAG` などの今ある診断のスイッチ、または非介入の記録を足す。記録はドライバーの判断に戻さない。足したら、記録ありとなしで全 tick が一致することを確かめる）で分類し、原因ごとの件数・時間の表を作る。少なくとも次を分ける:
   - 進路の上に本当に車がいた（要るブレーキ）／見え方の遅れで、まだ近く見えた／選んでいない経路や古い相手で上限が決まった／StartYield／グリッドのレーンの合流／攻めの中止（EngagementAbort）／回避（ブレーキだけの回避）／予測の上限（predictive）／ブルーフラッグ・ピット・旗。
   - 「横に出なかった」理由: 攻めの入口に入らなかった（HeldUpWindow の5秒、後流の条件、Pressure の割合）／入ったが Gate G・Gate T・ブレーキ区間の条件で断られた／ほかの持ち主の経路が横を持っていた／そもそも横の候補を比べる仕組みがない場面（直線、コーナーの立ち上がり）。
2. 台帳の既知の原因 ID と対応を付ける（同じものは ID を書き、新しいものは新しい ID を付けて台帳に足す。台帳の書き方の決まり（「使い方」の節）に従う）。
3. 表から、どの原因が M1〜M4 の多くを占めるかを書き、それを土台に「刷新の方向」を具体的な Design Contract にする。前に否定された案と何が違うかを Contract に書く。
4. Contract を独立した点検に出し、APPROVED（または WITH NOTES）を得る。
5. **ここで止まって KJ に報告する**（下の「報告に書くこと」）。実装は KJ が続けるよう言ってから。

## 段階 1b（Formula の壁からの復帰。KJ が段階 1 の報告のあと続けるよう言ってから）
1. `cargo test --release -p sim-session --test formula_runoff` で失敗を再現し、25通りのうち何通りで後退が始まらないか・1回で止まるかを分ける。
2. `rejoin.rs` で、車体の位置を重心ではなく spec の `collision` の箱（中心のずれと大きさ）から見るように直す。車が知ってよいのは自分の車体の寸法だけで、他の車の箱は今までどおり見え方から。修正は「KJ が決めること」の14のとおり、スイッチの後ろには置かない。修正前に、どの式（`margin`、`shoulder`、後退の判定）を変えるかを notes.md に書く。
3. 確かめ: formula_runoff の全テストが合格（25通り中、当たり判定を変える前と同じ25回の成功が目標。下回ったら止まって報告）。GT3・一般車・Formula の箱でも同じ形の場面（鼻先・尻を壁に当てて止まる）を単体テストで足し、符号を逆にすると不合格になることを確かめる。digest 7件のうち変わったものは、最初に違う tick が復帰の場面であることを確かめる。`collision_eval` の3クラスで、動けない車とリタイアが減るか、増えないか。
4. 独立した点検を受け、止まって報告する。

## 段階 2〜4（実装。どれもスイッチの後ろ）
- 段階 2 スタートと1周目: グリッドからの合流（固定距離の合流、StartYield、ラインへ寄せる力）を、Contract の新しい判断に置き換える。ラインのばらつき（「KJ が決めること」の7）もここで入れる。主に見る数字: M1（1周目）、M4、M3 のうち1周目、安全。
- 段階 3 追従と横に出る判断: ブレーキの前に横を比べる、速度の上限は自分が実際に走る経路の上の車だけで決める、選んだ経路の持ち主と約束。主に見る数字: M2、M3、M1（2周目以降）、安全、GT3 の1周平均と「まとめて失う出来事」（`collision_eval gt3` の40レース）。
- 段階 2 では、`paired_handover_keeps_a_real_shoulder_open` の場面（seed 40493・road supra・app_road）をスイッチありで走らせ、600 m の帯が 19 台以下になるか、tick 1245 の接触の形が出ないかも見る。製品のプリセットはスイッチを切ったままなので、テスト自体はこの時点では変わらない（スイッチを製品で入れたときに合格することを段階 5 で確かめる）。
- 段階 4 抜く・守る・性格: 攻めの入口、並んでからの判断、取れないと分かったときの戻り方、守り（1回の進路変更、room、defending_skill）、性格の値。主に見る数字: M5、M2 の「速いのに抜きにいかない」、安全。
- 各段階で、変えたら段階 0 と同じ 48 レース（5周）と、変えた部分に関わる台帳の固定の場面を走らせ、スイッチなし（基準）・プラセボ・スイッチありを並べて判定する。8周の9レースは段階 3 と段階 5 で走らせる。
- 単体テスト: 新しい判断の部品ごとに、crates/sim-driver の今のテストの書き方（運動学のプラントや手組みの状態）でテストを足す。sim-core の閉ループのテスト（tests/）にも、台帳の固定の場面を再現するテストを足す（スイッチありで、前に止まっていた場面で横に出られる・要らないブレーキがない・接触しない）。
- 各段階の終わりで、独立した点検（「役割の読み替え」）を受け、**止まって KJ に報告する**。報告には、その段階の映像（段階 0 の8番と同じ場面、スイッチあり。スイッチありのアプリは、プリセットでスイッチを入れた候補のビルドを target/app1/package_Shipping_* に作って録る。dist/ とショートカットは変えない）を付ける。

## 合格の基準（段階 5 で全部、段階 2〜4 はその段階の主な数字と安全）
判定は 48 レース（5周）の中央値で、基準（スイッチなし）との差がプラセボの揺れの幅を超え、かつ 8 seed のうち6本以上で同じ向きに動いたときに「動いた」とする。
| 項目 | 合格の線 |
|---|---|
| M1 一列度（1周目の 700・900・1000 m の帯の最大台数） | 基準の中央値から 30% 以上減る |
| M2 順番待ち（台・秒） | 50% 以上減る |
| M2 速いのに抜きにいかない（件数） | 50% 以上減る |
| M3 要らないブレーキ（件数と合計時間） | どちらも 70% 以上減る。fastslow と低速群も減る（増えない） |
| M4 スタートの混戦（60秒の横並びの台組・秒、1周目の順位の入れ替わり） | どちらも 50% 以上増える |
| M5 持続した抜き | 増える。ただし基準の 2.5 倍を超えたら「ピンボール」として報告し、KJ に聞く。ヘアピン以外の場所の割合が増える |
| 安全 | 接触の score は基準の 1.2 倍以内、100 kN 超の接触は基準以下、スピン・リタイア・コース外・違法なピット・止まった車の連鎖は基準以下（「KJ が決めること」の2） |
| GT3 の遅れ（`collision_eval gt3`、40レース） | 1周平均が 89.41 秒以下（当たり判定を変える前の 89.14 秒の 0.3% 以内）。「2〜5周目に5台以上がまとめて3秒を超えて失う出来事」が30レースで 12回以下。動けない車 0台 |
| Formula の復帰（段階 1b） | `formula_narrow_outward_wall_can_recover_when_clear` が合格。formula_runoff の全テストが合格 |
| 一般車のリタイアと動けない車（`collision_eval road`、40レース） | リタイア 3台以下、動けない車 2台以下（当たり判定を変える前の数）。届かなければ原因の内訳を報告し、KJ に聞く |
| 一列のテスト | 製品でスイッチを入れた版で `paired_handover_keeps_a_real_shoulder_open` が合格（600 m の帯 19 台以下、激しい接触なし） |
| 完走 | 全レースで全車が完走（基準でリタイアのある seed はその台数以下）、8周は全車が規定のピットを済ませる |
| 変えないもの | スイッチなしの digest 7件が一致、1台だけの走りがビット単位で一致、同じ seed を2回走らせて一致、WASM とネイティブの digest が一致（tools/race_digest_wasm.mjs）、cargo test に新しい失敗がない |
| 性能 | sim の CPU 時間が 1 tick あたり基準の 1.15 倍以内（超えたら報告して KJ に聞く） |
| 実データの目安（報告だけ） | 接近区間の順位逆転の割合、車間の分布を基準と並べる |
基準を緩めない。不合格の行を残したまま進めたいときは止まって KJ に聞く。

## 段階 5（全体の確認 → 止まって報告）
1. 48 レース＋8周の9レース、台帳の固定の場面すべて、プラセボを、スイッチなし・スイッチありで走らせ、上の表を全部埋める。
2. digest 7件（スイッチなし）、1台の走り、決定性（2回）、WASM、cargo test、性能。
3. スイッチありのアプリ（候補のパッケージ）で、3クラス・晴れと雨の1周目と中盤を録画し、段階 0 の映像と並べて target/driving/video/compare/ に置く。カメラのディレクターと実況が壊れていないか（抜きが映る、実況が言う）も見る。
4. 独立した点検（bounded audit）。
5. **止まって KJ に報告する。** KJ が「製品で使う」と言ったら、製品のプリセットでスイッチを入れるコミットを分けて作り、digest の新しい値を記録する。master へのマージ、push、配布版への反映（tools/ue_build/reflect_to_desktop.ps1）は、KJ がそれぞれ言ったときだけ。

## 記録
- docs/driving/baseline.md（段階 0）、docs/driving/causes.md（段階 1 の原因の表）、docs/driving/DESIGN-CONTRACT.md、docs/driving/notes.md（段階ごとの試したこと・数字・不合格と次の修正）、docs/driving/results.md（合格の表）。
- 新しく分かった原因と否定された案は docs/race-driving-cause-ledger.md にも書く（台帳の「使い方」の決まりどおり、否定された条件は消さない）。
- HANDOFF.md の先頭に、この作業の節を短く足す（ブランチ、スイッチの名前、今の段階、KJ の判断待ち）。TODO.md の「追い抜き」「後で」の関係する行に、この作業への参照を足す。
- 大きな CSV・映像は target/ に置き、git に入れない。数字の要約だけを docs に書く。
- 最後に crates/sim-session/examples/audit_digest.rs と、プラセボの試験用の変更を消したこと（または製品で使われないことを確かめたこと）。

## 報告に書くこと（止まるたびに。日本語で、最初の文に結論）
- 今どの段階か、合格したか（表の行ごとに、基準・スイッチあり・プラセボの幅）。不合格の行と、緩めた基準はないこと。
- 症状ごとに何が変わったか（一列、順番待ち、要らないブレーキ、スタートの混戦、かわして抜く）を、数字と映像のファイル名で。
- 当たり判定のあとの課題（GT3 の1周平均と「まとめて失う出来事」、Formula の復帰、一般車のリタイアと動けない車）が今どうか。TODO.md の「走行ロジックの改善」と「既知の失敗テスト」の行を、結果に合わせて更新したか。
- 段階 1 では: 原因の表の上位と、それに対する Design Contract の要点、独立した点検の結論、前に否定された案と何が違うか。
- 安全（接触、スピン、完走、ピット）と、性能。
- digest がスイッチなしで一致したか。cargo test の結果（失敗したテスト名と既知かどうか）。
- 「KJ が決めること」のうち、結果を見て KJ が変えたくなりそうなもの（たとえば接触が 1.2 倍に近い、抜きが多すぎる・少なすぎる、ラップタイムが大きく変わった）。
- KJ が見るもの: 映像の場所（target/driving/video/）と、見るときに注目する場面（何周目・何秒・何号車）。
- master に入っていない、ほかの走行の作業（最初にすることの5番）と、ADD4・音の作業との順番。
