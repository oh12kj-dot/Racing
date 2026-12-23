# 段階 3a・3b の指摘（担当 3ab: sim-core/src・examples・Cargo.toml、sim-session/src・tests・Cargo.toml）

対象コミット: master = abd3c6a0（/home/user/audit/repo）。cargo は回していない（読み・grep・python3 -I の小計算のみ）。
読んだ範囲は reads-3ab.csv。重大度順。

---

### [HIGH] 製品セッションの stall 退場が 60 s のまま。テスト側ランナーは 2026-11-21 に 120 s へ直した（コピー配線のずれ、前回指摘 6）（ID: A3-3ab-01）
- 場所: crates/sim-session/src/lib.rs:234、crates/sim-core/tests/pb2_scratch/runner.rs:101-113
- 該当箇所:
  - session: `retire_stall_ticks: 3600,`
  - runner: `// ... At 60 s the fallback retired two cars tangled in a gravel trap first, which froze them without a Beached record (run a2c, ...)` / `retire_stall_ticks: 7200,`
- 何が問題か: sim-session は「runner を挙動を変えずにコピーした」と宣言しているが、runner は 2026-11-21（34d1f591）に「60 s では砂利で絡んだ 2 台が Beached 記録なしで凍結された」という不具合を理由に 7200（120 s）へ変えた。セッション（UE・WASM の製品経路）は 2026-11-13 のコピー時の 3600 のまま。製品はテストで直した不具合の側を通る。
- 根拠: `git log -S"retire_stall_ticks: 7200"` は runner の 34d1f591 のみ、session 側に 7200 へ変えたコミットは無い。session の `race_config` は `RaceSession::new_with_config` の `RaceControl::new(.., race_config(config.total_laps))`（lib.rs:1382）で全プリセットに使われる。pb2_session_equivalence（#[ignore]）が一致したのは、その種・tick 数で stall 退場が起きなかったから（docs/app1-results.md:129 の値）で、ずれを検出できない。
- 確度: 確実（両ファイルの値と git 履歴）。製品での影響の大きさは要確認。
- 直し方の提案: 製品の値を決めて（7200 が runner の結論）、`race_config` を sim-race か sim-session の 1 か所に置き、runner・race_start.rs・phase6b_fixtures.rs もそれを使う。
- ビット一致への影響: 変わる（stall 退場が起きたレースのみ）
- 凍結クレート: 触れない
- KJPC での確認: 要る（製品プリセットで砂利に捕まった車の DNF 表示と、退場までの時間）
- 修正の可否: 設計判断が要る（製品の結果が変わる。runner の理由を KJ が採るかの判断）

### [HIGH] 製品のレース結果が環境変数で変わる。同じ変数を 2 か所が逆の既定で読む（ID: A3-3ab-02）
- 場所: crates/sim-session/src/lib.rs:1369, 1389, 1414、crates/sim-driver/src/green_preparation.rs:51-58（凍結）
- 該当箇所:
  - `let enabled = std::env::var("RACING_EXPERIMENTAL_GREEN_PREP").as_deref() != Ok("0");`（未設定 = 有効）
  - `&& std::env::var("RACING_BRISK_PIT").as_deref() != Ok("0");`
  - `&& std::env::var("RACING_TEAM_PITS").as_deref() != Ok("0");`
  - sim-driver: `static ENABLED: OnceLock<bool> ... std::env::var("RACING_EXPERIMENTAL_GREEN_PREP").ok().as_deref() == Some("1")`（未設定 = 無効、プロセスで最初の 1 回だけ読む）
