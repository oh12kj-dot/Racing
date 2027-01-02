# ピット入口の追突を直すプロンプト（ハヤカゼで並んで呼ばれた 2 台がぶつかる件と、青山の Road のピット前の詰まり）

2027-01-02 作成。KJ の依頼「作って」（ハヤカゼのピット入口で起きた追突を直すプロンプト）。Claude Code、Codex、そのほかのコーディング用 AI のどれに貼っても同じように動く共通版。このプロンプト自体はまだ実行していない。調べたのは origin/master `1b7daa74`。

## これは何か
master の `docs/strategy/2027-01-02/course-values.md` の最後の節に、ハヤカゼ（GT3 24 台 15 周、seed 7、作戦オン）で car 21 が 9 周目のピット進入の手前（s 4710 m）で car 19 にぶつかり（76 kN）、コースの外に出たまま戻れずリタイアした、と書いてある。「走りの側の問題で、この変更では直していない」。

このプロンプトは、KJPC の AI にこれを原因から直させる。直すのは、ピットに呼ばれてから入口を過ぎるまでの走りと呼び方だけ。青山の結果は、既定では 1 ビットも変えない（変えるかどうかは KJ が決める。下の「渡す前に KJ が決めること」の 1）。

## 調べて分かったこと（2027-01-02、クラウドで再現して確かめた）
同じ条件（`setup_probe class=gt3 laps=15 n=24 seed=7 strategy=1 track=hayakaze_speedway log=1 until_s=800`）をクラウドで走らせ、同じ場面が同じ時刻に起きた（約 5 分、4 コア）。場面の記録は `docs/pit-entry/cloud-repro-hayakaze-gt3-seed7.csv`（car 19・21・23、t 785〜797 秒、列は log.csv と同じ。`q` は線からの横のずれ、`pit` は 1 が呼ばれている、2 がレーンの中）。

**記録で確かめたこと（事実）**
1. 呼ばれる前、car 21 は car 19 の横（q −4.4 m、5〜6 m 後ろ）を 62 m/s で並んで走っていた（追い抜きの途中）。
2. 2 台は s 4603〜4604 m、同じ 0.1 秒の中で一緒に呼ばれた（コースの規則の `pit_call_s` 4600 m）。
3. 呼ばれた直後から car 21 は横のずれを −4.4 → −1.8 m へ縮め、car 19 のいる線へ寄った。2 台とも 62 → 46 m/s へ同じくらいの強さで減速しており、**速さの差での追突ではない**（当たった時 46.3 と 46.1 m/s）。当たった時の前後の差 4.4 m、横の差 2.0 m。斜め後ろからの接触。
4. 当たったあと car 21 は左へ外れ（4770 m でコースの外）、入口の道（長さ 59 m）に遅れて着いて、右へ大きく切りすぎ、q +33 m（ピットの車庫の前の縁より外）まで出て止まった。これがリタイアの直接の理由。
5. その途中、呼ばれていない car 23 が、入口の手前（s 4843 m）で遅い car 21 に後ろから当たった（158 kN）。
6. 別に、呼ばれていない car 14 と car 20 が 6 周目に、入口の始まり（s 4818〜4822 m、q +6.6〜7.4 m）でコースの外と数えられた。原因は見ていない。

**コードで確かめたこと**
- `crates/sim-driver/src/driver.rs` 1958〜1972 行の `own_room`: 呼ばれた車（`pit_cmd` がある）は、横の車に空ける幅を道幅の割合で持つ走り（racecraft の room）を切り、横の固定のずれに変わる。例外は `pit_call_keeps_room`（471 行、設定 4094 行 `set_pit_call_keeps_room`）が入っていて、まだ入口の前（`crate::pit::before_the_entry`、`crates/sim-driver/src/pit.rs` 134 行）にいるとき。
- そのスイッチを入れる所は `World::use_road_share_until_pit_entry_for_field`（`crates/sim-core/src/world.rs` 1836〜1842 行）で、呼んでいるのは混走の `crates/sim-session/src/mixed.rs` 564 行だけ。**1 クラスのレース（`crates/sim-session/src/lib.rs` の `build`、2020 行から。2370〜2420 行の場の設定の所）では入っていない。** ハヤカゼのこのレースは GT3 だけなので切れていた。
- これは 2026-12-28 に青山の混走で同じ形（呼ばれた車が横のずれを残してはみ出す）を直したときのスイッチ（`docs/race-setup/2026-12-27/06-stage4-measurements.md` の 5 回目）。そのときの記録に「24 台の Road だけの 8 周のレースでも、停車の前後の周に 1 レース 3〜5 回ある」とあり、1 クラスの Road のピット前のはみ出しは直したと書かれていない。朝の報告にあった「青山の Road のピットの詰まり」はこれ。

