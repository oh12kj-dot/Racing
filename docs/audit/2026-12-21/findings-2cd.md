# 段階 2c/2d 指摘（担当ID: 2cd）

対象コミット: abd3c6a0（/home/user/audit/repo、クラウドの Linux クローン）。
担当: crates/sim-driver の 2c/2d と、2ab に入らない全ファイル（Cargo.toml、tests/ 全部）。計 31 ファイル・20,971 行（git ls-files crates/sim-driver の 56 ファイルのうち 2ab の 25 ファイルを除く全部）。
sim-driver は凍結クレート。直し方の提案はすべて「凍結解除と設計判断が要る」。

## 2c: yielding / blue_flag / risk / perception / traffic_view / dash

### [MEDIUM] 青旗の開始判定が Deferred の間、毎 Tick 数百回の gate G を回す（ID: A2-2cd-01）
- 場所: crates/sim-driver/src/yielding.rs:849-877（`Tick::stations`）、1204-1281（`pre_initiation`）
- 該当箇所:
  ```
  while window_may_extend(end, WINDOW_STEP_M, track.length())
      && check_geometry(&self.ctx, self.v, &path, self.s + end, WINDOW_STEP_M).pass
  { end += WINDOW_STEP_M; }
  ...
  let to_return = loop { ... if check_geometry(...).pass { break dist; } dist -= RETURN_SEARCH_STEP_M; if dist < needed { return None; } };
  ```
- 何が問題か: 一定オフセットの窓を 5 m 刻みで最大「トラック長の半分」まで前へ伸ばし、そこから 1 m 刻みで後ろへ戻り探索する。どちらも 1 回ごとに `check_geometry` を呼ぶ。`pre_initiation` は Idle/Pending/Deferred の各 Tick で呼ばれ、側が選べる限り（Deferred(Geometry) や Deferred(Blocked) の間も）毎 Tick この探索をやり直す（結果のキャッシュなし）。
- 根拠: `step_full`（1035-1038）は Idle/Pending/Deferred のとき毎 Tick `pre_initiation` を呼び、`stations` は `choose_side` が通れば毎回呼ばれる（1272）。全長 4 km 級のコースなら前方探索だけで最大約 400 回、後方探索は (end − needed) m ぶん最大で数百〜千回。青旗が出ている車ごとに起きる。
- 確度: 可能性高（回数はコードから。実時間は未計測）
- 直し方の提案: 同じ episode・同じ候補側の間は窓の端と `s_r` を再利用する、または前進量ぶんだけ差分で伸ばす。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない（同じ値を再利用するだけなら）／実装次第
- 凍結クレート: 触れる
- KJPC での確認: 要る（青旗の多い周回で 1 Tick あたりの時間を計測）
- 修正の可否: 凍結クレート（sim-driver。凍結解除と設計判断が要る）

### [MEDIUM] 「窓の終わりで遅れて戻る」(LateReturnGeometry) の経路を閉ループで通すテストが無くなり、テスト名だけが残っている（ID: A2-2cd-02）
- 場所: crates/sim-driver/src/yielding.rs:3374-3434（テスト `a_failing_return_geometry_caps_toward_0_50_and_returns_late_at_the_window_end`）、1556-1564（`BeyondGeometry::LateReturn` の分岐）、3439-3495
- 該当箇所:
  ```
  /// ... that late Return is not reached here. It stays
  /// covered where the narrowing has nothing to do (`beyond_geometry_rule`'s tests).
  fn a_failing_return_geometry_caps_toward_0_50_and_returns_late_at_the_window_end() {
  ...
  // Removed with section 10 (recorded there): `capped > 10`, `fast_steps > 10` and
  // `min_cap < 0.80 v_sep - 3`. ...
  println!("capped {capped} fast_steps {fast_steps} min_cap {min_cap:.2}");
  ```
- 何が問題か: テスト名は「窓の端で遅れて戻る」だが、本体のコメントどおりその戻りには到達せず、合格基準（capped>10 など）は外されて println だけになっている。`hold()` の `LateReturn` 分岐（カウンタ `late_return_geometry` を増やす唯一の場所）を通すテストは純関数 `beyond_geometry_rule` の単体テストだけで、`hold()` 内の配線（カウンタ・状態遷移・戻り値）は検証されていない。3439 のテストも「戻った」か「狭めた」のどちらかで合格する。
- 根拠: grep で `late_return_geometry` を増やすのは 1558 のみ。閉ループテストのうち `late_return_geometry` を正に確かめるものはない（3482, 3548 は 0 を確かめるだけ）。コメント（3376-3381）が、狭めの導入（hold bound §10）以降この分岐に通常は届かないと述べている。
- 確度: 可能性高（テストの中身は確実。製品経路で到達不能かは要確認）
- 直し方の提案: テスト名を中身に合わせる。`hold()` の LateReturn 分岐が今も到達しうるかを確認し、到達しうるなら閉ループで通すテストを作る、到達しないなら分岐と理由の扱いを設計で決める。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない（テストのみ）
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（テスト名だけでも sim-driver 内。凍結解除と設計判断が要る）