- 何が問題か: (1) GT3 拡張 5・8 周の製品プリセットのグリーン前準備・短いピット作業・チーム戦略が、プロセスの環境変数で切り替わる。Pb2Config にも FFI の設定構造体にも入っていないので、リプレイ・ダイジェスト・不具合報告から再現できない。(2) `Driver::new` は同じ変数を「"1" のときだけ有効」で読む。`=1` を設定すると、セッションが触らない全経路（Formula・ROAD・旧 GT・`Pb2Config::default` の回帰基準・sim-core の全テスト）の Driver でグリーン前準備が入る。`=0` と未設定では GT3 製品経路の挙動が逆。OnceLock のため、テストが途中で変数を変えても効かない。
- 根拠: 3 つの変数は docs/ では RACING_TEAM_PITS だけが docs/pit-team-strategy.md:28 に「内部診断スイッチ」としてある。他の 2 つと SIM_POOL_SPIN は文書に無い（`grep -rln` の結果）。`set_green_pass_preparation` は lib.rs:1365-1372 の条件（spectator_gt3 && expanded && incident_flags && 5|8 周）のときだけ呼ばれ、それ以外の Driver は green_preparation.rs の OnceLock の値のまま。
- 確度: 確実（コードを読んで）。変数を設定したときの結果差は実行していない。
- 直し方の提案: 環境変数は診断用の別入口（テスト・example）でだけ読み、製品は Pb2Config のフィールド（既定値つき）で受け取る。sim-driver 側の OnceLock は凍結解除のときに外し、`experimental_green_preparation` の明示呼び出しだけにする。
- ビット一致への影響: 変わらない（環境変数未設定時の既定どおりに Pb2Config 既定値を決めれば）
- 凍結クレート: 触れる（sim-driver 側の OnceLock）。sim-session 側だけなら触れない
- KJPC での確認: 要る（KJPC の環境にこれらの変数が設定されていないか）
- 修正の可否: 設計判断が要る（sim-session 側は凍結外だが、FFI の設定構造体と UE 側の受け渡しを決める必要。sim-driver 側は凍結クレート）

---

### [MEDIUM] RaceSession::new_with_config の隠れた条件（仕様 JSON の文字列一致、トラック名、周回数 5/8、ROAD の設定上書き）（ID: A3-3ab-03）
- 場所: crates/sim-session/src/lib.rs:1162-1172, 1208-1224, 1365-1368, 1387-1415, 896-903（`with_desktop_pits`）
- 該当箇所:
  - `&& spec_json.lines().eq(include_str!("../../../assets/vehicles/formula_x.spec.json").lines());`
  - `let formula_grid = formula && world.track().name() == "Aoyama Ring" && config.real_grid && config.start_lanes && matches!(config.total_laps, 5 | 8);`
  - `let formula_stop = formula && config.total_laps == 8 && matches!(config.pit_call_policy, PitCallPolicy::Laps { .. });`
  - `let config = if config.spectator_road { &Pb2Config { follow_gap_dr: .., follow_gap_geom: .., surface_condition: .., ..Pb2Config::app_road() } } else { config };`
- 何が問題か: Formula の製品挙動（専用ライン 0.88、グリッド準備、近接ランオフ脱出、3 s ピット、逆順ベイ、チーム戦略）が、渡した JSON がバンドル版と 1 行も違わないこと・トラック名・周回数 5 か 8 で決まる。周回数がそのまま機能スイッチになっている（`with_desktop_pits` も 5→Disabled、8→Laps）。ROAD では呼び出し側の total_laps・arm・他のスイッチが黙って捨てられる（`arm` は lib.rs:1170 で `StrategyArm::None` に上書き）。どれも Pb2Config に現れず、呼び出し側からは見えない。
- 根拠: 上記行。
- 確度: 確実
- 直し方の提案: 「製品クラス（GT3 拡張 / Formula / ROAD）」と「レース形式（5 周・8 周）」を Pb2Config の列挙で明示し、new_with_config の中の判定をその列挙だけにする。JSON 一致判定はクラス選択に置き換える。
- ビット一致への影響: 変わらない（判定の置き換えだけなら）
- 凍結クレート: 触れない
- KJPC での確認: 要る（FFI と UE が渡している setup がどのクラスに当たるか）
- 修正の可否: 設計判断が要る（FFI の setup・UE 側の受け渡しに波及）

