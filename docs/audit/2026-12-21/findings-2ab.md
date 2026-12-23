# 段階 2（2a・2b）指摘 — 担当 2ab

対象コミット: abd3c6a0（クラウドのクローン、/home/user/audit/repo）。sim-driver は凍結クレート。直し方の提案はすべて「凍結解除と設計判断が要る」。

## 2a/2b 共通・driver.rs

### [HIGH] sim-driver の超越関数の直接呼び出しが既知の 3 件から 6 件に増えている（ID: A2-2ab-01）
- 場所: crates/sim-driver/src/driver.rs:2092、crates/sim-driver/src/engagement.rs:1561、crates/sim-driver/src/engagement.rs:1562（新規 3 件）。既知の 3 件は driver.rs:1782、engagement.rs:1581、hot_wide.rs:95
- 該当箇所:
  - driver.rs:2092 `let lateral = perceived.speed * (yaw - perceived.sideslip).sin();`
  - engagement.rs:1561 `let xrate = peer.s_dot - i.perceived.speed * groundspeed_yaw.cos();`
  - engagement.rs:1562 `let yrate = peer.t_dot - i.perceived.speed * groundspeed_yaw.sin();`
- 何が問題か: clippy.toml（plan B）は `f64::sin/cos` を禁じ `DetMath::dsin/dcos`（libm）を使う決まりだが、CI の clippy は sim-driver（とそれに依存するパッケージ）を対象から外しているため、既知 3 件のあとに 3 件が入っても検出されない。ネイティブ（各 OS の C ランタイム）と WASM で結果のビットが変わりうる。
- 根拠: `grep -nE "\.(sin|cos|...)\(" ` で 2a/2b の範囲に 6 件。`git blame` で driver.rs:1782（2026-12-09）・engagement.rs:1581（12-06）・hot_wide.rs:95（12-06）は ci.yml のコメント（`driver.rs の sin、engagement.rs / hot_wide.rs の cos`、2026-12-12 追加）以前、driver.rs:2092 は 2026-12-15、engagement.rs:1561-1562 は 2026-12-21 のコミット b782062c。ci.yml:35-41 の clippy は `-p sim-math -p sim-track -p sim-vehicle -p sim-line -p sim-race` のみ。driver.rs と engagement.rs はどちらも `use sim_math::DetMath;` を持つのに std 版を呼んでいる。
- 確度: 確実（存在と CI の穴）／ビット差が実際に出るかは要確認
- 直し方の提案: 6 件を `dsin/dcos` に置き換え、CI に sim-driver 用の「既知 N 件を超えたら失敗」する grep 検査（例: `git grep -cE '\.(sin|cos|...)\(' crates/sim-driver/src` の件数固定）を足す。凍結解除と設計判断が要る（置換はダイジェストを変えうる）。
- ビット一致への影響: 置換すると変わる可能性あり（同一プラットフォームでも std と libm で最下位ビットが違うことがある）
- 凍結クレート: 触れる
- KJPC での確認: 要る（Windows ネイティブと WASM のダイジェスト比較）
- 修正の可否: 凍結クレート（CI 側の件数検査の追加だけなら凍結外で安全に直せるが、本体の置換は凍結解除が要る）

### [MEDIUM] 発進の譲り合いに Aoyama Ring 専用の駅区間 280〜345 m が直書きされている（ID: A2-2ab-02）
- 場所: crates/sim-driver/src/driver.rs:1818（ほか driver.rs:845、driver.rs:1658 のトラック名比較、crates/sim-driver/src/lateral.rs:242-243 `AOYAMA_PAIRED_TURN_EXIT_S = 280.0` / `AOYAMA_PAIRED_BLEND_M = 180.0` とその使用 lateral.rs:282, 301）
- 該当箇所: `let isolated = (280.0..=345.0).contains(&perceived.s) && open_ahead;` ／ `&& obs.track.name() == "Aoyama Ring"`
- 何が問題か: 走行 AI の判断がトラック名の文字列と、特定コースの弧長区間に結びついている。`isolated` は `paired_start` が真なら効くが、`paired_start` は `centre_grid`（Formula グリッド）だけでも真になり、こちらはトラック名で絞られていない。別コースを足すと、280〜345 m 付近で根拠のない「並走なのでブレーキ不要」扱い（`set_start_yield_coast(true)`）が起きる。
- 根拠: driver.rs:1655-1662 で `grid = if self.centre_grid { CentrePaired } else if (...) && obs.track.name() == "Aoyama Ring" { Paired }`、`paired_start = grid != Reference`。driver.rs:1796 `if paired_start && shoulder.is_none()` の中で 1818 が評価され、結果は 1890 `self.planner.set_start_yield_coast(yield_is_parallel)` に渡る。assets/tracks には現在 aoyama_ring しかないため今は顕在化しない。rejoin.rs:723 にも同種の名前比較がある（2d の範囲）。lateral.rs の Aoyama 定数は `GridLane::CentrePaired`（トラック名で絞られない）でも使われ、`track.signed_delta_s(0.0, s)`（スタートラインからの距離）で評価される。
- 確度: 可能性高
- 直し方の提案: 区間とコース固有の可否はトラック資産（track.json や venue）側の属性にし、AI は属性を読むだけにする。凍結解除と設計判断が要る。
- ビット一致への影響: Aoyama の結果は変えずに直せる（属性の値を同じにすれば）
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

### [MEDIUM] 発進の譲り合い Y1（横の接近判定）は製品経路で常に無効、テストだけが通る（ID: A2-2ab-03）
- 場所: crates/sim-driver/src/driver.rs:1784-1785、driver.rs:4029-4040、テスト driver.rs:4161-4190
- 該当箇所: `let crossing: Option<f64> = None;` `let _ = ego_t_dot;` ／ `if let Some(ego_t_dot) = crossing {`
- 何が問題か: `start_yield` の Y1a/Y1b 分岐は、唯一の製品呼び出しが `crossing = None` を渡すため到達しない。テスト 4 本（y1_*）は `Some(..)` を渡してこの死んだ分岐だけを確かめている。`let _ = ego_t_dot;` は配線を外した跡。
- 根拠: `start_yield(` の呼び出しは driver.rs:1786 の 1 か所（ほかは tests モジュール内）。
- 確度: 確実（コードで呼び出しが 1 か所）
- 直し方の提案: Y1 を戻すなら `crossing: Some(ego_t_dot)` を設計判断のうえで配線、戻さないなら分岐と y1_* テストを消す。凍結解除と設計判断が要る。
- ビット一致への影響: 消すだけなら変わらない／配線すると変わる
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