### [LOW] 回避割り込みテストに自明な assert と使われない変数（ID: A2-2cd-03）
- 場所: crates/sim-driver/src/yielding.rs:2087-2091, 2103-2106
- 該当箇所:
  ```
  let h = fx.track.signed_delta_s(sp.start_s(), sp.start_s());
  assert_eq!(h, 0.0);
  let s0 = sp.start_s();
  let _ = s_next;
  ```
- 何が問題か: 同じ値どうしの差を 0 と確かめるだけの assert（常に真）と、計算して捨てる `s_next`。引き継ぎ地点が「次の Tick の知覚位置」であることは確かめていない（コメントの意図と食い違う）。
- 根拠: 該当行のとおり。
- 確度: 確実（読めば分かる）
- 直し方の提案: `sp.start_s()` が `s_next` と一致することを確かめる assert に替えるか、両方消す。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（凍結解除と設計判断が要る）

### [LOW] `BlueFlagReason::AwaitingBehavior` の説明が古い（ID: A2-2cd-04）
- 場所: crates/sim-driver/src/blue_flag.rs:25-26, 1
- 該当箇所: `/// Perceived authority signal; maneuver behavior is not implemented.`
- 何が問題か: 譲りの動作は yielding.rs（B2-3）で実装済みで、`pre_initiation` はこの理由のときに開始判定を行う（yielding.rs:1223）。「未実装」という説明は誤解を招く。
- 根拠: yielding.rs:1204-1303。
- 確度: 確実
- 直し方の提案: 「知覚済み。動作は YieldMachine が判断する」に直す。凍結解除と設計判断が要る（文書コメントのみ）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（コメントのみだが sim-driver 内）

### [LOW] 遅い制動の上限テストが説明より弱い／同じ Planner 呼び出しを 3 回コピー（ID: A2-2cd-05）
- 場所: crates/sim-driver/src/risk/tests.rs:328-382（説明 329-330 と assert 380-381）、194-243、249-293、342-372
- 該当箇所:
  ```
  /// ... a factor of 1.05 is below the cap and differs from 1.0.
  ...
  assert!(r1 >= target(None) && r1 <= capped_a, "1.0 <= 1.05 <= cap");
  ```
- 何が問題か: 説明は「1.05 は上限の下にあり 1.0 と異なる」だが、assert は `>=` と `<=` だけで、1.0 と同じ値でも合格する。また `Planner::update` を 12 引数で組む同じクロージャが 3 つのテストにほぼ写しで並ぶ（つぎはぎ）。
- 根拠: 該当行。
- 確度: 確実
- 直し方の提案: `r1 > target(None)` と `r1 < capped_a` に強め、クロージャを共通の補助関数にまとめる。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（凍結解除と設計判断が要る）

### [LOW] predictive.rs の冒頭説明が撤回済みの「最初の 30 s は速度基準を止める」を書いたまま（ID: A2-2cd-06）
- 場所: crates/sim-driver/src/predictive.rs:17-19、crates/sim-driver/src/predictive/tests.rs:434
- 該当箇所: `//!   anywhere in its window, is far below its windowed pace (not during the first 30 s of` ／ tests.rs:434 `// Past the first 30 s of the race: the speed criterion is active.`
- 何が問題か: 実装（`LeadModel::update` 437-438 行の `too_slow`）には時間による停止がなく、テスト `the_speed_criterion_is_active_from_tick_zero`（tests.rs:930-）は Tick 0 から有効なことを確かめている。docs/predictive-safety.md:142 も「Item 5 (30 s start suspension) is withdrawn」。冒頭の説明と補助関数のコメントだけが古い。
- 根拠: 該当行と tests.rs:930-945、docs/predictive-safety.md:132,142。
- 確度: 確実
- 直し方の提案: 「(not during the first 30 s of the race)」とテストのコメントを消す。凍結解除と設計判断が要る（コメントのみ）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（コメントのみだが sim-driver 内）

### [LOW] 「テスト専用」の LeadModel フックが cfg(test) でもフィーチャでもなく製品ビルドに入っている（ID: A2-2cd-07）
- 場所: crates/sim-driver/src/predictive.rs:306-309（`set_suspended`）、316-324（`clear_anomalies`）、240-242・441-443（`suspended` の分岐）。呼び口は crates/sim-driver/src/driver.rs:3379-3381, 3400-3402（`pub fn suspend_anomalies_for_tests` / `clear_anomalies_for_tests`、`#[doc(hidden)]` のみ）
- 該当箇所:
  ```
  /// Test hook: while set, no car is marked anomalous (and a latch is dropped).
  pub(crate) fn set_suspended(&mut self, on: bool) {
  ```