### [MEDIUM] スイッチ配線の散らばり（前回指摘 5 の残り）: 1 つのスイッチに 5 か所、適用の仕方が 2 種類（ID: A3-3ab-04）
- 場所: crates/sim-core/src/world.rs:232-395（フィールド）, 443-516（初期値）, 1625-1695（push_entry）, 924-1420（setter 群）, 995-1040, 1394-1399；crates/sim-session/src/lib.rs:689-761（Pb2Config）, 916-968（apply_world_settings）
- 該当箇所:
  - world.rs: `pub fn set_` が 52 個、Driver の setter 呼び出しが 77 か所（`grep -c`）。
  - 例 `set_meet_jump_guard`: フィールド（world.rs:330）、初期値（:488）、setter（:1203）、push_entry（:1649 `d.set_meet_jump_guard(self.meet_jump_guard)`）、Pb2Config フィールド（lib.rs:724）、apply_world_settings（lib.rs:952）、FFI の preset（lib.rs:848 の doc が「Keep the FFI preset construction in sync」）。
  - 2 種類の適用: 大半は「既存と以後に spawn する車の両方」（フィールドに記憶し push_entry で再適用）。`set_green_pass_preparation`（:1013）、`enable_runoff_overturn_retirement`（:1029）、`set_close_runoff_escape`（:1036）、`use_brisk_pit_service_for_field`（:1394）、`prepare_formula_grid`（:995）、`prepare_road_grid`（:1002）は「今いる車だけ」で記憶しない。呼ぶ順番（spawn の後）を間違えると黙って効かない。
- 何が問題か: スイッチを 1 つ足すたびに 5〜7 か所を手で揃える必要があり、push_entry の再適用漏れや順序依存の取り違えをコンパイラが検出しない。
- 根拠: 上記。`set_start_lanes`/`set_tow_look` だけ push_entry で `if self.start_lanes { .. }` と既定以外のときだけ呼ぶなど、書き方も揃っていない（world.rs:1655-1660）。
- 確度: 確実
- 直し方の提案: Driver 向けの全スイッチを 1 つの `DriverSwitches` 構造体（sim-driver 側、凍結解除時）か World 側の 1 構造体にまとめ、World は `set_driver_switches(s)` と push_entry での 1 回の適用だけにする。Pb2Config はその構造体を持つ。「今いる車だけ」の setter は名前に `_for_current_field` を付けるか、記憶して push_entry でも適用する。
- ビット一致への影響: 変わらない（同じ順序で同じ値を渡す限り）
- 凍結クレート: 触れない（World 側だけでまとめる場合）。Driver 側の API をまとめるなら触れる
- KJPC での確認: 要らない（ダイジェストはクラウドで確認可能）
- 修正の可否: 設計判断が要る（大きな構造変更。FFI・WASM の preset 構築にも波及）

### [MEDIUM] 接触のブロードフェーズの s ゲートが曲率による s の伸びを見ていない（ヘアピン内側で接触の始まりを見落とす）（ID: A3-3ab-05）
- 場所: crates/sim-core/src/contact.rs:162-171, 205-214
- 該当箇所:
  - `// 縦方向ゲートは変更しない: s_margin（車長 ≒4.7m なら ≒6.7m）は外接円直径 ... 以上であり既に保守的（TASK-4-1）。`
  - `let s_margin = max_dim + BROADPHASE_BUFFER_M;` … `if delta >= s_margin { break; }`
- 何が問題か: `delta` はセンターライン弧長の差。オフセット t の位置では世界距離 dl と ds の関係が `ds = dl / (1 - κ t)` なので（world.rs の LAP_MAX_DS のコメントが同じことを書いている）、カーブ内側では世界で接する 2 台の Δs が s_margin を超え、候補にならない。
- 根拠: assets/tracks/aoyama_ring.frames.json の曲率と幅で計算（python3 -I）。最大曲率 0.076 /m（s≈3310）。gt_proto_a（4.72 m、s_margin 6.72 m）で、車の中心がコース端から半車幅内側のとき縦に接する 2 台の Δs が s_margin を超える区間が s=3309〜3352 に 7 点（0.5 m 刻み）、中心がコース端なら 98 点。formula_x（5.4 m）では半車幅内側で 52 点。接触はさらに食い込んで Δs が縮むと検出されるので、影響は「接触力の立ち上がりが遅れる（めり込みが深くなる）」。
- 確度: 可能性高（幾何の計算。実走での発生頻度は要確認）
- 直し方の提案: `s_margin` を `max_dim / (1 - κ_max·t_max) + buffer` のようにトラックの最大値から作るか、候補判定を世界座標の外接円距離にする（候補が増えるだけで、重ならないペアの結果は変わらない）。
- ビット一致への影響: 変わる（見落としていた接触が起きたレースのみ）
- 凍結クレート: 触れない
- KJPC での確認: 要る（ヘアピンでの接触の見え方）
- 修正の可否: 設計判断が要る（接触が起きた回のダイジェストが変わる）