**コードとデータから考えたこと（この場面の原因だとは確かめていない）**
- 呼ぶ場所がピットの減速の区間の中にある。`PitLaneDef::cap_at`（`crates/sim-track/src/pit.rs` 122〜130 行、`ENTRY_RAMP_M` 300 m は 8 行）の減速の坂は、制限区間の 20 m 手前からさらに 300 m 前で始まる。呼ばれた車はその瞬間にピットの線と速さの線（`World::enable_pit_lane`、world.rs 1031〜1096 行、1039 行の `cap`）に切り替わる（2645〜2735 行）。world.rs 1113 行の説明は「呼ぶのは道の前、両方の線が一致する所で」。

  | コース | 呼ぶ所〜ゲートの終わり | 減速の坂の始まり | 入口の始まり | 入口の道の長さ |
  |---|---|---|---|---|
  | 青山 | 3300〜3500 | 3460 | 3660 | 120 m |
  | ハヤカゼ | 4600〜4800 | **4562** | 4823 | 59 m |
  | 葛 | 3000〜3200 | **2962** | 3223 | 59 m |
  | 灯町 | 2700〜2900 | **2662** | 2923 | 59 m |
  | 山彦 | 3800〜4000 | **3766** | 4027 | 59 m |

  新しい 4 コースは、どれも呼ぶ所が坂の始まりより 34〜38 m あと。ゲート（`CALL_GATE_M` 200 m、`crates/sim-race/src/pit.rs` 29 行）の終わりでは、入口まで 23〜27 m しかない。この場面では呼ばれた時 62 m/s で、その所の坂の上限（約 65 m/s）より遅かったので、急な減速は起きていない。ハヤカゼの最高速は 72.6 m/s なので、もっと速い車が呼ばれると、その瞬間に上限より速い（ブレーキが強く要る）ことになる。作戦の早い呼び出し（lib.rs 840 行 `advance_for_strategy`、`team_strategy_v2.rs` 477〜479 行、`team_pit.rs` 293・358 行の `call_for_team_strategy`）はゲートの中のどこでも呼べる。
- 入口の道が短い。新しい 4 コースは 59 m で横に 11.5 m（6.5 → 18 m）動く。青山は 120 m で 9 m。入口に遅れて、線から離れて着いた車（この場面の car 21）は切りすぎやすい。
- 並んだ 2 台を同じ瞬間に呼ぶ。race control（`crates/sim-race/src/pit.rs` 540 行の `if due && d_call <= CALL_GATE_M`）は、ほかの呼ばれた車が近くにいても呼ぶ。早い呼び出しの `advance_for_strategy`（lib.rs 829〜840 行）だけは 70 m 以内に呼ばれた車がいれば呼ばない。2026-12-28 に混走で試した「隣に車がいる間は呼ばない」は、はみ出しが減らず戻した（同じ文書の 3 回目）。

## 走っている作業との関係と、貼る時期
- **セーフティカー #95（KJPC で作業中）**: `crates/sim-session/src/lib.rs`（PitWiring、ピットの期限を止める所）、`crates/sim-race/src/pit.rs`、`incidents.rs`、`world.rs` を変える。このプロンプトも `lib.rs`（2370〜2420 行の場の設定、807〜903 行の呼び出しの所）と、候補によっては `sim-race/src/pit.rs` を変える。**第0段（調べて測るだけ）は今すぐ並べてよい。第1段から先は #95 が master に入ってから**（同じファイルの同じ辺り）。
- **ピットの作業員 #104（KJPC で作業中）**: UE の作業員の体と動き。このプロンプトは Rust とコースの規則のデータだけなので、どの段も並べてよい。ただし、ピットに入る車の順番や時刻が変わるので、#104 が画面の比べに使う記録の場面は、このプロンプトが master に入る前と後で違う。#104 の比べはどちらか一方でそろえる。
- **ハヤカゼの会場 #111（次に貼る予定）**: UE の見た目だけ。このプロンプトは既定ではピットの形（`*.pit.json`）を変えないので並べてよい。入口の道を長くする案（KJ が決めること 4）を選んだときだけ、ピットの見た目とぶつかるので #111 のあとにする。
- **時刻と天気 #97、チーム代表 #107、メカニカルトラブル #106**: まだ貼っていない。どれも `lib.rs` を変えるので、同時には走らせない。
- CPU: 第0段と第2段は 24 台のレースを何度か走らせる。ほかのセッションが速さを測っている間は避ける（このプロンプトは速さではなく回数を測るので、遅くなるだけで結果は変わらない）。

## 渡し方
1. KJPC で、使うコーディング用 AI を Racing のいつものフォルダ（`C:\AI\App_Dev\Racing`）で起動する。AI は自分で作業フォルダを作り、そこで作業する（本体のフォルダのブランチは切り替えない）。
2. 下の「プロンプト」の節の中身（```text から ``` の間）を最初のメッセージとして貼る。貼り付け用のファイル（PIT-ENTRY-prompt.txt）は同じ中身。1 行で渡すときは「git fetch origin pit-entry-fix-prompt-2027-01-02 して、git show origin/pit-entry-fix-prompt-2027-01-02:docs/pit-entry/PIT-ENTRY-PROMPT.md の「プロンプト」の節を読み、そのとおりに進めて。止まらずに最後まで。」
3. 「止まらずに最後まで」と書けば、見せるための停止は無く第4段まで進む（凍結クレート、ダイジェストの変化、測った値が合わない、10 分を超える確認のときだけ止まる）。