- 何が問題か: 前回監査の指摘 3・5（テストからしか使われない道）の残り。呼び出し元は crates/sim-core/tests/overtaking_placed.rs だけだが、製品の `Driver` の公開 API として残り、`update` の毎 Tick の分岐（`if self.suspended`）も製品経路にある。同じクレートには `grip-belief-override` というテスト専用フィーチャの前例がある（Cargo.toml:24-26）のに、こちらは使っていない。
- 根拠: `grep -rn "suspend_anomalies_for_tests\|clear_anomalies_for_tests" crates` の結果は driver.rs の定義と sim-core/tests/overtaking_placed.rs:1693,1696,2728 のみ。
- 確度: 確実（呼び出し元の範囲）
- 直し方の提案: 両フックを `grip-belief-override` と同じ形のテスト専用フィーチャ（例 `test-hooks`）の裏に置き、sim-core の dev-dependency でだけ有効にする。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない（既定 false の分岐を外すだけ）
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（凍結解除と設計判断が要る）

### [LOW] 予測モデルの遠隔測定（テレメトリ）で `anomalous_now` と `latched_by_reason` の数え方が食い違う（ID: A2-2cd-08）
- 場所: crates/sim-driver/src/predictive.rs:360-378
- 該当箇所:
  ```
  .filter(|s| s.anomalous && !self.slow_not_broken(s))
  ...
  for s in self.cars.iter().flatten().filter(|s| s.anomalous) {
  ```
- 何が問題か: 契約 M2（`mistake_not_breakdown`）がオンのとき、「遅いが動いている」車は `anomalous_now` から外れるが `latched_by_reason` には残る。両者の合計が一致せず、遠隔測定（テレメトリ）を読む側が誤解する。
- 根拠: 該当行。M2 の判定は `slow_not_broken`（277-279）。
- 確度: 確実（読めば分かる。結果には影響しない遠隔測定（テレメトリ）のみ）
- 直し方の提案: どちらかに揃え、違えるなら説明に書く。遠隔測定（テレメトリ）の値が変わるのでダイジェストに入っていないか確認が要る。凍結解除と設計判断が要る。
- ビット一致への影響: 不明（PredictiveStatus がダイジェストに入るか未確認）
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（凍結解除と設計判断が要る）

### [MEDIUM] 停止車の横を這って抜ける「Experiment」コード（CrawlEscape）が製品経路にあり、単体テストがなく、定数が埋め込み（ID: A2-2cd-09）
- 場所: crates/sim-driver/src/decision/hazard/eye.rs:473-555（`CrawlEscape`）、382-432（`EyePass::step` 内の起動・追従）。消費側 crates/sim-driver/src/driver.rs:2295
- 該当箇所:
  ```
  // Experiment: one locally held, stop-capable path instead of deleting
  // a longitudinal cap while still aiming at an unrelated lateral point.
  #[derive(Clone,Copy,Debug)]
  struct CrawlEscape { s:f64,t:f64,m:f64,c3:f64,c4:f64,c5:f64 }
  ```
- 何が問題か: 「実験」と書かれた経路が、スイッチなしで旗付き停止車の横抜け（`pit_allows && fresh` など）のときに操舵を直接上書きする（`escape_steer`）。しきい値（24 tick、30 フレーム、0.35/0.25 m/s、0.18、0.10、1.35、0.92、0.22、17.0+2.30v、9.0、配列 24 台など）が名前なしで埋め込まれ、rustfmt も通していない。sim-driver の中に `escape_steer` / `CrawlEscape` を確かめるテストはない（hazard/tests.rs の `EyePass::step` 呼び出しはすべて CrawlEscape が起動しない条件）。
- 根拠: `grep -rn "escape_steer\|CrawlEscape" --include=*.rs .` は eye.rs と driver.rs:2295 のみ。導入コミット d9006f34（2026-12-12）。ci.yml は rustfmt を入れるが `cargo fmt --check` の手順はない。
- 確度: 確実（テスト不在・定数・書式）。sim-core 側の閉ループテストでの通過有無は未確認
- 直し方の提案: 実験なら既定オフのスイッチの裏に置き、採用なら定数に名前と出典を付け、起動・追従・解除の単体テストを足す。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない（定数の名前付けとテストだけなら）／スイッチ化は既定次第で変わる
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（凍結解除と設計判断が要る）

### [LOW] 5 次のなめらか補間（10u³−15u⁴+6u⁵）が 3 か所に写しで存在し、ペダル応答関数も定数違いの写し（ID: A2-2cd-10）
- 場所: crates/sim-driver/src/decision/hazard.rs:262-266（`quintic`）、crates/sim-driver/src/planner.rs:271、crates/sim-driver/src/lateral.rs:420、および hazard.rs:585-596（`pedal_cut`）と 607-615（`bound_pedal`）
- 該当箇所: `/// The quintic ease ... of the planner's offset path.` `fn quintic(u: f64) -> f64 { ... 10.0 * u.powi(3) - 15.0 * u.powi(4) + 6.0 * u.powi(5) }`
- 何が問題か: hazard.rs の `path_fits_limits` は「Planner が走る経路」を真似るために補間式を写している。Planner 側の式が変わると黙ってずれる（つぎはぎ）。`pedal_cut` と `bound_pedal` も同じ形（スロットル 0・不感帯・ゲイン・上限）を定数だけ変えて 2 つ持つ。決定理由が別でも、共通関数に定数を渡す形にできる。
- 根拠: 該当行。
- 確度: 確実
- 直し方の提案: 補間は `OffsetPath` の関数を共有し、ペダルは `(deadband, gain, max)` を引数にした 1 関数にする。演算順を保てばビットは変わらない。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない（式と演算順を保てば）
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（凍結解除と設計判断が要る）