### [MEDIUM] sim-session の「挙動を変えずにコピー・等価性は証明済み」という説明が今の中身と合わない（ID: A3-3ab-06）
- 場所: crates/sim-session/src/lib.rs:3-18、crates/sim-core/tests/pb2_acceptance.rs:1797-1837
- 該当箇所: `This crate copies the accepted orchestration **without any behaviour change** ... The copy is proven equal to the test runner by the ignored test pb2_session_equivalence`
- 何が問題か: session にはあって runner に無い処理が常時有効で入っている: 退場車のハザード化と回収（`update_track_hazards`、lib.rs:1786-1817）、ハザード車を停止まで保持しない例外（lib.rs:1677 `!(self.hazard_latched[i] && self.hold_start[i].is_none())`）、`overturned_at_rest` での退場（lib.rs:1606）、`update_with_queue_wait`。runner は `rc.update` と即時 STATIONARY_HOLD（runner.rs:2119, 2431）。等価性テストは #[ignore] で CI の long-gates にも入っておらず（ci.yml:47-66）、`new_with_overtaking`（Pb2Config 既定）しか比べないので、製品プリセット（`Pb2Config::app*`）は対象外。A3-3ab-01 のずれも検出できない。
- 根拠: 上記行の比較。
- 確度: 確実
- 直し方の提案: 文書を「既定経路で、退場が起きない区間について一致」に直す。製品プリセットの短い決定性ダイジェスト（数千 tick）を fast テストに置く。
- ビット一致への影響: 変わらない（文書とテスト追加のみ）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（文書の修正部分）。テスト追加はダイジェスト値をクラウドで取れば可

### [MEDIUM] sim-session のテストと example が製品配線を手で写し、製品とずれている（ID: A3-3ab-07）
- 場所: crates/sim-session/tests/formula_runoff.rs:15-22、crates/sim-session/tests/wet_back_out.rs:131-157、crates/sim-core/examples/gt3_held_pass.rs:49-90
- 該当箇所:
  - formula_runoff.rs: `world.attach_spectator_gt3_lines(std::slice::from_ref(&params), ..)` と `Pb2Config::app(false, 8)`
  - wet_back_out.rs: `World::with_surface_condition(track, LightRainWithWets)` … `w.set_consumables(Some(sim_core::ConsumablesConfig::race_default()));` と `(0..3).map(sim_core::variants::spectator_gt3_params)` に `Pb2Config::app_gt3(true, 8)`
- 何が問題か: 製品の Formula 8 周（app(false,8)、formula_grid 成立）は `attach_spectator_formula_line`（計画グリップ 0.88、lib.rs:1249）＋`prepare_formula_grid`＋短いピット作業を通るが、formula_runoff は計画グリップ 1.0 の GT3 用関数で作る。wet_back_out は雨の路面に乾燥スリック（製品は `race_rain()`、lib.rs:1267-1273）、3 車種（製品の拡張は 5 車種）、グリーン前準備・ディバイダー回収・横転退場なし。どちらも「製品の挙動の回帰」として読めるが、製品と違う車を試している。
- 根拠: 上記行と RaceSession::new_with_config の該当分岐。
- 確度: 確実
- 直し方の提案: World を組み立てる部分を sim-session の公開関数（例 `build_world(config, ..)`）に切り出し、テスト・example・RaceSession が同じ関数を使う。単体の再現が要るなら、その関数で作った World に車を置き直す。
- ビット一致への影響: 変わらない（製品側）。テストの結果は変わりうる
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 設計判断が要る（テストの合格基準を作り直す必要が出うる）