## 渡す前に KJ が決めること（決めなければプロンプトの中の既定で進む）
1. 青山: 既定は **1 ビットも変えない**。直しは、コースの規則のファイル（`*.rules.json`）に新しい項目があるコースだけで効き、青山の規則のファイルは触らない。別案: 青山でも入れる（1 クラスの Road のピット前のはみ出しも直るはず。製品のダイジェストが変わるので、その段で止まって KJ の「はい」を待つ）。
2. 直しの順番と、どこまで足すか（既定）: A（呼ばれても入口まで道幅の割合で場所を空ける、既にある仕組みを 1 クラスにも）→ 足りなければ B（並んだ車を同じ瞬間に呼ばない）→ C（呼ぶ所を減速の坂より前へ、新しい 4 コースのデータだけ）。合格したらそこで足すのをやめる。C は、第0段で「呼ばれた瞬間の速さが、ピットの速さの線より 1 m/s 以上速い」呼び出しが 1 回でもあれば、合格していても入れる。
3. 合格の基準（既定）: 下の「合格の基準」のとおり。ピットに向かう車どうしの接触とはみ出しが 0、呼ばれていない車の入口でのはみ出しも今より増えない、全車が窓の中で停車する。
4. 入口の道を長くする（`*.pit.json` の `entry_start_s` を前へ）: 既定は **しない**（UE のピットの見た目と会場の作業に響く）。A〜C で合格しないときは、案と影響を書いて止まる。
5. `sim-driver` の変更: 既定は **しない**（A〜C は sim-session、sim-race、コースのデータだけで作れる）。要るときは止まって KJ の「はい」を待つ。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）のピット入口で起きる接触を、原因から直してください。この KJPC で作業し、対象は今の origin/master です。

何が起きているか（このプロンプトを書いたとき origin/master 1b7daa74 で、クラウドで再現して確かめた）:
- ハヤカゼ（GT3 24 台 15 周、seed 7、作戦オン。`setup_probe class=gt3 laps=15 n=24 seed=7 strategy=1 track=hayakaze_speedway track_dir=assets/tracks log=1`）の t 787〜790 秒。car 21 が car 19 の横（線からのずれ q −4.4 m、5〜6 m 後ろ、62 m/s）を並んで走っている所で、2 台が s 4603〜4604 m、同じ 0.1 秒の中で一緒にピットに呼ばれた。呼ばれた直後から car 21 は car 19 のいる線へ寄り（q −4.4 → −1.8 m）、s 4710 m で当たった（76 kN、前後 4.4 m、横 2.0 m、速さの差はほぼ 0）。そのあと car 21 は入口の道（59 m）で右へ切りすぎて q +33 m（車庫の前の縁より外）まで出て止まり、リタイア。途中で呼ばれていない car 23 が遅い car 21 に後ろから当たった（158 kN、s 4843 m）。場面の記録はこのプロンプトと同じブランチの docs/pit-entry/cloud-repro-hayakaze-gt3-seed7.csv。
- 原因（コードで確かめた）: crates/sim-driver/src/driver.rs の own_room（1958〜1972 行）は、呼ばれた車では racecraft の「横の車に道幅の割合で場所を空ける」を切る。例外のスイッチ pit_call_keeps_room（471 行、Driver::set_pit_call_keeps_room 4094 行）を入れる World::use_road_share_until_pit_entry_for_field（crates/sim-core/src/world.rs 1836〜1842 行）は、混走（crates/sim-session/src/mixed.rs 564 行）でしか呼ばれていない。1 クラスのレース（crates/sim-session/src/lib.rs の build、2370〜2420 行）では切れたまま。2026-12-28 に青山の混走で同じ形を直したときのスイッチで（docs/race-setup/2026-12-27/06-stage4-measurements.md の「sim-driver の直しと、5 回目の測定」）、そこには「24 台の Road だけの 8 周のレースでも、停車の前後の周に 1 レース 3〜5 回ある」と残っている。
- 考えられるほかの原因（データとコードから。この場面では確かめていない）: 新しい 4 コースは、呼ぶ所（rules.json の pit_call_s）が、ピットの速さの線の減速の坂（crates/sim-track/src/pit.rs の cap_at 122〜130 行、ENTRY_RAMP_M 300 m）の始まりより 34〜38 m あと。ゲート 200 m（crates/sim-race/src/pit.rs 29 行 CALL_GATE_M）の終わりは入口の 23〜27 m 手前。青山は呼ぶ所が坂の 160 m 前。入口の道は新しい 4 コースが 59 m（横に 11.5 m）、青山は 120 m（9 m）。race control は近くに呼ばれた車がいても呼ぶ（sim-race/src/pit.rs 540 行）。

一番大事な決まり: **青山の結果は 1 ビットも変えない**（KJ が「青山でも入れて」と言っていなければ）。直しは、コースの規則のファイルに新しい項目があるコースだけで効く。青山の assets/tracks/aoyama_ring.* は触らない。コースの名前で分けない（走りのコース依存をなくした作業 #110 の決まり。docs/driving/2026-12-31/REPORT.md）。