### [MEDIUM] テスト専用の操作口が製品の公開 API にそのまま出ている（cfg や feature で囲われていない）（ID: A2-2ab-04）
- 場所: crates/sim-driver/src/driver.rs:2694, 3178, 3265, 3339, 3345, 3357, 3379, 3385, 3391, 3396, 3400, 3406, 3412, 3417, 3422（`*_for_tests` 15 個）。比較: driver.rs:2469-2472 `force_g_plan` だけは `#[cfg(feature = "grip-belief-override")]`
- 該当箇所: `pub fn set_safety_off_for_tests(&mut self, off: bool) {` （他車の安全上限と車間則を丸ごと捨てる: driver.rs:1186-1188 `interaction = Interaction::none(a_brake, tau);`）
- 何が問題か: 安全上限を切る・スロットルを頭打ちにする・ミスを強制する・Pressure を強制する等のテスト用フックが `pub` のまま毎 Tick の update に分岐として入っている。製品の呼び出し元は無い（sim-core/sim-session の src に呼び出し 0 件）が、同じ目的の `force_g_plan` だけは feature で隔離されており方針が混在している。
- 根拠: 各 setter について `git grep "\.<name>("` で crates/*/src（sim-driver 以外）の呼び出し 0 件、テストのみ。update 内の分岐: driver.rs:817-822（brake/entry scale）、1182-1188、2335-2339、1385（own_probe）。
- 確度: 確実
- 直し方の提案: `grip-belief-override` と同じく `test-hooks` feature の下に置く（sim-core の dev-dependencies でだけ有効化）。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない（既定値 None/false のまま）
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

### [MEDIUM] 設定用 setter が Driver に約 60 個あり、`road_grid` などの用途の違うフラグが無関係な式の分岐に流用されている（ID: A2-2ab-05）
- 場所: crates/sim-driver/src/driver.rs:363-460（フィールド群）、2551-2555（コーナーミスの式が `road_grid` で変わる）、1503-1507（車体ヨーの基準が `road_grid` で変わる。A2-2ab-10）、1076（GapFix の `road_grid`）
- 該当箇所: `let f = if self.road_grid { ... early_brake_scale(draw, size, v, a) } else { (1.0 - draw * size).max(CM_OVERSLOW_MIN) };`
- 何が問題か: 「市販車グリッドで並べたか」というグリッド準備のフラグが、コーナーミスの大きさの式・自車の向きの座標系・車間補正にまで効く。製品の設定（sim-session）と各テストで、どの組み合わせを通っているかを追うのが難しい（つぎはぎ）。同じく `start_lanes`・`green_prep.enabled`・`clear_road_release`・`centre_grid`・`road_grid` の 5 つを `&&` で組んだ条件が update の中に何度も現れる（driver.rs:840-861, 1078-1082, 1648-1662, 1725-1735 ほか）。
- 根拠: driver.rs:2547-2555 `let f = if self.road_grid { ... }`。setter の呼び出し元を `git grep` で調べると、61 個の setter のうち製品経路（crates/sim-core/src/world.rs, crates/sim-session/src/lib.rs）から呼ばれるもの 44、テストからだけ呼ばれるもの 17（`set_attack_commits_enabled` を含む）。
- 確度: 確実（構造の事実）
- 直し方の提案: スイッチを「製品プリセット」単位の 1 つの設定構造体にまとめ、グリッドの種類と車の性質を別の値で渡す。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない（まとめるだけなら）
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

### [MEDIUM] 制御判断がテレメトリ用の文字列トークンで分岐している（14 か所）（ID: A2-2ab-06）
- 場所: crates/sim-driver/src/driver.rs:1610、crates/sim-driver/src/engagement.rs:1384, 1655（`matches!(self.return_decision, "traffic" | "geometry")`）, 3340（`matches!(self.return_decision, "traffic" | "closing_on_opponent")`）、crates/sim-driver/src/engagement/release_pace.rs:315, 375, 393, 404, 439, 481, 493, 508, 522-523, 595
- 該当箇所: `&& self.engagement.status().return_decision != "-"` ／ `&& self.return_decision == "traffic"` ／ `self.return_decision == "path_in_motion"`
- 何が問題か: `return_decision` は「レースのトレース用の安定したトークン」（engagement.rs:373-377 の説明）として作られた `&'static str` だが、戻りの保持・速度の制限・横目標の保持といった制御の分岐がこの文字列の一致で決まっている。表示用の文言を変える・打ち間違えるとコンパイルは通ったまま挙動とダイジェストが変わる。driver.rs:1610 は判定のためだけに大きな `EngagementStatus`（Copy、カウンタ約 60 個を含む）を組み立てている。
- 根拠: `grep -n '_decision == "\|_decision != "' ` で上記。`return_decision` の型は `&'static str`（engagement.rs:377, 950）。
- 確度: 確実
- 直し方の提案: 戻りの判定結果を列挙型で持ち、トレース用の文字列はその列挙から作る。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない（同じ分岐を列挙で表すだけなら）
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

### [LOW] 前車加速度の 7 サンプル履歴と推定が 2 関数にコピーされている（ID: A2-2ab-07）
- 場所: crates/sim-driver/src/driver.rs:3036-3080（brake_with_lead_cap）、3089-3145（abort_feasible_cap）
- 該当箇所: `while hist.len() > 7 { hist.pop_front(); }` ／ `let a_l = if hist.len() == 7 { (c.s_dot - hist[0].1) / (6.0 * SIM_DT) } else { 0.0 };`（両方にほぼ同文）
- 何が問題か: 同じ「ID が変われば消す・7 個に切る・6 Tick 差分で加速度」を 2 か所に持つ。片方だけ直すと食い違う。BP1 の履歴はスイッチに関係なく毎 Tick 積まれる。
- 根拠: 両関数の本文。
- 確度: 確実
- 直し方の提案: 小さな `LeadAccelHistory` 型にまとめる。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない（演算順を保てば）
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

### [LOW] doc コメントが途中に関数を挟んで壊れている・別の関数に付いている（ID: A2-2ab-08）
- 場所: crates/sim-driver/src/driver.rs:2969-2978、3369-3373、3416、3916、engagement.rs:67（`The straight interval is unchanged.//! * **Qualifying overlap...` と 2 行が 1 行に潰れている）、engagement.rs:906-908（もう無い A2-1・A2-2 スイッチの説明が `refusals` に付いている）、engagement.rs:1168（`set_meet_jump_guard` の説明が AA2 のもの）、engagement.rs:1394（`target_offset` の説明が `abort_speed_cap` に付いている）、attack.rs:70-72（`braking_ahead` の説明が `in_braking_zone` に付いている）、controller.rs:363-365（`set_tyre_save` の説明が `set_handling` に付いている）、planner.rs:663-667（`set_late_braking`・`set_gap_floor_at_lead` の説明が 3 つまとめて `set_fast_speed` に付いている）
- 該当箇所: 2969 `/// APP1 fix S2 (telemetry): ... None before the first` の直後に `has_room_obligation` が挟まり、2977 `/// update or with the switch off.` が `side_clearance_debug` に付く。3369-3372 は `clear_anomalies_for_tests` 向けの説明と `#[doc(hidden)]` が 2 重に `lead_model_decel_pace_for_tests` に付く。3416 `set_brake_scale_for_tests` の説明「every new lateral transition uses the fast set-up length」は実装（ミスの制動スケールを毎 Tick 上書き、driver.rs:817-819）と違う。3916 の `START_H_HOLD_S` 用の説明が `start_merge_clear` に付く。
- 何が問題か: 生成文書と実装が食い違い、誤解を招く。
- 根拠: 各行。
- 確度: 確実
- 直し方の提案: コメントを正しい項目へ移す。凍結解除が要る（コメントのみ）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

### [LOW] `diag_gate` は 4 要素のうち [2] しか数えられていない（ID: A2-2ab-09）
- 場所: crates/sim-driver/src/driver.rs:376-379, 1690, 2994-2997
- 該当箇所: `diag_gate: [u32; 4]` の説明は「(a) lead, (b) lag, (c) beside, tuck-in」だが、加算は 1690 `self.diag_gate[2] += 1;` のみ
- 何が問題か: 公開テレメトリ `start_gate_debug()` の 0,1,3 番は常に 0（使われない古い道）。
- 根拠: `grep -n diag_gate driver.rs` で加算 1 か所。
- 確度: 確実
- 直し方の提案: 使わない要素を消すか、説明を直す。凍結解除が要る。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

### [HIGH] 側方クリアランスと部屋の義務で、自車の向きだけ走行線基準・他車はトラック接線基準のまま比べている（road_grid 以外）（ID: A2-2ab-10）
- 場所: crates/sim-driver/src/driver.rs:1503-1512（使われる先: 1561-1573 `side_clearance_target_with_room`、1540-1552 `room.update`、1599 `side_clamped` 後の比較）
- 該当箇所:
  ```
  // The observer reports heading error against its *racing line*. Other bodies
  // use the track tangent. Project both footprints in that same coordinate frame.
  let body_yaw = if self.road_grid {
      wrap_angle(perceived.heading_error + obs.trajectory.heading_offset_at(s_p))
  } else {
      perceived.heading_error
  };
  ```
- 何が問題か: コメントのとおり `heading_error` は走行線に対する角、他車の `yaw_rel` はトラック接線に対する角（perception.rs:83「トラック接線に対する車体ヨー相対角」）。座標をそろえる直しが市販車グリッドのときだけ入っており、GT3・Formula・既定のレースでは自車の足跡の投影幅が走行線の向きの分だけずれる（`heading_offset` が 0.1 rad なら半長 2.3 m で約 0.23 m）。
- 根拠: 同じ関数の 2112-2117 では road_grid に関係なく `wrap_angle(perceived.heading_error + obs.trajectory.heading_offset_at(s_p))` に直してから `EgoBody` を作っている。assemble_truth（driver.rs:2386-2395）で `heading_error = yaw - track_tan_yaw - traj_heading`。
- 確度: 可能性高（ずれの大きさと接触への影響は長時間テストで要確認）
- 直し方の提案: 全グリッドで接線基準にそろえる。ただし GT3/Formula のダイジェストが変わるので、凍結解除と設計判断が要る。
- ビット一致への影響: 変わる
- 凍結クレート: 触れる
- KJPC での確認: 要る（GT3 観戦プリセットでの接触・並走の見え方）
- 修正の可否: 凍結クレート

## 2a・controller.rs

### [MEDIUM] 操舵則（トレイルブレーキ時の逆操舵の先読み）が車の表示名の文字列で切り替わる（ID: A2-2ab-11）
- 場所: crates/sim-driver/src/controller.rs:399-404（使われる先: controller.rs:586-590）
- 該当箇所:
  ```
  trail_braking_lead: matches!(
      params.name.as_str(),
      "GT Crest" | "GT Flare" | "GT Ridge" | "GT Mesa" | "GT Ion"
  ),
  ```
- 何が問題か: 車種 spec の `name`（assets/vehicles/gt3_*.spec.json の表示名）を変えると、物理パラメータが同じでも AI の操舵則が黙って変わり、GT3 のダイジェストが動く。表示名と挙動の結合はつぎはぎ。`prepare_grid` も別経路で同じフラグを真にする（controller.rs:371）。
- 根拠: 同行と assets/vehicles/gt3_{crest,flare,ion,mesa,ridge}.spec.json の `"name"`。
- 確度: 確実
- 直し方の提案: spec に明示の属性（例 `driver_hints.trail_braking_lead`）を持たせ、名前比較をやめる。凍結解除と設計判断が要る。
- ビット一致への影響: 属性を同じ値にすれば変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

### [LOW] ウェイク込みの制動能力の計算が 3 か所にある（ID: A2-2ab-12）
- 場所: crates/sim-driver/src/braking.rs:24-44、crates/sim-driver/src/controller.rs:1025-1043（tyre_brake_pedal_cap）、controller.rs:1097-1112（deliverable_brake_decel）
- 該当箇所: braking.rs `let a_tyre = base_tyre.min(wake_tyre).min(env.max_brake_decel);` ／ controller.rs `self.envelope.tyre_brake_decel(v, 0.0, mu_s, a_lat).min(adjusted.tyre_brake_decel(v, 0.0, mu_s, a_lat))`
- 何が問題か: 「中立なら元の式、そうでなければ調整済み envelope と元の小さいほう」を 2 ファイルで別々に書いている。braking.rs の抗力は `adjusted.cd_a`、controller.rs の deliverable は `env.cd_a` で、どちらかを直すと Planner と Controller の制動能力の整合（TASK-2-32 の目的）が崩れやすい。
- 根拠: 各関数本文。
- 確度: 確実（重複の事実）
- 直し方の提案: braking.rs の 1 関数に寄せ、Controller もそれを呼ぶ。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない（演算順を保てば）
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

## 2a・lateral.rs

### [LOW] `f64::powi` が clippy の禁止リストに無く、経路の補間（製品経路）で使われている（ID: A2-2ab-13）
- 場所: crates/sim-driver/src/lateral.rs:420、crates/sim-driver/src/planner.rs:271、crates/sim-driver/src/driver.rs:124、crates/sim-driver/src/lateral_control.rs:130
- 該当箇所: `let f = 10.0 * u.powi(3) - 15.0 * u.powi(4) + 6.0 * u.powi(5);`
- 何が問題か: Rust 標準の `powi` は精度が規定されていない（実装・最適化の有無でまるめの順序が変わりうる）とされるが、clippy.toml の `disallowed-methods` は `powf` だけを禁じ `powi` を載せていない。plan B（ネイティブ/WASM ビット一致）の網の外にある。
- 根拠: clippy.toml の一覧に `f64::powi` が無い。上記 4 か所は OffsetPath の 5 次補間（planner.rs:271）・LanePath の合流（lateral.rs:420）・市販車のミスの式（driver.rs:124）・ゲイン設計（lateral_control.rs:130。こちらは `0.5_f64.powi(n)` で 2 の累乗なので誤差は出ない）。
- 確度: 要確認（整数乗はどの実装でも反復二乗でほぼ同じになるため、実際に差が出るかは未確認）
- 直し方の提案: `u*u*u` などの明示の積に直すか、DetMath に整数乗を足して clippy で `powi` を禁じる。凍結解除と設計判断が要る。
- ビット一致への影響: 不明（明示の積の順序次第で変わりうる）
- 凍結クレート: 触れる
- KJPC での確認: 要る（ネイティブと WASM のダイジェスト比較）
- 修正の可否: 凍結クレート

### [LOW] `LanePath` が 2×401 個の f64（約 6.4 KB）を値で持ち、`Plan`/`PlanOffset`/`LateralPath` が `Copy` のため毎 Tick 何度も複写される（ID: A2-2ab-14）
- 場所: crates/sim-driver/src/lateral.rs:219-240（`samples: [f64; LANE_SAMPLES], gs: [f64; LANE_SAMPLES]`）、lateral.rs:470-477（`#[derive(Clone, Copy, ...)] pub enum LateralPath`）、planner.rs:93-94・309-321（`Plan`・`PlanOffset` が Copy）
- 該当箇所: `pub(crate) const LANE_SAMPLES: usize = 401;`
- 何が問題か: enum の大きさは最大の変種で決まるので、Offset/Settling しか使わない通常走行でも `LateralPath` は約 6.4 KB になり、`self.last_plan = plan`、`committed_offset = self.last_plan.offset.map(|o| o.lateral)`、`planner.lateral_path()` の戻り値などで複写される。
- 根拠: 型定義。driver.rs:839（committed_offset）、driver.rs:2335（last_plan）、driver.rs の `self.planner.lateral_path()` 呼び出し多数。
- 確度: 可能性高（量の見積もりは要計測）
- 直し方の提案: `LanePath` の表を `Arc<[f64]>` 等で外に持つ。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

### [LOW] `check_geometry` と `check_geometry_realised` の報告組み立てが重複している（ID: A2-2ab-15）
- 場所: crates/sim-driver/src/lateral.rs:907-970、1004-1096
- 該当箇所: 両関数の冒頭の `let mut report = GateReport { pass: false, denominator_ok: true, ... points: 0 };` と非有限入力の早期 return、`max_heading_add`/`max_envelope_ratio` の NaN 扱い
- 何が問題か: 片方だけ直すと NaN の扱いが食い違う（現に realised 版は非有限入力で `body_ok` を偽にしない）。
- 根拠: 両関数本文。
- 確度: 確実（重複の事実）
- 直し方の提案: 集計を小さな構造体のメソッドに寄せる。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

## 2a・lateral_control.rs

### [INFO] 横ゲイン表はプロセス全体の静的キャッシュ（Mutex<HashMap>）で、各行は Tick 中に遅延計算される（ID: A2-2ab-16）
- 場所: crates/sim-driver/src/lateral_control.rs:632-644（`static CACHE: OnceLock<Mutex<HashMap<[u64; 14], Arc<LateralGains>>>>`）、646-649（`row()` の `get_or_init(|| compute_row(..))`）、controller.rs:691（`self.lateral.at(v_s)`）
- 該当箇所: `self.rows[i].get_or_init(|| compute_row(&self.model, self.dt, i))`
- 何が問題か: 結果はキー（モデルの全 f64 のビット列と dt）だけの純関数なので決定性は保たれ、HashMap は検索だけで反復しないため順序の問題もない。ただし (1) グローバル状態であり、キャッシュは消えずに spec×precision の組の数だけ増える、(2) Riccati 反復（最大 20,000 回）と固有値計算が、初めてその速度帯に入った Tick の中で走る（初回レースのコマ落ちの原因になりうる）。
- 根拠: 同行。`LateralGains::shared` は `Controller::new`（controller.rs:435-438）から呼ばれる。
- 確度: 確実（構造）／負荷の大きさは要計測
- 直し方の提案: Driver 生成時に全行を先に計算するか、レース単位の所有に変える。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

## 2a・planner.rs

### [LOW] Planner の先読み区間長の式が `braking_horizon` と本体で二重に書かれている（ID: A2-2ab-17）
- 場所: crates/sim-driver/src/planner.rs:396-402（`pub(crate) fn braking_horizon`）、planner.rs:1152-1156（update 内のインライン）。`braking_horizon` を使うのは ownership.rs:469 と predictive.rs:570
- 該当箇所: `let horizon = clamp(v * v / (2.0 * a_ref) + LOOKAHEAD_MARGIN_M, HORIZON_STEP_M, H_MAX,);`
- 何が問題か: 攻撃側の所有権予測（ownership/predictive）が「Planner と同じ先読み」を前提にしているのに、Planner 本体は関数を使っていない。片方の式を変えると予測と実際の計画が黙ってずれる。
- 根拠: 両方の本文が同じ式。
- 確度: 確実
- 直し方の提案: Planner 本体も `braking_horizon(v, a_ref)` を呼ぶ。凍結解除が要る（演算は同一なのでビット不変のはず）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

## 2b・engagement.rs

### [MEDIUM] 読まれないテレメトリ `refusals` が製品経路で 1 台あたり最大 6 万件（約 5 MB）積まれ続ける（ID: A2-2ab-18）
- 場所: crates/sim-driver/src/engagement.rs:906-909（フィールド）、2017-2033（`note_refusal`）、2125, 2146, 2164（呼び出し）、driver.rs:2965-2967（`commit_refusals()`）
- 該当箇所: `if self.refusals.len() < 60_000 { self.refusals.push(CommitRefusal { ... }); }`
- 何が問題か: Pressure 中に追い越しの確定を断るたび（最短で毎 Tick）1 件 88 バイト前後を追記し、消さない。`attack_commits_enabled` は既定で `true`（driver.rs:587）なので通常のレースで動く。読み手は `crates/sim-session/examples/archive/battle_attr.rs` だけ（`git grep commit_refusals`）。20 台なら最大約 100 MB を製品で抱える。
- 根拠: 上記の行と呼び出し元検索。`CommitRefusal` は u64・u32・f64×8・u8・bool。
- 確度: 確実（上限と追記の条件）／実際の件数は要計測
- 直し方の提案: 既定オフのテレメトリスイッチの下に置くか、件数の小さいリングにする。凍結解除と設計判断が要る。
- ビット一致への影響: 変わらない（制御は読まない）
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

### [LOW] 何もしないスイッチ `bwl` と、`let _ = d_end;` の消し忘れ（ID: A2-2ab-19）
- 場所: crates/sim-driver/src/engagement.rs:998-1002（`#[allow(dead_code)] bwl: bool`）、1209-1212（`set_brake_with_lead`）、2565（`let _ = d_end;`）
- 該当箇所: `/// Contract BP1 (switch, revised 2): retained for switch plumbing only; ...` `#[allow(dead_code)] bwl: bool,`
- 何が問題か: `Driver::set_brake_with_lead`（driver.rs:3024-3027）は Driver 側のフラグと engagement の `bwl` の両方を立てるが、engagement 側は誰も読まない（使われない古い道）。`let _ = d_end;` は引数を黙らせるだけの跡。
- 根拠: `grep -n "self.bwl" engagement.rs` で代入のみ。
- 確度: 確実
- 直し方の提案: 消す。凍結解除が要る。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

### [LOW] 同じ定数・同じ判定が複数ファイルに別名でコピーされている（ID: A2-2ab-20）
- 場所: 曲がり始めの曲率 0.004: driver.rs:223 `TURN_IN_KAPPA`、engagement.rs:631 `TURN_IN_KAPPA_ENG`、hot_wide.rs:16 `KAPPA_TURN`。6 m の前倒し: driver.rs:226 `S_D_LEAD_M`、engagement.rs:633 `S_D_LEAD_ENG_M`。「プロファイルが下がる」判定: attack.rs:53, 66-68 `decreasing`、engagement.rs:479-482, 662-668（`corner_time` 内の同じクロージャ）。スクラブ率 0.5: driver.rs `CM_HOT_K` と hot_wide.rs:27 `SCRUB_SHARE`
- 該当箇所: `pub const TURN_IN_KAPPA_ENG: f64 = 0.004;` ／ `const KAPPA_TURN: f64 = 0.004;`（コメント「the turn-in of `driver::TURN_IN_KAPPA`」）
- 何が問題か: 一方だけ調整すると、開始判定（driver）と set-up/TI（engagement）とワイド走行（hot_wide）で「曲がり始め」の位置が食い違う。
- 根拠: 各定義。
- 確度: 確実
- 直し方の提案: 1 か所に定義して参照する。凍結解除が要る。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

### [LOW] ミラー位置の定数が gt_proto_a のフロントオーバーハング 0.98 m 固定で、全車種に使われる（ID: A2-2ab-21）
- 場所: crates/sim-driver/src/engagement.rs:531-533、使用: engagement.rs:2980, 3223、ownership.rs:580、room.rs:210
- 該当箇所: `pub const MIRROR_MINUS_AXLE_M: f64 = 1.9 - 0.98;`（説明「0.98 m `gt_proto_a` front overhang」）
- 何が問題か: spec には車ごとの `front_overhang` がある（formula_x 1.23、gt3_mesa 1.03、gt3_ion 0.977 など）のに、追い越しの条件 M・部屋の義務の閾値・所有権の閾値が一律 0.98 m で計算される。Formula では 0.25 m ずれる。
- 根拠: assets/vehicles/*.spec.json の `front_overhang`。
- 確度: 確実（値の食い違い）／挙動への影響の大きさは要確認
- 直し方の提案: 自車と相手の spec から求めるか、設計上の固定値ならその旨を契約文書に書く。凍結解除と設計判断が要る。
- ビット一致への影響: 直すと変わる
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

### [MEDIUM] `apply_release_pace` は 3 つのプリセット用フラグと文字列トークンを組み合わせた特例の積み重ねになっている（ID: A2-2ab-22）
- 場所: crates/sim-driver/src/engagement/release_pace.rs:297-678（`apply_release_pace`、約 380 行の 1 関数）。フラグの出どころ: driver.rs:2856-2878（`prepare_formula_grid` → `formula_release`、`prepare_road_grid` → `production_release`、`set_clear_road_release` → `clear_road_release`）
- 該当箇所: `let holding_clear = self.clear_road_release && self.return_decision == "path_in_motion" && i.mode == DriverMode::FreeAir && fresh && p.heading_error.abs() <= 0.18 && i.speed_profile.v_at(p.s) >= 35.0 && ...`
- 何が問題か: 追い越しを諦めたあとの速度の扱いが「乾いた観戦プリセットか」「Formula グリッドか」「市販車グリッドか」で別々の例外として足されており、それぞれに 0.18 rad・35 m/s・0.25 rad・0.1 m/s など根拠の書かれていない閾値が付く。`decision` の値で 6 通り以上に分かれ、どの組み合わせがテストで通っているかを追えない（つぎはぎ）。
- 根拠: 関数本文。フラグはグリッドの種類（車の性質ではない）から立つ。engagement/tests.rs と attack_tests.rs のうちこの関数に触れるものは下の reads 記録を参照。
- 確度: 確実（構造の事実）
- 直し方の提案: 「後続に道を譲る」「保持ルートを続ける」「速度の上限を外す」を独立した判定に分け、プリセット依存の分岐を設定値に置き換える。凍結解除と設計判断が要る。
- ビット一致への影響: 分け方次第で変わる
- 凍結クレート: 触れる
- KJPC での確認: 要る（GT3・Formula・市販車プリセットでの追い越し後の挙動）
- 修正の可否: 凍結クレート


### [MEDIUM] assess_with_fix の road_grid / 対組の圧縮の追加分岐が、根拠のない定数の継ぎ足しで、単体テストもない（ID: A2-2ab-23）
- 場所: crates/sim-driver/src/interaction.rs:795-859（paired_compression_bound）, 884-887, 924-935（road_closure）, 959-971（compression）; 有効化は crates/sim-driver/src/driver.rs:1077-1082
- 該当箇所:
  - 810 `let response = tau.max(0.45);` / 814 `let padding = SIDE_CLEARANCE_M * 0.5;`
  - 931-934 `let dt = (gap_b.max(0.) / closing.max(1.)).min(0.35); ... closing > 3.0 && gap_b < closing * 0.73 && near.abs() < reach && moved.abs() < reach + 0.08`
  - 966-967 `.clamp(0.0, 7.0)` / `safe_speed((c.s_dot - decel * 0.32).max(0.), ...)`
  - 884 `let paired_traffic: Vec<_> = if fix.paired_compression && pair.is_some() { cars.by_ref().collect() } ...`
- 何が問題か: 安全側の速度上限（v_safe）を決める中心の関数に、road_grid フラグと「対組の圧縮」用の分岐が3つ後から足されている。0.45 s, 0.35 s, 0.73, 0.08 m, 7.0 m/s², 0.32 s などの定数は名前も出典の注記もなく、ファイル冒頭の定数群（名前と根拠つき）と書き方が揃っていない。この部分だけ rustfmt が当たっていない（`(nl,nw)`, `{ return None; }`, `} else { bound }` の入れ子）。paired_compression が立つと毎 Tick 全車を Vec に集め、候補ごとに全車を走査する（O(n²)、24台なら小さいが毎 Tick の確保）。
- 根拠: interaction.rs のテスト（1050-1898）で GapFix を作るのは 1402, 1406, 1412 の3か所だけで、どれも `road_grid: false, paired_compression: false`。road_closure / compression / paired_compression_bound を直接確かめる単体テストはない。製品では road_grid（市販車グリッド）と、sim-session/src/lib.rs:1366-1370 で 5/8 周の GT3 観戦構成のとき環境変数 RACING_EXPERIMENTAL_GREEN_PREP が "0" でない限り立つ green_prep.enabled（driver.rs:1078）で有効になる。統合テストは crates/sim-session/tests/aoyama_launch.rs（発進から 900 Tick）が通るだけ。CI には rustfmt の確認手順がない（.github/workflows/ci.yml は rustfmt を入れるだけで `cargo fmt --check` を回さない）。
- 確度: 確実（分岐・定数・テストの有無）。挙動が誤っているかは要確認。
- 直し方の提案: 各定数に名前と根拠（どの観測・どのレースの事例か）をつけ、road_closure / compression / paired_compression_bound それぞれに「立つ場合・立たない場合」の単体テストを足す。paired_traffic は既存の候補配列を借りる形にして確保をなくす。凍結解除と設計判断が要る。
- ビット一致への影響: 定数の命名・テスト追加・整形だけならなし。確保をやめる変更も結果は同じはず（順序が変わらない限り）。
- 凍結クレート: はい（sim-driver）
- KJPC での確認: 不要（定数の根拠を作者に確認できるなら望ましい）
- 修正の可否: 凍結クレート（sim-driver の変更で、凍結解除と設計判断が要る）

### [LOW] predicted_drift の説明が「in-path 判定と同じ唯一の横予測」と言うが、in-path 判定は別の予測を使っている（ID: A2-2ab-24）
- 場所: crates/sim-driver/src/interaction.rs:436-442, 1676; crates/sim-driver/src/decision.rs:211-213
- 該当箇所: interaction.rs:438-440 `The one lateral predictor of the in-path relation, the Avoidance entry and hold, and the lateral-target check.` / decision.rs:211 `// 横予測は in-path 判定と同じ（クランプ付き）ドリフト（`predicted_drift`）。`
- 何が問題か: in-path 判定（relation_with_margin, 396-415）は predicted_car_t（369-386、レーシングラインに沿う動きと、ラインからの離れ率の外挿）を使い、predicted_drift（単純な `t_dot * dt` を ±1 m に丸める）は使っていない。両者が一致するのはラインが直線のときだけ（テスト 1850-1857 がそれを確かめている）。曲がるラインでは回避判断（decision.rs）と in-path 判定で横予測が食い違うのに、文書は「同じ」と書いている。
- 根拠: `grep -rn predicted_drift crates/` の製品側の呼び出しは decision.rs:213 だけ。relation_with_margin は 401 で predicted_car_t を呼ぶ。
- 確度: 確実（文書の食い違い）。食い違いが実害になる場面は要確認。
- 直し方の提案: 文書を実態に合わせる（「直線ラインでは in-path の予測と一致する簡易版」）か、decision.rs 側も predicted_car_t に揃える。後者は挙動が変わるので設計判断が要る。凍結解除が要る。
- ビット一致への影響: 文書だけならなし。予測を揃えるならあり。
- 凍結クレート: はい（sim-driver）
- KJPC での確認: 不要
- 修正の可否: 凍結クレート（文書の修正でも凍結解除が要る）

### [MEDIUM] 所有権予測が、テレメトリ専用の相手軌道を毎回 5 本余分に計算している（スイッチなし）（ID: A2-2ab-25）
- 場所: crates/sim-driver/src/ownership.rs:698-727（ownership_prediction_steps の中）、呼び出し: ownership.rs:782-807（evaluate、3 予測）, 979-1001（defender_eval）
- 該当箇所:
  - 701-714 `let alt = |a: bool, b: bool| { ... at(&mirror_trajectory_long(pred, track, ..., steps)) }; let xo_fix = [alt(false, false), alt(true, false), alt(false, true), alt(true, true)];`
  - 716-727 `let mut terms: MirrorTerms = ...; mirror_trajectory_long_terms(pred, track, s_opp, opp_v, opp_pace, inp.lead_kb, decel_opp, steps, Some(&mut terms));`
  - 698-700 のコメント `// Telemetry only (contract OK2' precheck): ...`
- 何が問題か: 1 回の予測で本体に要る相手軌道は 1 本（564-575）だが、頂点に達した時点でテレメトリ（MeetDbg.xo_fix と terms）のためにさらに 5 本（各 100 ステップ、走査表つき）を計算する。cf_telemetry のようなスイッチで止まらず、製品でも常に走る。evaluate は Normal / Dive / Full の 3 予測を呼ぶので、攻撃中は 6 Tick ごとに 15 本、守り側の G1 判定（defender_eval）でも同様に余分に走る。結果の xo_fix / terms を読むのはテレメトリだけ（決定は dbg の k_meet / k_apex / k_entry / s_entry だけを読む。A2-2ab-26 参照）。
- 根拠: `grep -n "xo_fix\|\.terms" crates/sim-driver/src` で決定側の読み出しはない。mirror_trajectory_long は predictive.rs:679-690 で mirror_trajectory_long_terms を呼ぶだけで、1 本ごとに `steps` 回の表引きと走査をする（predictive.rs:713-）。
- 確度: 確実（計算が無条件に走ること）。全体の処理時間に占める割合は要確認（計測していない）。
- 直し方の提案: xo_fix と terms の計算を OwnInput の cf_telemetry（または新しいテレメトリ用フラグ）で囲み、オフのときは NaN のままにする。決定の結果は変わらないが、テレメトリの出力値は変わる。凍結解除と設計判断（テレメトリを既定で出すか）が要る。
- ビット一致への影響: 走行結果（車の状態）にはなし。テレメトリ出力（MeetDbg）はスイッチ既定次第で変わる。
- 凍結クレート: はい（sim-driver）
- KJPC での確認: 不要（性能の効き目を測るなら long-gates の性能予算テストで）
- 修正の可否: 凍結クレート（凍結解除と、テレメトリを既定で出すかの設計判断が要る）

### [LOW] Ownership.dbg の説明が「どの決定も読まない」と言うが、2 つの決定が読んでいる（ID: A2-2ab-26）
- 場所: crates/sim-driver/src/ownership.rs:141-143; 読み出し: crates/sim-driver/src/engagement.rs:3058-3066（dive_inside_offset に `o.dbg.k_entry`, `o.dbg.s_entry`）, 3437-3440（meet_jumped が `dbg.k_meet`, `dbg.k_apex`）
- 該当箇所: ownership.rs:141-142 `/// Telemetry only (no decision reads it): where the meet was found.` / `/// Telemetry of the meet search.`（説明が2行重なっている）
- 何が問題か: meet_jumped は MJ1 の飛び越し防止（world.set_meet_jump_guard で製品から立つ）で、dive_inside_offset は DI1-B の内側保持（world.set_dive_inside_hold）で、どちらも走行の決定に使う。MeetDbg 側の説明（145-146 行付近の「MJ1 reads k_meet and k_apex」）とも食い違う。説明を信じて dbg を削る・計算を省くと、決定が変わる。
- 根拠: 上の行。world.rs:1203-1216 にそれぞれの setter。
- 確度: 確実
- 直し方の提案: 説明を「k_meet / k_apex（MJ1）と k_entry / s_entry（DI1-B）は決定が読む。それ以外はテレメトリ」に直し、重なった1行を消す。決定が読む4つは dbg から Ownership の本体に移すのが望ましい（設計判断）。凍結解除が要る。
- ビット一致への影響: 説明だけならなし。
- 凍結クレート: はい（sim-driver）
- KJPC での確認: 不要
- 修正の可否: 凍結クレート（説明の修正でも凍結解除が要る）

### [LOW] ownership_prediction_steps の守りが `steps != steps` で常に偽、`steps` 引数そのものも使われていない（ID: A2-2ab-27）
- 場所: crates/sim-driver/src/ownership.rs:536-543, 564-566, 44-47, 122-124
- 該当箇所:
  - 541 `if steps != steps && (inp.opp_x.is_some() || inp.hindsight.is_some()) {`
  - 538-539 の説明 `None for another steps when opp_x or hindsight is given (their arrays have the default length).`
  - 46-47 `/// [`OWN_STEPS`] for the cover's window-time comparison.` `pub(crate) const OWN_STEPS_PUB: usize = OWN_STEPS;`
  - 123-124 `#[allow(dead_code)]` `pub const PNR_M: f64 = -1.0;`
- 何が問題か: 説明の意図は `steps != OWN_STEPS` で、自分自身との比較なので守りが働かない。いまは ownership_prediction（534 行、OWN_STEPS 固定）以外に呼び出しがないので実害はないが、OWN_STEPS より長い steps を opp_x 付きで渡すと、x_opp（565 行、opp_x の写しで OWN_STEPS+1 要素）を超えて x_opp[k] を読み、範囲外でパニックする。「the cover looks further ahead」のための steps 版と OWN_STEPS_PUB は、呼び出しも参照もない残骸。PNR_M は engagement.rs:105, 3134 で使われているので `#[allow(dead_code)]` も古い。
- 根拠: `grep -rn "ownership_prediction_steps\|OWN_STEPS_PUB" crates/` の結果が定義と ownership.rs:534 だけ。
- 確度: 確実（守りが常に偽・未使用）。パニックは今の呼び出しでは起きない。
- 直し方の提案: `steps != OWN_STEPS` に直すか、steps 版と OWN_STEPS_PUB を消して ownership_prediction に戻す。`#[allow(dead_code)]` を外す。凍結解除が要る。
- ビット一致への影響: なし（いまの呼び出しは steps == OWN_STEPS だけ）
- 凍結クレート: はい（sim-driver）
- KJPC での確認: 不要
- 修正の可否: 凍結クレート（挙動を変えない整理だが、凍結解除が要る）

### [LOW] 「重い制動区間」の落差の測り方が zone_window と heavy_zone_ahead に二重にある（ID: A2-2ab-28）
- 場所: crates/sim-driver/src/ownership.rs:918-928（zone_window）, 1011-1021（heavy_zone_ahead）
- 該当箇所: どちらも `let v_in = profile.v_at(track.wrap_s(s + d0)); let mut v_min = v_in; let mut x = d0; let d_measure = if apex_end { heavy_measure_end(...) } else { d1 }; while x <= d_measure { v_min = v_min.min(...); x += SCAN_STEP_M; } (v_in - v_min >= HEAVY_DROP_MPS).then_some((d0, d1))`
- 何が問題か: 同じ 10 行がそのまま写されている。説明（890-893）は「the set-up attack's test」と書くので attack.rs 側にも同じ判定がある前提。片方だけ直すと、守り（G1）と攻め（D1）で「重い区間」の判定がずれる。
- 根拠: 上の2か所。
- 確度: 確実
- 直し方の提案: `fn heavy_drop(track, profile, s, d0, d1, apex_end) -> bool` に切り出して両方から呼ぶ。浮動小数の計算順は同じにできるのでビット一致は保てるはず。凍結解除が要る。
- ビット一致への影響: なし（同じ式の切り出し）
- 凍結クレート: はい（sim-driver）
- KJPC での確認: 不要
- 修正の可否: 凍結クレート（凍結解除が要る）

### [LOW] room.rs と ownership.rs の説明のずれ・取り違え、上限 4 件の打ち切りが車の並び順に依存しテストもない（ID: A2-2ab-29）
- 場所: crates/sim-driver/src/room.rs:49-53, 154-158, 178-185, 260, 295; crates/sim-driver/src/ownership.rs:141-142
- 該当箇所:
  - room.rs:49-53 `/// Most simultaneous obligations kept.` `/// Overtaking fixes F3: an obligation ends on the mirror rule only once ...` `pub(crate) const ROOM_MIRROR_HYST_M: f64 = 0.5;` `const MAX_ENTRIES: usize = 4;`（MAX_ENTRIES の説明が ROOM_MIRROR_HYST_M に付き、MAX_ENTRIES は説明なし）
  - room.rs:154-156 `/// The cars whose room obligation is held now ...` が set_mirror_rule に付き、held_ids（174 行）は説明なし
  - room.rs:178 `/// One update from the view (`cars` in any order).` と 260 / 295 の `self.entries.len() < MAX_ENTRIES` / `>= MAX_ENTRIES`
- 何が問題か: 説明の取り違えは読み手を誤らせる。また「cars はどの順でもよい」と書くが、義務が 5 件以上同時に立つ場面では、どの車に義務を持つかが cars の並び順（TrafficView の順）で決まる。決定的ではあるので不変条件は破らないが、説明と食い違う。上限の挙動を確かめるテストは room/tests.rs にない。
- 根拠: 上の行。room/tests.rs（1-515）に MAX_ENTRIES を超える場面のテストがない。
- 確度: 確実（説明のずれ）。5 件以上同時になる場面が実際に起きるかは要確認。
- 直し方の提案: 説明を正しい項目へ移す。上限超えの選び方（近い順など）を決めて説明とテストに書く。凍結解除が要る。
- ビット一致への影響: 説明だけならなし。選び方を変えるならあり。
- 凍結クレート: はい（sim-driver）
- KJPC での確認: 不要
- 修正の可否: 凍結クレート（凍結解除が要る）

### [INFO] 補足: 担当外だが段階2の観点に当たるもの（ID: A2-2ab-30）
- 場所: crates/sim-session/src/lib.rs:1366-1370; .github/workflows/ci.yml:23-26
- 該当箇所: `let enabled = std::env::var("RACING_EXPERIMENTAL_GREEN_PREP").as_deref() != Ok("0");` / `components: rustfmt, clippy`
- 何が問題か: (1) 5/8 周の GT3 観戦構成では、sim-driver の green_prep（driver.rs:841, 1078, 1658 などの分岐）が環境変数で既定オンになる。名前は experimental だが既定で製品に入り、テスト（crates/sim-session/tests/aoyama_launch.rs）の結果も実行環境の環境変数で変わりうる。(2) CI は rustfmt を入れるが `cargo fmt --check` を回さない（A2-2ab-23 の未整形コードが入った理由の一つ）。
- 根拠: 上の行。
- 確度: 確実
- 直し方の提案: (1) 担当の監査者（sim-session の段階）に回す。環境変数の読み取りを設定（Pb2Config）に移すかは設計判断。(2) CI に fmt の確認を足すかは設計判断（いまのコードは未整形の箇所があり、そのままでは落ちる）。
- ビット一致への影響: (1) 既定を変えないならなし。(2) なし。
- 凍結クレート: いいえ（sim-session と CI）
- KJPC での確認: 不要
- 修正の可否: 設計判断が要る（環境変数の扱いと CI の範囲は KJ の判断）