### [MEDIUM] Driver フェーズのスレッドプールと直列の一致を確かめる fast テストが無い（ID: A3-3ab-08）
- 場所: crates/sim-core/src/world.rs:2136-2144（pool の Driver フェーズ）, 1777-1798（pool の物理）、crates/sim-core/tests/venue_wall_runtime.rs:146-197、crates/sim-core/tests/pb2_acceptance.rs:1832-1837、crates/sim-wasm/src/lib.rs:1134
- 該当箇所: `pool.run_slots2(drivers, &mut inputs, &|i, slot, input| { *input = drive(i, slot) });`
- 何が問題か: 直列とプールの一致を比べるテストは、AI なし 2 台の物理だけ（venue_wall_runtime）と、#[ignore] かつ `SIM_THREADS` を手で設定したときだけの pb2_session_equivalence。WASM の Engineering View はプールで走る（with_spawner）。Driver の内部に将来グローバルな可変状態が入ると、CI はそれを見逃す。
- 根拠: `grep -rn StepPool crates/*/tests` の結果。sim-ffi の `test_step_pool`（sim-ffi/src/lib.rs:1062, 1989）はピットの成否だけを見て直列と比べていない。pool.rs 自体の unsafe とメモリ順序は読んで健全と判断（A3-3ab-19）。
- 確度: 確実（テストが無いこと）
- 直し方の提案: 24 台の製品プリセットを 600 tick、プール 1 と 4 で回して全車の位置・速度のビットを比べる fast テストを足す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（テスト追加のみ。クラウドで実行して確認できる）

### [MEDIUM] 順位と接触の並べ替えが partial_cmp→Equal で、NaN のとき全順序にならない（ID: A3-3ab-09）
- 場所: crates/sim-core/src/world.rs:2189-2202、crates/sim-core/src/contact.rs:153-160
- 該当箇所: `eb.coord.s.partial_cmp(&ea.coord.s).unwrap_or(core::cmp::Ordering::Equal)`
- 何が問題か: どれか 1 台の `coord.s` が NaN になると比較が推移律を満たさない。toolchain 1.95.0（rust-toolchain.toml）の `sort_by` は全順序でない比較関数で panic しうる（1.81 以降の実装）。接触は毎物理 tick この並べ替えを通るので、NaN 1 台でワールド全体が落ちうる。順位不変条件 7 自体は守っている（`(laps_completed, s)` のみ）。
- 根拠: 上記行。session のテスト（pit_timing.rs:94-98 など）が NaN を数えていることから、NaN は想定内の異常として扱われている。
- 確度: 可能性高（NaN が出たときの panic は実行していない）
- 直し方の提案: `total_cmp` に替える。有限値では結果は同じ（±0 の同点だけ順序が変わるが、接触候補は後で sort_unstable+dedup するので集合は同じ。順位は表示だけ）。
- ビット一致への影響: 変わらない（有限値の範囲）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（凍結外、有限値で同じ結果、既存のダイジェストテストで確認可能）

---

### [LOW] team_pit.rs が距離を自前の rem_euclid で求めている（不変条件 6 の「自前の剰余計算をしない」の趣旨）（ID: A3-3ab-10）
- 場所: crates/sim-session/src/team_pit.rs:192-197, 212, 224-225, 233
- 該当箇所: `let ds = (other.s - c.s).rem_euclid(length);`
- 何が問題か: ラップ跨ぎの判定ではないので不変条件違反ではないが、前方距離を Track の関数（wrap_s / signed_delta_s）でなく自前の剰余で出している。sim-core/src/lib.rs:17-18 の方針（「自前の剰余計算をしない」）と揃っていない。lib.rs の `pit_lane_strip`（:2095）、pit_timing.rs:268 も同様。
- 根拠: 上記行。
- 確度: 確実
- 直し方の提案: `track.wrap_s(other.s - c.s)` に寄せる（Track の実装と同じ丸めになるか確かめてから）。
- ビット一致への影響: 不明（wrap_s の実装次第。チーム戦略の判断が変わればレースが変わる）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 設計判断が要る（ビット一致が確かめられるまで）