### [LOW] decision.rs の文書コメントが別の関数に付いている（間に関数を差し込んだ跡）（ID: A2-2cd-11）
- 場所: crates/sim-driver/src/decision.rs:407-412
- 該当箇所:
  ```
  /// ラッチ中の対象の横目標を評価する（TASK-4-7b A-4 手順 4）。
  pub(crate) fn green_preparation_hazard_near(view: &TrafficView, speed: f64, ctx: &HazardContext<'_>) -> bool {
  ...
  fn evaluate_lateral_target(
  ```
- 何が問題か: `evaluate_lateral_target` の説明が、後から差し込まれた `green_preparation_hazard_near` の説明になっている。前者は説明なし、後者は誤った説明。
- 根拠: 該当行。
- 確度: 確実
- 直し方の提案: コメントを `evaluate_lateral_target` の上へ移し、`green_preparation_hazard_near` に正しい説明を書く。凍結解除と設計判断が要る（コメントのみ）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（コメントのみだが sim-driver 内）

### [LOW] 横目標の左右選択ロジックが decision.rs と hazard.rs に写し（ID: A2-2cd-12）
- 場所: crates/sim-driver/src/decision.rs:476-489、crates/sim-driver/src/decision/hazard.rs:364-376
- 該当箇所: `match (try_side(tl), try_side(tr)) { (Some(l), Some(r)) => { if (l - cur).abs() <= (r - cur).abs() { Some(l) } else { Some(r) } } ...`
- 何が問題か: 旗付き版の説明は「同じ選択規則」と言っているが、共通化されず 2 か所に同じ match がある。片方だけ変えると食い違う。
- 根拠: 該当行（hazard.rs:325-327 の説明「the same choice rule as the emergency Avoidance」）。
- 確度: 確実
- 直し方の提案: `pick_nearer_side(l, r, cur)` の小関数にまとめる。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（凍結解除と設計判断が要る）

## 2d: pit / rejoin / green_preparation / launch_line ほか

### [HIGH] 環境変数 RACING_EXPERIMENTAL_GREEN_PREP が sim-driver の中で直接読まれ、全ドライバーの既定の振る舞いを変える（プロセス全体で 1 回だけ固定）（ID: A2-2cd-13）
- 場所: crates/sim-driver/src/green_preparation.rs:51-63、355；関連 crates/sim-session/src/lib.rs:1369、crates/sim-driver/src/driver.rs:554
- 該当箇所:
  ```
  static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
  let enabled = *ENABLED.get_or_init(|| {
      std::env::var("RACING_EXPERIMENTAL_GREEN_PREP").ok().as_deref() == Some("1")
  });
  ```
- 何が問題か: `Driver::new` が毎回 `GreenPreparation::new()` を呼ぶので、プロセスの環境変数が `1` なら、sim-session を通らない経路（sim-core の World 直組み、テスト、examples、FFI）でも全車の AI が「実験的なグリーン準備」を行う。同じ種・同じ設定でも環境で結果が変わる（決定性の前提「結果は入力だけで決まる」に反する）。値はプロセス全体の static に固定され、同じプロセス内のテストが互いに影響する。さらに sim-session は同じ変数を「`0` でなければオン」と逆の既定で読む（lib.rs:1369）ので、同じ名前のスイッチが場所によって opt-in と opt-out で食い違う。355 行の `RACING_PREP_TRACE` は判定ごとに `var_os` を呼んで stderr に出す。
- 根拠: 該当行。`grep -rn RACING_EXPERIMENTAL_GREEN_PREP` は上の 2 か所のみ。driver.rs:554 で `GreenPreparation::new()`、841/1078/1481/1658 で `enabled` が操舵・速度に効く。
- 確度: 確実（コードの経路）。実際に結果が変わることの実行確認はしていない
- 直し方の提案: sim-driver から環境変数の読み取りを外し、既定オフの `pub fn experimental_green_preparation(bool)`（driver.rs:2870 に既にある）だけで切り替える。環境変数を読むなら最上位（sim-session や実行ファイル）に一本化し、opt-in/opt-out を揃える。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない（環境変数を設定しない既定の実行では同じ）
- 凍結クレート: 触れる
- KJPC での確認: 要る（KJPC の環境変数とデスクトップ起動の設定で、この変数が設定されていないこと）
- 修正の可否: 凍結クレート（凍結解除と設計判断が要る）