## 進め方
これはユーザー（KJ）の指示なので、CLAUDE.md / AGENTS.md の「次の明確な作業へ自動で進む」より優先します。各段の終わりで報告を書いて止まり、KJ が「続けて」と言ったら次の段へ進みます。KJ が「止まらずに最後まで」と言ったら、各段の報告を書いたうえで止まらずに第4段の報告まで進みます。そのときも、下の「止まる条件」に当たったら止まります。
- 準備: 作業フォルダとブランチを作り、走っているほかの作業を調べる（本体のフォルダは何も変えない）。
- 第0段: 調べて測る（コードは変えない。場面を保存して、何度も最初から走らせないようにする）。
- 第1段: 直しの設計（短い設計の文書と独立した点検）と、短い場面の試験を先に作る（直す前は不合格になることを確かめる）。
- 第2段: 直す（A → 必要なら B → 必要なら C）。直すたびに短い場面だけで確かめる。
- 第3段: 新しい 4 コースで、ピットの周だけの短いレースで確かめる。
- 第4段: まとめ（青山の製品のダイジェスト 7 種が同じこと、文書、引き継ぎ）。
push、PR、マージ、配布版の更新は KJ が言うまでしない。

## 検証の決まり（KJ の指示 2026-12-26、2026-12-28 改訂。AGENTS.md の 9 節の中身。どの段もこれに従い、この文書のほかのどの行よりも優先する）
- 確かめるのは、変えた所だけ（KJ「変更していない部分については検証の必要はない」）。走らせる前に git diff --stat origin/master...HEAD（直している間は前に確かめたコミットからの差分）を見て、差分が触れたものの確認だけを選ぶ。変えていない部分（UE、素材、音、画面、車、ほかのコースの見た目）は確かめ直さない。
- 1 回の確認の目安は数分。上限は 10 分（KJ が 2026-12-28 に決めた）。超えそうな確認（フルレース、24 台のレースを何本も続ける一括、run_checks.py --level merge の全部）は、走らせる前に止まり、何を・なぜ・見込みの時間（何分）を書いて KJ の「はい」を待つ。見込みが分からないときも聞く。
- Rust を変えたら、変えた crate の試験だけ（cargo test --release -p <crate> -- <関わる試験の名前>）。ほかの crate が使う公開の型・関数を変えたときだけ py -I tools/check/run_checks.py --only rust-changed。レースの結果が変わりうる所を変えたら、製品プリセットのダイジェスト 7 種を 1 回（run_checks.py --only product-digests。初回は時間を測って報告に書く）。cargo test --release の全部、fmt、clippy は KJPC で回さない。push すると GitHub の CI が回す（既知の失敗は tools/known-failing-tests.txt。載っている試験が合格すると CI が赤になるので、直したコミットでその行を消す）。
- 短い場面で確かめる: 1 か所を見るために、レースを最後まで走らせない。場面の少し前の状態を保存して、そこから数十秒だけ走らせる（docs/snapshot/README.md）。新しいコースの場面を保存する道具が無ければ、第0段で setup_probe に足す（下の第0段）。24 台のレースは until_s / until_lap で、ピットの周のすぐあとで打ち切る。
- ログを詳しく残す: 走らせた回は target\pit-entry-YYYYMMDD\runs\<連番>_<名前>\ に、引数、コミット、log.csv（10 Hz、全車）、要約を残し、runs\index.csv に 1 行足す。あとで一部を見たいときは、まずこのログを読む。走らせ直さない。
- 早めに止める: 測っている値が外れたら、その時点で打ち切る（例: 1 本目で接触が出たら、残りの本数は走らせない）。直したあとは、直した所に関わる確認だけを走らせ直す。同じ失敗が 2 回続いたらやり方を変え、さらに 2 回失敗したら止まって報告する。
- ゲートの基準は緩めない。青山の製品プリセットのダイジェスト 7 種と SIMAPP のダイジェスト（S1〜S4）が 1 ビットも変わらないこと（KJ が「青山でも入れて」と言ったときは、その段で止まって「はい」を待つ）。この確認は省かない。
- 報告に、走らせた確認とそれぞれの時間、走らせなかった確認と理由（「変えていない」「上限を超えるので KJ 待ち」）を書く。