### [LOW] チェッカーの線通過補間がスタート/フィニッシュ線を s=0 と決め打ち（ID: A3-3ab-11）
- 場所: crates/sim-session/src/lib.rs:1701-1703
- 該当箇所: `let to_line = self.world.track().length() - snapshots[i].s;` / `let advance = to_line + e.coord.s;`
- 何が問題か: ラップ判定（sim-track/src/lap.rs:33）は `track.start_finish_s()` を使うが、ここは線が s=0 にある前提。今の Aoyama は start_finish 0.0 なので正しいが、他のトラック JSON を渡すと同一 tick 内の着順が狂う。
- 根拠: assets/tracks/aoyama_ring.track.json の `"start_finish": 0.0`、Track::start_finish_s。
- 確度: 確実（潜在）
- 直し方の提案: `signed_delta_s(prev_s, sf)` と `signed_delta_s(sf, new_s)` で求める。
- ビット一致への影響: 変わらない（シミュレーションには入らない。Aoyama では同値）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 設計判断が要る（結果表示の丸めが最後の桁で変わりうるため、確認してから）

### [LOW] SIM_POOL_SPIN を製品ライブラリが無言で読む／with_spawner のワーカーが起動しないと永久に待つ（ID: A3-3ab-12）
- 場所: crates/sim-core/src/pool.rs:111-115, 89-109, 167-178
- 該当箇所: `let spin = std::env::var("SIM_POOL_SPIN").ok().and_then(|v| v.parse().ok()).unwrap_or(SPIN_DEFAULT);`
- 何が問題か: 待ち方（スピン回数）だけで結果は変わらないが、文書に無い変数を製品ライブラリが読み、不正値は黙って既定に戻る。`with_spawner` は `active` を workers 数で始めるので、Web Worker が 1 つでも起動しなければ最初の `run` が永久に待つ（doc は「起動前に dispatch するな」とだけ書く）。
- 根拠: 上記行。
- 確度: 確実（コード）。WASM で起動失敗が実際に起きるかは要確認
- 直し方の提案: スピン回数はコンストラクタ引数にし、環境変数は呼び出し側（ベンチ）で読む。with_spawner は各ワーカーの起動を数えて、全員が起動するまで run を直列で回す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（スピンの引数化。結果は変わらず、pool の単体テストで確認可能）。起動待ちの変更は WASM の確認が要る

### [LOW] プロファイル計測がプール使用時に欠ける・文書と食い違う（ID: A3-3ab-13）
- 場所: crates/sim-core/src/prof.rs:8-19, 47-54, 78-91、crates/sim-core/src/world.rs:1777-1798
- 該当箇所: `thread_local! { pub static ACC ... }`、`/// Vehicle::step_with_wake for every car`、`PreDriver = 0,`
- 何が問題か: 計測は thread_local に貯まり、`snapshot()` は呼んだスレッドの分しか返さない。プールでは Driver フェーズの多くがワーカーで走るので `driver` が過小に出る。プール経路は VehicleStep・Project を計測しない。`PreDriver` はどこからも使われない（grep）。doc は `step_with_wake` だが実際は `step_with_constraint`。
- 根拠: 上記行。
- 確度: 確実
- 直し方の提案: doc にプール時は計測されないと書くか、プール経路を計測しない旨を snapshot に出す。PreDriver を使うか消す。
- ビット一致への影響: 変わらない（sim-profile 機能はシミュレーションに入らない）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（doc と feature 内のみ）

### [LOW] 古くなったコメント（ID: A3-3ab-14）
- 場所: crates/sim-core/src/ground.rs:31、crates/sim-core/src/world.rs:126
- 該当箇所:
  - ground.rs: `/// Use an explicit surface condition for contact queries. The regular World still uses dry.`（World は world.rs:1784, 1801 で `self.surface_condition` を渡している）
  - world.rs: `振動を踏む経路は Driver AI / レース状態機械が未実装のため現状ゼロ`（今は Driver に後退があり、sim-session/tests/formula_runoff.rs:30-35 が後退を数えている。RaceControl もある）
- 何が問題か: 実装と逆のことを書いている。後者は、S/F 線の上で後退→前進すると `laps_completed` が 1 増える既知の非対称がまだ残っていることを見えにくくする。
- 根拠: 上記行。
- 確度: 確実
- 直し方の提案: ground.rs のコメントを直す。world.rs は「後退経路がある。S/F 上の往復で 1 周増える可能性は残る」と書き、要確認事項として残す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（コメントのみ）