### [MEDIUM] 「実験的・既定では無効」と書かれたグリーン準備が、製品の GT3 5/8 周レースでは既定で有効になる（ID: A2-2cd-14）
- 場所: crates/sim-driver/src/green_preparation.rs:1、crates/sim-session/src/lib.rs:1366-1373
- 該当箇所: `//! Experimental early green preparation. Not enabled in a stock driver.` ／ `let enabled = std::env::var("RACING_EXPERIMENTAL_GREEN_PREP").as_deref() != Ok("0"); world.set_green_pass_preparation(enabled);`
- 何が問題か: モジュールの説明は「実験・既定で無効」だが、sim-session は `spectator_gt3 && spectator_gt3_expanded && incident_flags && total_laps が 5 か 8` のとき既定で有効にする。中身も名前のない定数が多数（21.、0.18、45.、0.35、16..=48、8.、7.5、20..=39、8..=29、13..=65、0.65、10.、0.28、9..=31、14.、1.25、9、13.、7.、1.05、0.45 など）で、sim-driver 内に単体テストはない（sim-core/tests/green_preparation_fixture.rs のみ）。260 行は `ctx.corridor` のポインタ値を鍵に KnotTable をキャッシュしており、別の Corridor が同じアドレスに再確保されると古い表を使い続ける。
- 根拠: 該当行。`grep -rln GreenPreparation crates` に sim-driver の tests/ や `#[cfg(test)]` は含まれない。
- 確度: 確実（説明と配線の食い違い・テスト不在）。ポインタ鍵の取り違えが実際に起きるかは要確認
- 直し方の提案: 説明を実態に合わせる（どの構成で既定オンか）か、製品の既定を決め直す。定数に名前を付け、単体テストを足し、キャッシュ鍵を Corridor の識別子（例: 生成番号）にする。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない（説明・定数名・テストのみなら）。キャッシュ鍵の変更も通常は変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要る（デスクトップの 5/8 周版で有効になっているかの確認）
- 修正の可否: 凍結クレート（凍結解除と設計判断が要る）

### [MEDIUM] 復帰（REJOIN）の砂利クロール補助がコース名 "Aoyama Ring" の文字列比較でだけ有効（ID: A2-2cd-15）
- 場所: crates/sim-driver/src/rejoin.rs:721-748（比較は 723 行）
- 該当箇所:
  ```
  if i.track.name() == "Aoyama Ring" && drive == Drive::Crawl {
      if d_in > 0.8 && !blocked && !nearby && inward {
  ...
              if (1..=1620).contains(&self.crawl_aid_ticks) {
  ...
                if self.crawl_aid_ticks>0 { self.crawl_aid_ticks=1621; }
  ```
- 何が問題か: 物理的な条件ではなくコースの表示名で AI の制御則が変わる（場当たりの特例分岐）。コース資産の名前を変える・別コースを足すと黙って振る舞いが変わる。1620/1621 は「27 s」と「使い終わり」を表す番兵値で名前がない。この補助（`crawl_power` の上乗せ）を確かめるテストは rejoin.rs のテストにない（`crawl_aid` を参照するテストなし）。driver.rs:845, 1658 にも同じ名前比較がある（2ab 担当）。
- 根拠: `grep -rn '"Aoyama Ring"' crates --include=*.rs`。導入コミット 8cafb0f0（2026-12-12 "Let stalled inward-facing GT3 cars recover from gravel"）。
- 確度: 確実
- 直し方の提案: 条件をコースの性質（砂利の深さ・ランオフの幅など資産側の属性）か明示スイッチにし、番兵を定数化し、テストを足す。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない（同じ条件を属性で表すだけなら）
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（凍結解除と設計判断が要る）

### [LOW] 追従操舵（pure pursuit）と見越し距離の定数がピット・目視パス・復帰で写し（ID: A2-2cd-16）
- 場所: crates/sim-driver/src/pit.rs:119-120, 999-1012（`steer_to_t` と `steer_to` が同じ式）、crates/sim-driver/src/decision/hazard/eye.rs:36-40, 55-88（`EyeSteer`。コメント「the pit bay tracker's values」）、crates/sim-driver/src/rejoin.rs:46-47（`TICKS_PER_S = 60.0` を `SIM_DT` と別に定義）
- 該当箇所: pit.rs `const AIM_MIN_M: f64 = 4.0; const AIM_TIME_S: f64 = 0.6;` ／ eye.rs `const AIM_MIN_M: f64 = 4.0; const AIM_TIME_S: f64 = 0.6;`
- 何が問題か: 同じ追従則と定数を 3 か所に持つ。pit.rs の 2 関数は狙い点の作り方以外同一。rejoin.rs の 60.0 は `1/SIM_DT` の写しで、固定ステップを変えたとき追随しない。
- 根拠: 該当行。
- 確度: 確実
- 直し方の提案: 共通の追従関数と定数を 1 か所に置き、Tick 数は `SIM_DT` から導く。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない（式と演算順を保てば）
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（凍結解除と設計判断が要る）

### [LOW] ピットの「brisk service」経路が名前のない定数の継ぎ足しで書かれている（ID: A2-2cd-17）
- 場所: crates/sim-driver/src/pit.rs:219-227（`bay_approach_weight`: 60.0, 10.0, 0.65, 0.1, 8.0）、246-254（4.0, 6.0, 0.9, 0.5, 0.55, 0.22）、630-636（-10.0, 0.24, 2.0, 1.6）、205-214（関数内 const）
- 該当箇所: `if self.brisk_service && d < -10.0 && psi.abs() < 0.24 && (t - lane_t).abs() < 2.0 { LEAVE_CAP_MPS + 2.0 * smoothstep((2.0 - (t - lane_t).abs()) / 1.6) }`
- 何が問題か: ファイル冒頭の定数群（BAY_LENGTH_M など）と違い、brisk 経路の数値は式に直書き。`brisk_service` は sim-core（world.rs:1396）と環境変数 RACING_BRISK_PIT（sim-session）から入る。
- 根拠: 該当行。
- 確度: 確実
- 直し方の提案: 定数に名前と出典（文書の節）を付ける。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（凍結解除と設計判断が要る）