## KJ が決めること（既定値。KJ が書き換えていなければこのとおりに進める）
1. 青山: 変えない。直しは、コースの規則のファイルに新しい項目（名前は設計で決める。例: "pit_approach": {"keep_room": true, "spread_calls": false}。無ければ今と同じ）を持つコースだけで効く。新しい 4 コースの rules.json に足す。KJ が「青山でも入れて」と言ったら、青山の rules.json にも足し、ダイジェストの変化を報告して止まる。
2. 直しの順番（合格したらそこで足すのをやめる）:
   A. 呼ばれても入口まで道幅の割合で場所を空ける: 上の項目があるコースの 1 クラスのレースで、lib.rs の build の場の設定の所（2370〜2420 行、混走の mixed.rs 564 行と同じ所）から World::use_road_share_until_pit_entry_for_field を呼ぶ。sim-driver は変えない。
   B. 並んだ車を同じ瞬間に呼ばない: 呼ばれる車の前後 X m（既定 12 m）、横 Y m（既定 6 m）に、同じ tick かその前の 1 秒の間に呼ばれた車がいれば、その車の呼び出しを、相手が自分の前に出て前後の差が X を超えるまで（ゲートの中に限る）遅らせる。ゲートを出たら今の決まりどおり（Laps の窓の最後の周ならゲートの終わりで呼ぶ）。sim-race/src/pit.rs の update_running（453 行から、540 行の呼ぶ所）か、sim-session の PitWiring（lib.rs 732〜905 行）に足す。混走で試して戻した「隣に車がいる間は呼ばない」（2026-12-28、06-stage4-measurements.md の 3 回目）とは、見るのが「呼ばれた車どうし」である所が違う。
   C. 呼ぶ所を減速の坂より前へ（新しい 4 コースのデータだけ）: ゲートの終わり（pit_call_s + 200 m）が、その車の種類のどれでもピットの速さの線が本線の速さの線から 0.5 m/s 以上離れ始める所より前になるように pit_call_s を前へ動かす。動かした先が曲がりの途中なら、その曲がりの手前へ（青山で、ヘアピンの途中で呼ぶとはみ出した。06-stage4-measurements.md の 4 回目）。crates/sim-track/src/course_rules.rs の validate_pit（188〜213 行、201 行の call）に、この並びの確かめを足す（青山は今の 192 行の扱いどおり対象外）。C を入れたら、作戦の計算が使う pit_loss_s（rules.json の calibration）を測り直すかどうかを報告に書く（測り方は docs/strategy/2027-01-02/course-values.md。測り直しは 10 分を超えるなら KJ 待ち）。
3. 入口の道の長さ（pit.json の entry_start_s）: 変えない。A〜C で合格しなければ、案と UE の見た目への影響を書いて止まる。
4. 当たったあとに入口で切りすぎて車庫より外に出る件（この場面の car 21）: 第0段で原因を記録する。A〜C で接触が無くなれば、それで起きなくなるので直さない。接触が無くても起きる場面が第3段で見つかったら、sim-driver の変更になるかどうかを書いて止まる。
5. 呼ばれていない車の入口の所のはみ出し（car 14 と 20、6 周目、s 4818〜4822 m、q +6.6〜7.4 m）: 第0段で原因を記録する。A〜C に関わらなければ直さず、報告に残す。

## 合格の基準（第1段で事前に書き、あとから緩めない）
- 短い場面（第1段で作る試験と、第0段で保存した場面）: 並んで走る 2 台が一緒に呼ばれても、接触 0、どちらもはみ出さず、どちらも入口からレーンに入って止まる所まで行く。
- 新しい 4 コースのピットの周だけのレース（第3段）: ピットに向かう車（呼ばれてから入口の道の終わりまで）の接触 0（20 kN 以上を数える）、コースの外 0。呼ばれていない車の、入口の前後 300 m の接触とコースの外が、直す前の同じ本数より増えない。全車が窓の中で停車。リタイア 0（1 周目の接触など、ピットと関係ないものは分けて数える）。
- 青山: ダイジェスト 7 種と S1〜S4 が 1 ビットも同じ。