### [LOW] missing_docs 警告 2 件（ID: A3-3ab-15）
- 場所: crates/sim-core/src/variants.rs:44, 47
- 該当箇所: `pub fn spectator_gt3_params(style: usize) -> VehicleParams {` / `pub fn spectator_gt3_style(car_index: usize) -> usize {`
- 何が問題か: `#![warn(missing_docs)]`（lib.rs:23）の警告が build.log に出ている（build.log:67-84）。
- 根拠: target/audit-20261221/build.log
- 確度: 確実
- 直し方の提案: doc コメントを付ける。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（doc のみ）

### [LOW] ROAD と Formula のライン付けが GT3 用関数を流用し、`conservative_gt3_dives` を立てる（つぎはぎ）（ID: A3-3ab-16）
- 場所: crates/sim-core/src/world.rs:620-660、crates/sim-core/src/variants.rs:66-68
- 該当箇所: `fn attach_reserved_lines(..) { .. self.attach_spectator_gt3_lines(&cautious, step_m)?; self.spectator_planning_grip = Some(grip); }`、`if expanded { [0,1,2,3,4,2][index%6] } else { .. }`
- 何が問題か: ROAD・Formula も「GT3 の保守的ダイブ」フラグと GT3 用の基準ジオメトリ（variant_params(0) = GT Proto A の焼きライン）を通る。名前と中身が合わず、GT3 向けの変更が気づかずに ROAD・Formula を変える。グリッドの並び `[0,1,2,3,4,2]` は 6 周期の表を直書き。
- 根拠: 上記行。
- 確度: 確実
- 直し方の提案: `attach_baked_route_lines(specs, step, planning_grip)` のような中立名に分け、`conservative_gt3_dives` を `baked_dive_bonus_disabled` などにする。
- ビット一致への影響: 変わらない（名前替えのみ）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（private 関数・フィールドの名前替え。公開 API は残す）

### [LOW] 焼きデータの鍵が VehicleParams の Debug 文字列のハッシュ（ID: A3-3ab-17）
- 場所: crates/sim-core/src/racing_line.rs:200-211、crates/sim-core/src/world.rs:44-55
- 該当箇所: `format!("{p:?}").bytes().fold(0xCBF2_9CE4_8422_2325, |h, b| fnv(h, u64::from(b)))`、`let key = format!("{p:?}");`
- 何が問題か: sim-vehicle の構造体にフィールドを 1 つ足す・名前を変える・Debug の数値表記が変わると、全ての焼きライン・ダイブ表の鍵が変わり、製品の `attach_spectator_*` が「no baked line」で失敗する。テスト（baked_dive_limits.rs:126-137）が検出はするが、原因が分かりにくい。
- 根拠: 上記行。
- 確度: 確実
- 直し方の提案: 焼きに使う物理量だけを明示的に並べてハッシュする（凍結解除時に再焼き）。
- ビット一致への影響: 変わらない（鍵だけ。ただし再焼きが要る）
- 凍結クレート: 触れない（sim-vehicle の型を読むだけ）
- KJPC での確認: 要らない
- 修正の可否: 設計判断が要る（焼きデータ全体の再生成）

### [LOW] 製品の型にテスト・診断用の口が生えている（ID: A3-3ab-18）
- 場所: crates/sim-core/src/world.rs:413-417, 1874-1884、crates/sim-session/src/lib.rs:1865-1867、crates/sim-session/src/pit_timing.rs:1-302、crates/sim-session/src/player.rs:35
- 該当箇所: `pub fn fixture_commands_contacts<F>(..)` が `compute_external_forces(track, vehicles, &[])`（withdrawn を無視）、`pub fn into_diagnostic_world(self) -> World`、`const SIM_DT: f64 = 1.0 / 60.0;`
- 何が問題か: `#[doc(hidden)]` の fixture 用 API が製品の World にあり、withdrawn の扱いが本物の経路と違う。pit_timing.rs は中身がテストだけなのに src/ に製品風の名前で置かれている。player.rs と lib.rs の `TICKS_PER_S` が SIM_DT を重複定義（値は sim_driver::SIM_DT と同じ 1/60）。
- 根拠: 上記行。
- 確度: 確実
- 直し方の提案: fixture API は `test-hooks` feature の後ろへ。pit_timing.rs は tests/ へ移すか `pit_timing_tests.rs` に改名。player.rs は `sim_core::SIM_DT` を使う。
- ビット一致への影響: 変わらない（SIM_DT は同じビット）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（player.rs の定数置き換えと pit_timing.rs の改名。fixture API の feature 化は gt3_held_pass example の dev-dependency 経由で効くことを確かめてから）