### [HIGH] 2c/2d の範囲で、CI が検出しない超越関数の直接呼び出しが 12 か所（既知 3 件の外）（ID: A2-2cd-18）
- 場所:
  - crates/sim-driver/src/decision/hazard/eye.rs:480 `psi.tan()`、494 `slope.atan2(..)`、495 `ad.atan2(..)`、515 `other.yaw_rel.sin_cos()`、537 `psi.sin_cos()`（コミット d9006f34、2026-12-12）
  - crates/sim-driver/src/launch_line/merge_choice.rs:141 `ribbon.dt1(track, st).atan()`、155 `c.yaw_rel.sin()`（bb7c6a58、2026-12-21）
  - crates/sim-driver/src/launch_line/passing_release.rs:125 `(road_heading - own.sideslip).sin()`、168 `path.dt1(tr, at).atan()`、180 `car.yaw_rel.sin()`、185 `road_heading.sin()`、200 `it.yaw_rel.sin()`（fec0936f、2026-12-20）
- 該当箇所（例）: eye.rs:480 `let m=5.*(1.-ctx.track.frame_at(s).curvature*steady.t)*psi.tan();`
- 何が問題か: clippy.toml（plan B）は f64 の sin/cos/tan/atan/atan2/sin_cos を禁止し `DetMath::d*`（libm）を使う決まり。ここでは std 版（Windows では UCRT、CPU の FMA3 有無で結果が変わる）を呼んでおり、ネイティブ／WASM／別 CPU でビットが変わりうる。eye.rs は `use sim_math::DetMath` を持ち、同じファイル内で `dsin`/`datan2` を使っているのに、CrawlEscape だけ std 版。merge_choice.rs と passing_release.rs は DetMath を import していない。
- 根拠: `grep -nE "\.(sin|cos|tan|atan|atan2|sin_cos)\(" crates/sim-driver/src` で該当。ci.yml:35-41 の clippy は sim-driver を対象外にしており、コメントは「既知の違反3件」のままなので、これらは検出されない（2ab 担当範囲の増加分は A2-2ab-01）。いずれもグリッドスタート（launch_line）や旗付き停止車（eye）の製品経路。
- 確度: 確実（呼び出しの存在）。結果のビットが実際に変わるかは要確認
- 直し方の提案: 12 か所を `dsin/dcos/dtan/datan/datan2/dsin_cos` に置き換え、CI に sim-driver 用の件数固定の grep 検査を足す（例: `git grep -cE '\.(sin|cos|tan|atan2?|sin_cos|exp|ln|powf|hypot)\(' crates/sim-driver/src` が基準件数を超えたら失敗）。凍結解除と設計判断が要る（置換はダイジェストを変えうる）。
- ビット一致への影響: 変わる（置換すれば。std と libm が違う入力で）
- 凍結クレート: 触れる
- KJPC での確認: 要る（置換後のダイジェスト再凍結と受け入れの再実行）
- 修正の可否: 凍結クレート（凍結解除と設計判断が要る）。CI の件数検査だけは sim-driver に触れずに足せるが、ci.yml の変更でありクラウドでは CI 実行を確認できないので「安全に直せる」には入れない

### [LOW] 診断用の環境変数を毎 Tick 読み、製品ライブラリから stderr へ書く（ID: A2-2cd-19）
- 場所: crates/sim-driver/src/launch_line/passing_release.rs:210-213（`F1_PASSING_RELEASE_DIAG`）、crates/sim-driver/src/green_preparation.rs:355-362（`RACING_PREP_TRACE`）
- 該当箇所: `if std::env::var_os("F1_PASSING_RELEASE_DIAG").is_some() { eprintln!("F1_REACH,...") }`
- 何が問題か: 結果は変えないが、`certify_pass` が呼ばれるたびに環境変数を引く（std の環境ロックを取る）。UE に組み込まれた製品でも有効で、stderr への出力経路がライブラリに残る。
- 根拠: 該当行。
- 確度: 確実
- 直し方の提案: 診断は `#[cfg(feature = "diag")]` か、起動時に 1 回読んだ設定値を渡す形にする。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（凍結解除と設計判断が要る）

## tests/ とテスト全般

### [MEDIUM] 境界構造テスト T-DRV-06 が 49 ファイル中 7 ファイルしか見ず、環境変数・プロセス全体の static を禁止語に入れていない（ID: A2-2cd-20）
- 場所: crates/sim-driver/tests/driver.rs:533-597
- 該当箇所:
  ```
  let files: [(&str, &str); 6] = [ ("lib.rs", ...), ("model.rs", ...), ("perception.rs", ...), ("decision.rs", ...), ("planner.rs", ...), ("controller.rs", ...) ];
  let forbidden = [ "sim_core", "sim_wasm", "thread_rng", "SystemTime", "Instant", "std::time", "static mut", "lazy_static", "once_cell" ];
  ```