## 絶対にしないこと（KJ が言うまで）
- 青山の assets/tracks/aoyama_ring.* の変更と、青山の結果を変えること。
- コースの名前での分け方（"Aoyama Ring" や track_id での if）を走りの計算に足すこと。
- crates/sim-driver/** と crates/sim-vehicle/** の変更（止まる条件を見る）。車の諸元、走行ライン、当たり判定、接触の判定の値の変更。
- pit.json のピットの形の変更（KJ が決めること 3）。
- 合格の基準を緩めること。push、PR、マージ、配布版の更新。

## 止まる条件（止まって KJ に報告し、返事を待つ）
- sim-driver か sim-vehicle を変えないと合格しない。変える行、理由、影響、独立した点検の結果を書いて止まる。
- 自分の変更で、青山の製品プリセットのダイジェストか S1〜S4 が 1 つでも変わった（KJ が「青山でも入れて」と言っていないとき）。すぐ戻し、原因を記録してから止まる。
- 第1段の独立した点検が REJECTED で、承認された範囲の中で作り直せない。
- A〜C を全部入れても合格しない（KJ が決めること 3 の案を書いて止まる）。
- 測っている値が外れて、2 回直しても合わない。
- 10 分を超える確認が要る。何を・なぜ・見込みの時間を書いて止まる。
- 準備で見つけた、ほかの作業が変えているファイルを、その段で変える必要がある（特にセーフティカー #95 の lib.rs と sim-race/src/pit.rs）。

## 準備（本体のフォルダは何も変えない）
1. 今いるフォルダが Racing の作業ツリーか確かめる（git rev-parse --show-toplevel、git remote -v に github.com/oh12kj-dot/Racing）。py -I tools/clean_workspaces.py check を実行する。
2. git status --porcelain が空か確かめる。空でなければ何も変えずに止まり、ファイルの一覧とブランチ名を報告する。
3. 次を記録する（最後に変わっていないことを確かめる）: 今のブランチ名、git rev-parse master、git rev-parse HEAD、git worktree list、git fetch origin のあとの git rev-list --left-right --count master...origin/master、dist\RaceSpectator\SOURCE_COMMIT.txt。
4. 走っているほかの作業を調べる。git branch -a --no-merged origin/master と git worktree list で、まだ master に入っていないブランチと作業ツリーを並べ、それぞれが変えているファイルのうち、下の「触るファイル」に入るものを一覧にする（git diff --name-only origin/master...<ブランチ>、作業ツリーは git -C <作業ツリー> status --porcelain。読むだけ）。特にセーフティカー（safety-car-*、#95）、ピットの作業員（pitcrew-* / pit-crew-*、#104）、会場（venue-*、#111〜#114）、時刻と天気（#97）、チーム代表（#107）、メカニカルトラブル（#106）。結果は docs/pit-entry/YYYY-MM-DD/00-inventory.md の最初の節に書く。
5. 作業フォルダとブランチを作る: powershell -ExecutionPolicy Bypass -File tools\worktree\new_worktree.ps1 -Name pitentry -Branch pit-entry-YYYYMMDD（同じ名前があれば -2 などを付ける）。docs/worktrees.md の手順どおり作業フォルダに移って .session-env.ps1 を読み込む。続けて git fetch origin pit-entry-fix-prompt-2027-01-02 と git checkout origin/pit-entry-fix-prompt-2027-01-02 -- docs/pit-entry/ で、このプロンプトと場面の記録を取り込み、最初のコミットにする。git rev-parse HEAD を「基準のコミット」として記録する。build\.keep-workspaces.json に印を付ける（docs/retention.md。既存の印は消さない）。
6. 結果の置き場所: target\pit-entry-YYYYMMDD\（git の外）。文書と小さな CSV だけを docs\pit-entry\YYYY-MM-DD\ に置き、作業ブランチにコミットする。

## 触るファイル
- 変える: crates/sim-session/src/lib.rs（build の場の設定、PitWiring）、crates/sim-session/src/team_pit.rs と team_strategy_v2.rs（B で作戦の呼び出しにも同じ決まりを通すときだけ）、crates/sim-race/src/pit.rs（B を race control に置くとき）と、その checkpoint_schema.rs（新しい状態を足したとき。保存の形の番号を上げる）、crates/sim-track/src/course_rules.rs（新しい項目と validate_pit）、assets/tracks/{hayakaze_speedway,tsuzura_park,akarimachi_street,yamabiko_ridge}.rules.json（新しい項目、C では pit_call_s）、crates/sim-session/examples/setup_probe.rs（場面の保存と再開、ピットの出来事の列）、試験、docs/pit-entry/、DECISIONS.md（B か C を入れたときだけ ADR 1 つ）、HANDOFF.md の 1 行。
- 触らない: crates/sim-driver/**、crates/sim-vehicle/**、crates/sim-core/src/world.rs（今ある use_road_share_until_pit_entry_for_field を呼ぶだけ）、assets/tracks/*.pit.json、assets/tracks/aoyama_ring.*、UE（ue/Source）、sim-ffi。

## 最初に読むもの
1. AGENTS.md（2 節の設計の権限、4 節の不合格時の進め方、5 節の不変条件、9 節の検証の進め方）、HANDOFF.md、docs/worktrees.md、docs/snapshot/README.md。
2. このブランチの docs/pit-entry/cloud-repro-hayakaze-gt3-seed7.csv（場面。読むだけで分かることは走らせない）。
3. docs/strategy/2027-01-02/course-values.md の最後の節、docs/race-setup/2026-12-27/06-stage4-measurements.md の 105〜185 行（青山の混走で同じ形を直したときの測り方と結果）、docs/phase-6b-pits.md と docs/phase-6b-pit-procedure.md（ピットの契約。pit-procedure の section 20「The entry's wide runs」と pit_queue、section 18 の give-way）、docs/driving/2026-12-31/REPORT.md（コースの名前で分けない決まり）。

## 読む場所（2027-01-02 に origin/master 1b7daa74 で確かめた。行は目安。ずれていたら関数や型の名前で探す。ここに無い所を広く探す前に、まずここを読む）
- crates/sim-driver/src/driver.rs: 471 行 pit_call_keeps_room、736 行 let pit_cmd = self.pit.update(、1958〜1972 行 called_on_track と own_room の条件、1038 行 pit_queue、4094〜4099 行 set_pit_call_keeps_room の説明。読むだけ。
- crates/sim-driver/src/pit.rs: 133〜140 行 before_the_entry、1349〜1374 行 その試験。読むだけ。
- crates/sim-driver/src/decision.rs: 135〜138 行 pit_queue の説明、163 行から detour_misses_pit_entry。読むだけ。
- crates/sim-core/src/world.rs: 1031〜1096 行 enable_pit_lane（1039 行 cap）、1113〜1119 行 set_pit_call（「両方の線が一致する所で呼ぶ」）、1836〜1842 行 use_road_share_until_pit_entry_for_field、2645〜2735 行 呼ばれた車の線と速さの線の切り替え。読むだけ。
- crates/sim-track/src/pit.rs: 8 行 ENTRY_RAMP_M、101〜104 行 in_cap_zone、122〜130 行 cap_at、133 行から lane_weight、85〜92 行 road_length / on_road。読むだけ。
- crates/sim-track/src/course_rules.rs: 12〜30 行 CourseRules（deny_unknown_fields。新しい項目は serde(default) で、無ければ今と同じ）、157 行から validate、188〜213 行 validate_pit（192 行 青山は対象外、201 行 call、208 行 exit < call）、230 行 青山の pit_call_s の試験。
- crates/sim-race/src/pit.rs: 11〜23 行 PitRules、29 行 CALL_GATE_M、341〜343 行 at_call_gate、348 行から advance_for_strategy、367〜382 行 call_for_team_strategy、386 行から begin_extra_cycle、453 行から update_running（489 行 d_call、540〜548 行 呼ぶ所、551 行から Called）、902 行 is_called。
- crates/sim-session/src/lib.rs: 307〜323 行 race_rules と course_pit_rules（320 行 rules.call_s = course.pit_call_s）、325〜339 行 validate_pit_course、732〜760 行 PitWiring と new、807〜842 行 作戦の呼び出しと advance_for_strategy（829〜838 行 occupied の数え方）、845〜903 行 呼ばれた車を World に渡す所（852 行 set_pit_call）、1898 行 new_course_probe、2020 行 build、2076 行 validate_pit_course の呼び出し、2370〜2420 行 場の設定（ここに A を足す）、2467 行 PitWiring::new。
- crates/sim-session/src/mixed.rs: 555〜566 行（564 行 use_road_share_until_pit_entry_for_field。混走はここで既に入っている）。
- crates/sim-session/src/team_pit.rs: 260〜267 行 projected_pit_s、293 行と 358 行 call_for_team_strategy。team_strategy_v2.rs: 455〜485 行（477 行 begin_extra_cycle、479 行 call_for_team_strategy）。
- crates/sim-session/examples/setup_probe.rs: 1〜22 行 使い方（track=、track_dir=、log=1、until_s=、until_lap=、stop=、strategy=1、resume_s=）、150〜200 行 選んだコースの組み立て（snapshot-tools が要る）、265〜320 行 resume_s、580〜595 行 出力。
- crates/sim-session/examples/snapshot.rs: 205〜213 行（青山だけ）、863〜960 行 scenario pit-entry。
- assets/tracks/hayakaze_speedway.pit.json と .rules.json（pit_call_s 4600）、ほかの 3 コースの同じ 2 つ。

## 役割の読み替え
AGENTS.md の「実装担当」「独立レビュアー」は、Claude Code では CLAUDE.md のとおり実装が Sonnet、独立した点検が Opus。Codex では、独立した点検は別のセッション（またはサブエージェント）に、設計の文書と差分だけを渡して行う。

## 第0段: 調べて測る（コードは変えない。ただし場面の保存の道具は足してよい）
1. ビルド: cargo build --release -p sim-session --features snapshot-file-tools --example setup_probe。
2. 場面の保存: 選んだコースのレースを、ある時刻で保存し、保存からしばらく走らせる道具が無ければ、setup_probe に save_s=S（その時刻で保存ファイルを書く）と from=FILE for_s=T（保存から T 秒だけ走らせて log.csv を書く）を足す。今ある resume_s の保存と読み込み（265〜320 行）を使う。これは道具の追加で、レースの計算は変えない（試験で、保存から走らせた log.csv が続けて走らせた log.csv と同じ行になることを確かめる）。
3. 上の条件（seed 7）を save_s=780 で 1 回だけ最初から走らせる（クラウドでは 800 秒まで約 5 分、4 コア。10 分を超えそうなら止まって聞く）。log.csv の t 785〜797 秒がクラウドの記録（docs/pit-entry/cloud-repro-hayakaze-gt3-seed7.csv、Linux）と同じ行になるかを見る。違えば、違う最初の行を記録し、KJPC の記録の中で同じ形の場面（並んだ 2 台が一緒に呼ばれて当たる）を探してそれを使う。その形の場面が無ければ止まって報告する。以後、この場面は保存ファイルから 15 秒だけ走らせる。
4. 記録から、次を表にする（新しく走らせずに、3 の log.csv と、第3段の基準の回で出るもので）:
   - この場面の流れ（呼ばれた時刻と s、その時の速さとピットの速さの線の速さ、own_room が切れた tick、横のずれ、接触、入口での切りすぎ、車庫より外に出た理由）。own_room が切れたことは、コードを変えずに分からなければ、第1段の試験で確かめる。
   - 呼ばれた瞬間の速さが、その所のピットの速さの線より 1 m/s 以上速い呼び出しの回数（KJ が決めること 2 の C の判断に使う）。
   - 呼ばれていない car 14 と 20 の 6 周目のはみ出しの原因（保存ファイル save_s=515 を作ってよい。1 回 10 分以内）。
5. 第3段の基準（直す前）を取る: 新しい 4 コースそれぞれで、GT3 と Road の 24 台、全員が同じ周に停車する短いレース（pit=mandatory stop=3 laps=5 until_lap=4 log=1、seed 2 つ）。1 本の時間を最初に測り、合計が 10 分を超えるなら、その見込みを書いて止まり KJ の「はい」を待つ（止まらずに最後まで、でも止まる）。Formula はハヤカゼの 30 周が作れない不具合（HANDOFF.md の「未修正の不具合」）があるが、5 周は作れるので、時間に余裕があれば同じく。
6. docs/pit-entry/YYYY-MM-DD/01-findings.md に書く。原因を「記録で確かめた」「コードで確かめた」「考えただけ」に分ける。

## 第1段: 設計と、短い場面の試験（先に不合格を確かめる）
1. docs/pit-entry/YYYY-MM-DD/DESIGN-CONTRACT.md: 直しの A〜C のうち入れる順、新しい項目の名前と意味（無ければ今と同じ）、合格の基準（上の「合格の基準」を数字で）、青山が 1 ビット同じであることの確かめ方、保存の形を変えるか（B で状態を足すとき）。
2. 独立した点検（Opus か別のセッション）。APPROVED / APPROVED WITH NOTES / REJECTED。
3. 試験を先に作る（crates/sim-session の試験。走りの記録を短く作れる既存の試験の作り方に合わせる）:
   - ハヤカゼで、2 台が並んで（横 4.4 m、前後 5.5 m、62 m/s）s 4550 m を走っていて、4600 m で一緒に呼ばれる。10 秒走らせて接触 0、はみ出し 0、2 台ともレーンに入る。保存ファイルからの場面（第0段の 3）でも同じ基準。
   - 新しい項目が無いコース（青山）では、今と 1 ビット同じ（呼ばれた車の own_room が今までどおり切れる）。
   - C を入れるなら、validate_pit の並びの試験（呼ぶゲートの終わりが坂の始まりより後なら不合格）。
   直す前に、1 つ目の試験が不合格になることを確かめて記録する。合格してしまったら、場面の作り方が違うので、直す前に作り直す。

## 第2段: 直す（A → B → C。合格したら足すのをやめる）
- A を入れ、第1段の試験と保存ファイルの場面だけを走らせる。合格なら B は入れない。不合格なら、何が残ったか（まだ寄る、入口で並ぶ、入口で切りすぎる）を書いて B へ。
- B を入れたら同じく。C は KJ が決めること 2 のとおり（第0段で速すぎる呼び出しがあれば入れる）。
- どの直しも、新しい項目が無いコースでは今と同じ道を通る（if の外に出さない）。
- 変えた crate の試験だけ（cargo test --release -p sim-session -- pit、sim-race を変えたら -p sim-race -- pit、sim-track を変えたら -p sim-track -- course_rules）。
- ここで青山のダイジェスト 7 種を 1 回（run_checks.py --only product-digests）。変わったら止まる条件。

## 第3段: 新しい 4 コースでの確かめ
- 第0段の 5 と同じ本数・同じ引数を、直したあとで走らせ、合格の基準で比べる。1 本目で基準を外れたら、残りは走らせずに原因を調べる（早めに止める）。
- 合計が 10 分を超えるなら、見込みを書いて止まり KJ の「はい」を待つ。
- 作戦オン（strategy=1）の元の場面（ハヤカゼ GT3 15 周 seed 7）は、保存ファイルから 9 周目のピットの周の終わり（until_lap=10）まで 1 回だけ走らせ、car 21 がリタイアしないことを確かめる（10 分以内に収まらなければ聞く）。
- 結果を docs/pit-entry/YYYY-MM-DD/03-results.md に、直す前と後の表で書く（コース × クラス × seed、ピットに向かう車の接触・はみ出し、呼ばれていない車の入口の前後の接触・はみ出し、停車の数、リタイア）。

## 第4段: まとめ
- 青山のダイジェスト 7 種と S1〜S4 が同じこと（第2段のあとコードを変えていなければ、その結果を使う。変えていたら 1 回だけ）。
- C で pit_call_s を変えたら、作戦の pit_loss_s を測り直すか（10 分を超えるなら KJ 待ち）を書く。新しい 4 コースの rules.json が変わったので、それより前に保存したレースは読み込めなくなることを書く。
- docs/pit-entry/YYYY-MM-DD/REPORT.md（何が原因だったか、何を入れたか、合格の表、走らせた確認と時間、走らせなかった確認と理由、残したこと: 呼ばれていない車の入口のはみ出し、青山の Road の件を KJ が決めること 1 の別案で直すかどうか）。HANDOFF.md に 1 行。
- 準備の 3 で記録したものが変わっていないことを確かめる。作業ブランチにコミットし、push はしない。

## 報告の形（どの段も）
最初の 1 行に、その段で分かったことか、止まった理由。次に、変えたファイル、走らせた確認と時間、走らせなかった確認と理由、次の段で何をするか。KJ に決めてもらうことがあれば、最後に 1 つだけ、選びやすい形で書く。
```