---

### [INFO] pool.rs の unsafe とスレッド: 読んだ限り健全（ID: A3-3ab-19）
- 場所: crates/sim-core/src/pool.rs:44-48, 141-187, 207-244, 259-301
- 内容: job の書き込みは `active == 0` の間だけで Release の epoch 加算の前、ワーカーは Acquire で epoch を読んでから job を読む。完了は `active.fetch_sub(AcqRel)` と dispatcher の Acquire 読みで、各 f(j) の書き込みが run の戻りより前に起きる。work_m／done_m の Condvar は確認と待ちを同じロック下でしており、起こし損ねは無い。`run_slots` は `&mut [A]` を借りるので f の捕捉から同じスライスを触れず、各 j は 1 回だけ（fetch_add）。結果は書き込み先のスロットだけで決まり、どのスレッドがどの j を走らせても同じビット。SIM_POOL_SPIN はスピン回数だけで結果に影響しない。注意点: f(j) の中から同じプールの run を呼ぶと run_lock で自己デッドロックする（今は呼んでいない）。TrackGround は probe でヒントを書き換えないので、直列経路の使い回しとプール経路の毎回作り直しは同値（ground.rs:60-140）。
- 修正の可否: 対象外（問題なし）

### [INFO] 乱数の種の流れ（ID: A3-3ab-20）
- 場所: crates/sim-session/src/lib.rs:241-283, 1323-1350, 1415-1419, 1474-1480、crates/sim-core/src/rng.rs:19-21
- 内容: `Rng::from_seed(seed)` から `derive("field")`・`derive("road_seats")`・`driver_rng = derive("driver:NN")`・`derive("pits")`・`derive("strategy")`。`derive` は親を変えないので呼ぶ順に依らない。能力値は固定種 0xB2（`derive("varied_models")`）で race の種と独立。グローバル乱数・時刻乱数は無い。テスト側 identity.rs の varied_models と値が一致（コピー一致を確認）。Rng::range_i64 は半開区間なので ROAD 席替え（lib.rs:1331-1335）は範囲内。
- 修正の可否: 対象外

### [INFO] 順位（不変条件 7）と周回の二重カウンタ（ID: A3-3ab-21）
- 場所: crates/sim-core/src/world.rs:2187-2202、crates/sim-session/src/lib.rs:344-346, 1930-1942
- 内容: `World::standings` は `(laps_completed, s)` 降順の安定ソートのみ（不変条件 7 を満たす）。classification はチェッカー後だけ結果順に並べ替える。周回は World の `laps_completed`（順位・ピット・戦略・チェッカー）と sim-race の RaceTiming（青旗）の 2 系統があり、Suspect・後退時の扱いが同じかは段階 1 の lap_timer.rs の確認に委ねる。
- 修正の可否: 対象外

### [INFO] 超越関数と CI lint の範囲（ID: A3-3ab-22）
- 場所: .github/workflows/ci.yml:41、crates/sim-core/examples/gt3_held_pass.rs:74, 141-143、crates/sim-session/tests/wet_back_out.rs:52, 60、crates/sim-core/src/racing_line.rs:93-96, 246-249
- 内容: CI の disallowed_methods clippy は sim-core・sim-session を対象にしていない（sim-driver に依存するため）。担当の src には生の sin/cos/atan などは無い（grep）。example とテストの計測コードに `atan`/`atan2`/`sin`/`cos` があり、gt3_held_pass は `atan` の値を spawn の向きに使う（example のみ）。racing_line.rs の `powi(3)` は定数指数で LLVM が乗算に展開するが、言語として結果の一致は保証されない（起動時のライン生成。焼きデータの鍵には入らない）。
- 修正の可否: 対象外（記録）