- 何が問題か: 「決定性・依存方向の境界」を守るテストが driver.rs を含む 7 ファイルしか読まない。green_preparation.rs の `std::env::var` と `static ENABLED: std::sync::OnceLock`（A2-2cd-13）、passing_release.rs の `std::env::var_os` は対象外のファイルにあり、禁止語にも `std::env` / `OnceLock` / `static ` がないので、このテストは通る。
- 根拠: 該当行。`git ls-files crates/sim-driver/src | wc -l` は 49。
- 確度: 確実
- 直し方の提案: `src/` 以下を再帰で全部読み（u11_source.rs の `rs_files` と同じ方法）、禁止語に `std::env`、`OnceLock`、`OnceCell`、`static ` を足す（既存の正当な使用は明示の許可リストにする）。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない（テストのみ）
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（テストだけでも sim-driver の tests/。凍結解除と設計判断が要る）

### [MEDIUM] 「旧コードとビット一致」を名乗るゴールデンテストが何度も再凍結され、元の性質を確かめていない（ID: A2-2cd-21）
- 場所: crates/sim-driver/tests/driver.rs:863-934（`t_drv_lateral_command_is_bitwise_head_at_or_below_45`）、crates/sim-driver/tests/no_signal_golden.rs:1-8, 213-231
- 該当箇所:
  ```
  /// ... 45 m/s 以下では、操舵指令は redesign 前（HEAD a1fb79a）の旧則と**ビット同一**。
  /// ... 値は旧コードで 1 回だけ記録し、変更しない。
  assert_eq!(h, 0x649c_1b9d_453c_8b08, "steer drifted from the HEAD law"); // re-frozen 2026-12-13: ... re-frozen 2026-11-13: ...
  ```
  no_signal_golden.rs: `//! The expected digests were recorded from the unmodified HEAD ... so equality shows that with no blue-flag maneuver active every Driver output stays bitwise identical to HEAD.` と、その下に 7 回分の「Re-frozen」コメント。
- 何が問題か: 説明は「旧則（旧 HEAD）とのビット一致」を主張するが、期待値はその後の意図的な変更のたびに新しいコードの出力で上書きされている。今は「直近に凍結した値からの変化」を検出する回帰テストで、名前と説明の性質（Amendment 2 の 45 m/s 以下の不変性、青旗なしでの B2 前との一致）は確かめていない。
- 根拠: 該当行のコメントに再凍結の履歴が残っている。
- 確度: 確実
- 直し方の提案: テスト名と説明を「回帰ダイジェスト」に改め、元の性質を確かめたいなら旧則を参照実装としてテスト内に持つ（predictive/tests.rs の `min_predicted_gap_reference` の形）。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（凍結解除と設計判断が要る）

### [LOW] 性能テスト T-DRV-05 が壁時計のしきい値で、他車なしの 1 台しか測らない（ID: A2-2cd-22）
- 場所: crates/sim-driver/tests/driver.rs:440-531
- 該当箇所: `assert!(new_us <= 1000.0, ...)`、`neighbours: &[],`、`assert!(per <= 25.0, "Driver::update {per:.3} us/call exceeds 25 us");`
- 何が問題か: 負荷の高い CI 機で揺れうる壁時計の判定。測るのは他車ゼロの経路だけで、Tick あたりの重い処理（青旗の窓探索 A2-2cd-01、gate T の全車×全サンプル、予測境界の 24 回二分探索）は測っていない。
- 根拠: 該当行。
- 確度: 確実
- 直し方の提案: 他車あり（例: 20 台・青旗あり）の計測を足し、しきい値は CI では緩く・ローカル計測は記録だけにする。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（凍結解除と設計判断が要る）

### [LOW] 空振りでも通る assert（ID: A2-2cd-23）
- 場所: crates/sim-driver/src/decision/hazard/tests.rs:770-775、crates/sim-driver/src/yielding.rs:3211-3217、crates/sim-driver/src/yielding.rs:3487-3494
- 該当箇所:
  - hazard/tests.rs:772 `if let Some(cmd) = e.step(&mut q, 5.0, clear_t, ds, haz_t, &[]) { assert!(...) }`（None なら何も確かめない）
  - yielding.rs:3214 `assert!(narrowed || sim.state() != YieldState::Hold, ...)`（Hold を抜ければ狭めを確かめない）
  - yielding.rs:3491 `assert!(returned_at.is_some() || narrowed_at.is_some_and(|d| d >= earliest), ...)`
- 何が問題か: 確かめたい分岐に入らなくても合格する。説明（「clear のまま t を保つ」「窓の後では狭める」）の性質が退行しても検出されない場合がある。
- 根拠: 該当行。
- 確度: 確実
- 直し方の提案: 前提（Some である、Hold のままである）を先に assert し、分岐を必ず通す。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（凍結解除と設計判断が要る）

### [LOW] launch_sweep.rs（167 行）はテストでしかコンパイルされず、製品から使われない（ID: A2-2cd-24）
- 場所: crates/sim-driver/src/lib.rs:54-55、crates/sim-driver/src/launch_sweep.rs:1-167
- 該当箇所: `#[cfg(test)] mod launch_sweep;`
- 何が問題か: `Sweep`（並走発進の同時刻掃引）はモジュールごと `cfg(test)` で、src のどこからも呼ばれない（`grep -rn "launch_sweep\|Sweep::new\|permits_lift" crates/sim-driver/src` は lib.rs の宣言のみ）。テストは自分自身を確かめているだけ。導入 411f1898（2026-12-13「...in isolation and expose field-wide launch audit」）。使われない古い道か、未配線の作りかけ。
- 根拠: 該当行と grep。
- 確度: 確実
- 直し方の提案: 使う予定がなければ削除、使うなら配線と閉ループのテストを用意する。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（凍結解除と設計判断が要る）

### [LOW] 毎 Tick の小さな確保・再計算と、車 ID を添字にした Vec の伸長（ID: A2-2cd-25）
- 場所: crates/sim-driver/src/predictive.rs:388-390（`let mut seen: Vec<u32> = Vec::new();`）と 479-483 の `seen.contains` による O(n²)、416・423（定数の `dexp` を毎回計算）、crates/sim-driver/src/traffic_gate.rs:282-287（全サンプル×全車で `projected_half_extents` の dsin/dcos を再計算）、crates/sim-driver/src/pit.rs:682（`give_way` で毎 Tick `Vec<PerceivedCar>` を collect）、crates/sim-driver/src/traffic_view.rs:147-150 と predictive.rs:391-393（`state.resize(id + 1)`）
- 該当箇所: traffic_view.rs `if state.len() <= id { state.resize(id + 1, [0.0; COMPONENTS]); }`
- 何が問題か: それぞれは小さいが、全車×全ドライバーで毎 Tick 回る。gate T では車の姿勢投影がサンプルに依らないのにループ内で計算している。ID を添字にした伸長は、ID が大きい（疎な）値だと巨大な確保になる（現状 ID は World の添字なので実害は低い）。
- 根拠: 該当行。
- 確度: 可能性高（コスト量は未計測）
- 直し方の提案: 車ごとの投影をループ外へ出し、`seen` は再利用バッファか印付けにし、定数は const にする。演算順を変えなければビットは同じ。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない（演算順を保てば）
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（凍結解除と設計判断が要る）

### [LOW] U11（真の消耗品状態を読まない）の検査が名前の文字列検索だけ（ID: A2-2cd-26）
- 場所: crates/sim-driver/tests/u11_source.rs:160-226
- 該当箇所: `assert_eq!(count(&code, "consumables"), 0, ...)`、`for name in ["consumables", "friction_limit", "grip_usage", "grip_factor", "wear"]`
- 何が問題か: 別名の補助関数や sim-vehicle 側のメソッド経由で読めば検出されない。合格基準が識別子の綴りに依存している（例えば `grip_usage` 合計 4 件という件数固定は、無関係なリファクタでも壊れる）。
- 根拠: 該当行。
- 確度: 確実（仕組みとして）
- 直し方の提案: 型で塞ぐ（Driver に渡す観測型から消耗品の真値を外す）か、検査対象を「sim_vehicle の該当型・フィールドを参照する式」に広げる。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（凍結解除と設計判断が要る）

### [INFO] 2c/2d の範囲での不変条件 1・知覚経路・#[ignore] の確認結果（ID: A2-2cd-27）
- 場所: 担当 31 ファイル全体
- 該当箇所: —
- 何が問題か: 問題ではない記録。
  - 不変条件 1: 担当ファイルに `VehicleState` の書き換え・`&mut VehicleState`・位置や速度の代入はない。出力はペダル・操舵・目標オフセット・速度上限で、制御量だけに作用する（pit/rejoin/eye/lock_release も同じ）。
  - 他車の真値: 担当ファイルは `obs.neighbours` を直接読まず、すべて遅延・ノイズ入りの `TrafficView` 経由（yielding の gate T も driver.rs:1292-1293 で `view.snapshot()` を渡す）。自車の真値を読むのは lock_release（前輪スリップ、文書化された触覚）、rejoin の OverturnSample（自車の姿勢）、dash（センサモデル経由）。
  - `#[ignore]`: 担当範囲には 0 件（sim-driver 全体では lateral_control.rs の 2 件のみ、2ab 担当）。
  - HashMap/HashSet・時刻・スレッド・unsafe: 担当範囲には 0 件（lib.rs に `#![deny(unsafe_code)]`）。
  - sqrt は IEEE で正確に丸められるので対象外。r5b.rs の `mul_add` は誤差項のみで、全プラットフォームで正しく丸められる。
  - sim-driver の `serde` フィーチャは src ではテストの gating（`cfg(all(test, feature = "serde"))`）にしか使われていない。
- 根拠: grep（`VehicleState|\.neighbours|HashMap|HashSet|Instant|SystemTime|thread|unsafe|#\[ignore`）と通読。
- 確度: 確実
- 直し方の提案: —
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: —

