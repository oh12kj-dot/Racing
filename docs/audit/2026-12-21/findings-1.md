# 段階1 指摘（担当ID 1: sim-math / sim-track / sim-vehicle / sim-line / sim-race / ルート設定）

対象コミット: master abd3c6a0（クラウドのクローン /home/user/audit/repo）。読むだけ。cargo は回していない。

### [LOW] `wrap_s` が `[0, L)` を約束しているが、ごく小さい負の `s` で `L` ちょうどを返す（ID: A1-1-01）
- 場所: crates/sim-math/src/spline.rs:488-506、crates/sim-math/src/util.rs:104-118、crates/sim-track/src/track.rs:473-477・519-522
- 該当箇所: `/// s を [0, total_length) へ正規化する。` … `crate::util::rem_euclid_fast(s, self.total_length)`（util.rs:113-114 `} else if x > -m { return x + m; }`）
- 何が問題か: `x` が `(-ulp(L)/2, 0)` のとき `x + L` が丸めで `L` ちょうどになり、文書の `[0, L)` を外れる（std の `rem_euclid` も同じ値なので高速化の不具合ではない）。`Track::sector_of(L)` は最後のセクターを返すため、`s≈0`（セクター 0）の車が 1 Tick だけ最終セクター扱いになりうる。
- 根拠: `python3` で `fmod(-1e-13, 4138.123) + 4138.123 == 4138.123` が真（確認済み）。`sector_of` は `sector_boundaries.iter().filter(|&&b| s >= b).count()` で、`s = L` なら全境界を数える。`TrackCoord` の文書（coord.rs:20）も `0 <= s < track.length()` を約束。テスト `spline_wrap_and_delta` はこの値を試していない。
- 確度: 可能性高（丸めは確実、下流で影響が出る経路は未再現）
- 直し方の提案: `wrap_s` の閉曲線分岐で結果が `>= L` なら `0.0` に倒す（または文書を `[0, L]` に直し、`sector_of` 側で `L` を 0 と扱う）。
- ビット一致への影響: 変わる（その境界値に当たる Tick があった場合のみ。ほぼ起きないが保証はできない）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 設計判断が要る（`wrap_s` は全経路の土台で、境界の 1 値でもダイジェストが動く可能性があるため）

### [LOW] `clamp` の文書「`lo > hi` の場合は `lo` を返す」が実装と違う（ID: A1-1-02）
- 場所: crates/sim-math/src/util.rs:13-23
- 該当箇所: `/// x を [lo, hi] に丸める。lo > hi の場合は lo を返す。` / `if x < lo { lo } else if x > hi { hi } else { x }`
- 何が問題か: `lo > hi` かつ `x >= lo` のとき `hi` が返る（例 `clamp(5.0, 3.0, 1.0) == 1.0`）。文書を信じて逆転した範囲を渡す呼び出し側は誤った値を得る。
- 根拠: 分岐を追うと `x=5, lo=3, hi=1` → `5<3` 偽 → `5>1` 真 → `hi`。テスト `util_basic_interpolation` は `lo <= hi` しか試していない。
- 確度: 確実（コードの分岐から一意）
- 直し方の提案: 文書を実装に合わせる（「`lo > hi` の場合、`x < lo` なら `lo`、それ以外は `hi`」）。実装は変えない。
- ビット一致への影響: 変わらない（文書のみ）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（コメントのみの変更）

### [LOW] `sim-math` の crate 文書が「依存クレートを持たない」と書くが `libm` に依存している（ID: A1-1-03）
- 場所: crates/sim-math/src/lib.rs:3-4、crates/sim-math/Cargo.toml（`libm = "=0.2.16"`）
- 該当箇所: `//! この crate は依存クレートを持たない。決定性を外部実装の変更に委ねないためであり、`
- 何が問題か: 案 B で `libm` を固定版で入れた後、crate 文書が更新されていない。決定性の根拠説明が実態と食い違う。
- 根拠: Cargo.toml の `[dependencies] libm = "=0.2.16"` と detmath.rs の `libm::sin` 等。
- 確度: 確実
- 直し方の提案: 「本体依存は版固定の `libm` のみ（案 B、docs/phase-6d-native-wasm-bits.md）」に書き換える。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（コメントのみ）

### [MEDIUM] 壁時計で測った速さを合否にする単体テストが通常テストに混ざっている（ID: A1-1-04）
- 場所: crates/sim-math/tests/rng_util.rs:208-221、crates/sim-math/tests/spline.rs:212-252、crates/sim-track/tests/io.rs:119-140、crates/sim-track/tests/track.rs:886-963
- 該当箇所: `assert!(ns < 50.0, "next_f64 too slow: {ns} ns/call");` / `assert!(with_hint < without_hint, ...)` / `assert!(elapsed.as_millis() < 50, "load too slow: {elapsed:?}");` / `assert!(per_call_ns < 500.0, ...)` / `assert!(dt.as_millis() < 100, "build too slow: {dt:?}");`
- 何が問題か: `std::time::Instant` で測った時間をしきい値と比べており、`#[ignore]` もない。並列実行（CI と同じ test-fast の並列）や debug ビルド、遅いマシンで偶発的に落ちる。逆に性能の退行は環境のぶれに埋もれて検出できない。
- 根拠: 5 本とも `#[test]` のみで、結果は実行環境の負荷に依存する。`spline_closest_s_hint_is_faster` は 2 つの計測の大小比較でぶれに特に弱い。
- 確度: 可能性高（偶発失敗は実行していないので未確認）
- 直し方の提案: 時間の assert を外して計測値の表示だけにする、または `#[ignore]` を付けて計測専用に分ける。
- ビット一致への影響: 変わらない（テストのみ）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（テストコードのみ。ただし CI の時間計測方針を決めているなら設計判断）

### [LOW] フレーム表のメモリ量テストが実測せず、古い定数（120 B/frame）を掛け算しているだけ（ID: A1-1-05）
- 場所: crates/sim-track/tests/track.rs:946-962、crates/sim-track/src/track.rs:94-109
- 該当箇所: `let bytes_per_frame = 120usize;` … `// = 8 + 72 + 40 = 120 B/frame`
- 何が問題か: `Track` には後から `frame_bank_delta: Vec<f64>` が加わり 1 フレーム 128 B になったが、テストは自分で書いた定数を掛けるだけなので、構造体が増えても減っても結果が変わらない。性質を確かめていない。
- 根拠: track.rs:106 `frame_bank_delta: Vec<f64>`（コメントの内訳に含まれない）。テストは `num_frames * bytes_per_frame` を比較しているだけ。
- 確度: 確実
- 直し方の提案: 定数とコメントを 128 B に直すか、`Track` にフレーム表の要素数×要素サイズを返す読み取り専用関数を作ってそれを比べる。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（テストの定数とコメントのみ）

### [LOW] `world_to_track` と `world_to_track_checked` の固定点ループが逐語の複製（ID: A1-1-06）
- 場所: crates/sim-track/src/track.rs:429-471
- 該当箇所: `world_to_track_checked` の文書「固定点ループは逐語の複製、Newton fallback は共通」と、432-439 行・457-465 行の同じループ
- 何が問題か: つぎはぎコード。片方だけ直すと「ビット一致」の約束が崩れる。現状はテスト（`world_to_track_checked_matches_world_to_track_bitwise`）で同値を守っている。
- 根拠: 両関数とも `closest_s` → 8 回の `frame_pos_tan` 固定点 → `newton_fallback` → `frame_at` の同じ式。違いは反復回数を数えるかどうかだけ。
- 確度: 確実
- 直し方の提案: `fn project(&self, p, hint) -> (f64 /*s*/, u32 /*iters*/)` の内部関数にまとめ、両方から呼ぶ（式と順序はそのまま）。
- ビット一致への影響: 変わらない（同じ式・同じ順序を 1 か所に寄せるだけ）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（既存のビット一致テストで検証できる）

### [LOW] 高速化前の実装を丸ごと写した「参照用」関数がテストに 4 本残る（ID: A1-1-07）
- 場所: crates/sim-math/src/spline.rs:726-822（`pre_m3_closest_s`）、crates/sim-track/src/track/projection_tests.rs:18-34（`old_world_to_track`）・127-153（`pre_m2_world_to_track`）・197-214（`frame_bracket` の旧版）。同じ形が crates/sim-line/src/speed.rs:584-699（`axle_tests` の `axle_state_ref`、「copied verbatim below as the reference」）にもある
- 該当箇所: `//! docs/sim-speedup.md M3: closest_s with the reused converged position gives the bits of the function before (copied verbatim below as the reference).`
- 何が問題か: つぎはぎコード。最適化のたびに旧版の写しが増え、本体の変更時に写しの意味（どの時点の版か）が分からなくなる。合計 55 万回以上のループでテスト時間も食う（`closest_s_is_bitwise_the_function_before` 20 万回、`frame_pos_tan_...` 25 万回、`frame_bracket_index_is_the_floor_index` 20 万回）。
- 根拠: 各写しのコメントが「verbatim copy」「exactly as it was before」と明記。本体側の最適化（M2/M3/M4）はすでに入っている。
- 確度: 確実
- 直し方の提案: 最適化が定着したら、写しとの比較テストを固定ダイジェスト（入力列と期待ビット）に置き換えるか、`#[ignore]` の長時間テストへ移す。
- ビット一致への影響: 変わらない（テストのみ）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 設計判断が要る（ビット一致の守り方を変えるため）

### [LOW] `detect_lap_crossing` は線ちょうどへの前進を Forward と数えるが、線ちょうどからの後退は Backward と数えない（ID: A1-1-08）
- 場所: crates/sim-track/src/lap.rs:27-46
- 該当箇所: `if rel_prev < 0.0 && raw >= 0.0 { Forward } else if rel_prev > 0.0 && raw <= 0.0 { Backward } else { None }`
- 何が問題か: `new_s` がスタート/フィニッシュの `s` とビット一致した場合、その Tick は Forward、次の Tick で戻ると `rel_prev == 0` なので Backward にならず、さらに前進するともう一度 Forward になる（二重加算）。浮動小数でちょうど一致する確率は極小だが、境界の扱いが非対称。
- 根拠: 条件式の `>=` と `>` の非対称。網羅テスト `track_lap_crossing_exhaustive_sweep` は `near_boundary` を明示的に除外している（tests/track.rs:507-514）。
- 確度: 可能性高（ちょうど一致の再現は未実行）
- 直し方の提案: Backward の条件を `rel_prev >= 0.0 && raw < 0.0` にして区間を半開区間で揃える。
- ビット一致への影響: 不明（ちょうど一致が起きた Tick があれば変わる。通常は変わらない）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 設計判断が要る（ラップ判定の意味を変えるため）

### [LOW] UE 用書き出し例がトラック名で分岐し、魔法の数値と壁 ID の文字列に依存する（ID: A1-1-09）
- 場所: crates/sim-track/examples/track_frames.rs:66-72、crates/sim-track/examples/support/pit_mesh.rs:9-16・41-44・121
- 該当箇所: `.is_some_and(|name| name == "aoyama_ring.track.json")` / `w.id.starts_with("pit_outer_") || w.id == "pit_entry_wall_transition"` / `[f.width_left + 14.8, edge]` / `("pit_before_sf", approach, length), ("pit_after_sf", 0.0, pit.exit_end_s)`
- 何が問題か: つぎはぎコード（場当たり的な特例分岐）。ピットが S/F を跨ぐこと、壁 ID の命名、縁から 14.8 m という値が Aoyama 専用の前提として埋め込まれ、別トラックや資産の改名で黙って崩れる。
- 根拠: 該当行。テスト `pit_render_export_and_wall_seams_match_the_source` も `list.len() == 10` を固定で持つ。
- 確度: 確実
- 直し方の提案: Aoyama 固有の値（ピットメッシュの有無、ヴァージ幅、壁 ID）を pit.json か venue.json に持たせ、例はデータに従うだけにする。
- ビット一致への影響: 変わらない（描画用データの生成のみ。シミュレーションは読まない）
- 凍結クレート: 触れない
- KJPC での確認: 要る（書き出しを変えた場合は UE で路面とピットの見た目を確認）
- 修正の可否: 設計判断が要る（資産の形式を変えるため）

### [LOW] `PitLaneDef::is_valid` が一部の値の有限性・範囲を確かめていない（ID: A1-1-10）
- 場所: crates/sim-track/src/pit.rs:206-232
- 該当箇所: `let finite = [self.entry_start_s, self.limit_start_s, self.limit_end_s, self.exit_end_s, self.lane_t, self.box_t, self.limit_mps, self.cap_mps]`
- 何が問題か: `entry_join_t`・`exit_join_t`・`box_first_s`・`bay_lead_m`・`cap_lead_m` の有限性、`box_count > 0` を見ていない。`box_first_s` が NaN だと `box_s` が NaN になり、`box_class` は常に `Outside`、`in_bay_span` は常に偽になる。`track_frames` は `pit.box_count > 0` を別に assert している（呼び出し側の補い）。
- 根拠: 列挙された配列とその後の条件式に上記の値がない。
- 確度: 確実（検査の欠落はコードから一意）。実データ（aoyama_ring.pit.json）は妥当。
- 直し方の提案: 上記の値を `finite` 配列に加え、`box_count > 0`、`bay_lead_m >= 0`、`cap_lead_m >= 0` を条件に足す。
- ビット一致への影響: 変わらない（妥当なデータでは判定結果が同じ）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（検証の追加のみ。既存資産が通ることはテスト `the_asset_reads_and_is_valid` で確かめられる）

### [MEDIUM] `ChassisConstraint` が返す位置・姿勢・速度がそのまま `VehicleState` に書き込まれる（外部計算による実質的な書き換え口）（ID: A1-1-11）
- 場所: crates/sim-vehicle/src/contact.rs:50-68、crates/sim-vehicle/src/vehicle.rs:409-417・960-980
- 該当箇所: `if let Some(resolved) = constraint.resolve(ChassisMotion { ... }) { self.state.position = resolved.position; self.state.orientation = resolved.orientation; self.state.velocity = resolved.velocity; self.state.angular_velocity = resolved.angular_velocity; return; }`
- 何が問題か: 書き込みは形式上 `Vehicle::step` の中だが、値を決めるのは crate 外（sim-core の `VenueWalls`）の任意の実装で、力ではなく状態そのものを返せる。不変条件 8（`VehicleState` を `step()` 以外から書き換えない）の趣旨である「状態を変えるのは物理積分だけ」が、トレイト実装しだいで迂回できる。`ContactWrench`（力 + 作用点）と違い、物理的な上限（運動量・エネルギー）の保証がない。
- 根拠: トレイトの戻り値型 `ChassisResolution` は position/orientation/velocity/angular_velocity を持つ。実装は `crates/sim-core/src/venue_wall.rs:353` の 1 つだけ（参照のみ確認）。結果は `invariants_hold`（速度 200 m/s・角速度 50 rad/s 未満、有限）でしか検査されない。
- 確度: 確実（経路の存在はコードから一意）。実装が物理的に妥当かは段階 3（sim-core）で要確認。
- 直し方の提案: 解決結果を「衝撃力（インパルス）と作用点」で返す形にし、`Vehicle` 側で速度・位置へ反映する。少なくとも、返された速度の運動エネルギーが入力を超えないことを `step_with_constraint` 側で検査する。
- ビット一致への影響: 変わる（形を変えた場合）
- 凍結クレート: 触れる（凍結解除と設計判断が要る）
- KJPC での確認: 要る（壁接触の挙動を UE で目視）
- 修正の可否: 凍結クレート（sim-vehicle の凍結解除と設計判断が要る）

### [MEDIUM] 車種のハッシュが `Debug` 文字列の FNV で、ハッシュを保つために `Debug` を手書きして項目を隠している（ID: A1-1-12）
- 場所: crates/sim-vehicle/src/params.rs:279-319、crates/sim-vehicle/src/state.rs:119-173、crates/sim-core/src/racing_line.rs:202-206（参照のみ確認）
- 該当箇所: params.rs `/// Debug は手書きで speed_limiter_mps を含めない。sim-core の spec_hash が VehicleParams の Debug 文字列をハッシュしており、項目を含めると全車のハッシュが変わって焼き付け済みラインが無効になるため。` / racing_line.rs `p.tyre.combined_slip = sim_vehicle::CombinedSlip::Similarity; format!("{p:?}").bytes().fold(...)`
- 何が問題か: つぎはぎコード。ハッシュの入力が「`Debug` の出力」という表示用の形式に依存しているため、項目を足すたびに `Debug` の手書き・ハッシュ側での値の書き換え（`combined_slip` を固定値に上書き）といった特例が増えている。`speed_limiter_mps` のように物理に効く値がハッシュから漏れており、どの値がハッシュに入るかがコードを読まないと分からない。`VehicleState` の `Debug` も golden/digest を守るために手書きされている。
- 根拠: 上記 3 か所のコメントと実装。`TyreParams` は `#[derive(Debug)]` のままなので、新しいタイヤ係数を足すと全車のハッシュが変わる。
- 確度: 確実
- 直し方の提案: ハッシュ専用の関数（明示した項目を `to_bits()` で順に混ぜる）を sim-core 側に作り、`Debug` は表示専用に戻す。切り替え時に焼き付け済みラインの再生成が要る。
- ビット一致への影響: 変わらない（シミュレーション結果は変わらないが、焼き付け資産のハッシュ値は変わる）
- 凍結クレート: 触れる（`Debug` を戻す場合）。ハッシュ関数の新設だけなら触れない
- KJPC での確認: 要る（焼き付け資産の再生成と、既存の焼き付けとの一致確認）
- 修正の可否: 設計判断が要る（焼き付け資産の互換性に関わる）

### [LOW] 破綻検知のロールバックで `applied_power_loss` と `last_wheel_ground` が巻き戻らない（ID: A1-1-13）
- 場所: crates/sim-vehicle/src/vehicle.rs:426-455・481・527・610-617
- 該当箇所: `let snapshot = self.state.clone(); let tyre_snapshot = self.tyre; let powertrain_snapshot = self.powertrain; let slip_energy_snapshot = self.slip_energy_split_j; let service_snapshot = (...);` / `self.applied_power_loss = (self.applied_power_loss + 0.08 * dt).min(self.contact_power_loss);`
- 何が問題か: `invariants_hold` が偽のとき状態は破棄されるが、同じ step 内で進めた `applied_power_loss`（駆動力低下の進行）と `last_wheel_ground`（接地プローブの記録）は破棄されない。破棄された tick の影響が次の tick に残る。結果は決定的だが「更新を丸ごと破棄する」という文書（vehicle.rs:12）と食い違う。
- 根拠: スナップショットの対象に 2 つのフィールドが含まれていない。`last_wheel_ground` は `solve_suspension` 冒頭で毎回作り直され、`applied_power_loss` は `solve_wheels` で単調に増える。
- 確度: 可能性高（`recovered_steps > 0` の状況でのみ効く。再現は未実行）
- 直し方の提案: 2 つのフィールドもスナップショットに含めて戻す。
- ビット一致への影響: 変わる（ロールバックが起きた走行のみ。通常は起きない）
- 凍結クレート: 触れる（凍結解除と設計判断が要る）
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

### [LOW] 固定タイムステップの強制が `debug_assert!` だけで、release では任意の正の `dt` を受け付ける（ID: A1-1-14）
- 場所: crates/sim-vehicle/src/vehicle.rs:418-424
- 該当箇所: `debug_assert!(!(dt.is_finite() && dt > 0.0) || (dt - PHYSICS_DT).abs() < 1.0e-12, "sim-vehicle は固定タイムステップのみを受け付ける");` / `if !dt.is_finite() || dt <= 0.0 { return; }`
- 何が問題か: 不変条件 5（固定タイムステップのみ）が release ビルド（製品・FFI）では検査されない。呼び出し側が誤って可変 dt を渡しても黙って積分される。
- 根拠: release では `debug_assert!` は消え、続く分岐は非正・非有限しか弾かない。
- 確度: 確実
- 直し方の提案: release でも `(dt - PHYSICS_DT).abs() >= 1e-12` なら状態を変えずに戻る（`recovered_steps` 相当のカウンタを増やす）。
- ビット一致への影響: 変わらない（正しい dt しか渡していない限り）
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

### [LOW] ピット作業の要求値を検証せず、`invariants_hold` も消耗品を見ないため、NaN の装着温度で車が以後ずっと巻き戻り続けうる（ID: A1-1-15）
- 場所: crates/sim-vehicle/src/vehicle.rs:250-258・822-833・1003-1031
- 該当箇所: `self.service = Some(ServiceProgress { tyre_left_s: req.tyre_time_s, fuel_left_kg: req.refuel_kg.max(0.0), fit_temp_c: req.fit_temp_c });` / `*tyre = compound.initial_state(sv.fit_temp_c, 0.0);`
- 何が問題か: `fit_temp_c` が NaN だと交換後の `grip_factor` が NaN になる。その tick は `invariants_hold` が消耗品を見ないので通り、次の tick からタイヤ力が NaN になって毎 tick ロールバックされ、`recovered_steps` だけが増えて車が止まったままになる。
- 根拠: `request_service` に検証がない。`invariants_hold` は position/velocity/orientation/angular_velocity/wheel/engine_rpm のみ検査。`effective_mu` は `grip` を掛けるだけで NaN を通す（tyre.rs:75-81）。
- 確度: 要確認（呼び出し側が NaN を渡す経路は未確認。sim-core/sim-session の要求値は段階 3 で確認）
- 直し方の提案: `request_service` で `fit_temp_c` の範囲（`need_range` と同じ -50..300）と `tyre_time_s` の有限・非負を検査し、不正なら要求を捨てる。`invariants_hold` に `consumables` の有限性を加える。
- ビット一致への影響: 変わらない（妥当な値では同じ）
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

### [LOW] 凍結クレート内の小さな不整合（文書の付け違い・無意味な分岐・誤ったエラー種別）（ID: A1-1-16）
- 場所: crates/sim-vehicle/src/powertrain.rs:260-265・204、crates/sim-vehicle/src/params.rs:730-736
- 該当箇所: powertrain.rs `/// LSD によるアクスルトルクの左右配分。…` の直後が `fn coupled_front_share(`（`distribute_lsd` には文書がない） / `if drive_scale == 1.0 { stock } else { stock * drive_scale }` / params.rs `if !pt[0].is_finite() || !pt[1].is_finite() { return Err(VehicleParamsError::NonPositive { field: "engine.torque_curve", value: pt[1] }); }`
- 何が問題か: (1) LSD の説明が別の関数に付いている。(2) `x * 1.0 == x` は IEEE 754 で常にビット一致するため分岐は不要（つぎはぎ）。(3) rpm が非有限でも「正でない」エラーとして `pt[1]`（トルク）を報告し、原因が分かりにくい。
- 根拠: 該当行。
- 確度: 確実
- 直し方の提案: 文書を `distribute_lsd` へ移す。分岐を `stock * drive_scale` 1 行にする。非有限は `OutOfRange` か専用の種別で、非有限だった値を報告する。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

### [INFO] sim-vehicle に `#[ignore]` なしの長いテストがある（ID: A1-1-17）
- 場所: crates/sim-vehicle/tests/vehicle.rs:217-267（`t_veh_06_low_speed_is_stable_for_one_hour`、864,000 tick）、crates/sim-vehicle/src/consumable.rs:472-489（`u3_zero_input_decays_monotonically_to_env`、約 648 万回の `step_thermal`）、crates/sim-vehicle/tests/scenarios.rs:259-305（`performance_step_budget`、release のみの壁時計判定）
- 該当箇所: `let ticks = (3600.0 / PHYSICS_DT) as usize; // 60 分` / `for _ in 0..(240 * 1125 * 12) {`
- 何が問題か: 問題ではないが、通常のテスト時間の大部分を占めうる。`performance_step_budget` は A1-1-04 と同じく壁時計の合否判定。
- 根拠: 該当行のループ回数。
- 確度: 確実
- 直し方の提案: 段階 7 でテスト時間の内訳と合わせて判断する。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる（テストのみ）
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート

### [HIGH] `Corridor::widened` と `Trajectory::derived` がステーション数を浮動小数で再計算し、元の表と 1 つずれると範囲外アクセスで panic する（ID: A1-1-18）
- 場所: crates/sim-line/src/corridor.rs:134-152・166-174、crates/sim-line/src/trajectory.rs:122-136・138-164、crates/sim-line/src/lib.rs:61-70・79-86
- 該当箇所: corridor.rs:135 `let stations = Stations::new(self.stations.length, self.stations.step);` / trajectory.rs:128 `let stations = Stations::new(base.stations.length, base.stations.step);` / lib.rs:64 `let count = (length / step_m).ceil().max(4.0) as usize;`
- 何が問題か: 元の `Stations` は `count = ceil(L / step_m)`、`step = L / count`。派生側はその `step` から `ceil(L / step)` を計算し直すが、`L / (L / n)` は丸めで `n` をわずかに超えることがあり、`count` が `n + 1` になる。表（`white`/`limits`/`lateral`）は `n` 要素のままなので、`interp`・`finish` が添字 `n` を読んで panic する（panic しない場合も補間の間隔がずれる）。
- 根拠: `python3 -I` で再計算を再現: `L = 5189.346442180567`, `step_m = 2.8527794963678894` → `n = 1820`, `L / (L / n) = 1820.0000000000002`, `ceil = 1821`。長さを乱数で振ると step 1.5 m で約 3%、2.5 m で約 6% の長さで不一致。製品既定の `RacingLine::DEFAULT_STEP_M = 2.0`（sim-core/racing_line.rs:26）では 200 万件の乱数長で不一致 0 件（ただし証明ではない）。呼び出し元は sim-core world.rs:751-764 のピットイン経路（`line.step_m()` を使う。`step_m` は `attach_*_racing_lines(step_m)` の公開引数から来る）。
- 確度: 可能性高（丸めは実測で確実。panic の実行は未確認。既定の 2.0 m では起きない見込み）
- 直し方の提案: 両関数で再計算をやめ、`let stations = self.stations;`（`Stations` は `Copy`）／`base.stations` をそのまま使う。
- ビット一致への影響: 変わらない（不一致が起きない長さ・刻みでは `Stations::new` が同じ `count` と `step` を返すため、元の値をコピーしても同じビット）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（sim-line のみ。既存のビット一致テストと、刻み 2.8527… m の回帰テスト追加で検証可）

### [MEDIUM] sim-line が「`VehicleParams` を読むためだけ」の契約に反して `Vehicle` を実際に走らせている（ID: A1-1-19）
- 場所: crates/sim-line/Cargo.toml:9-11、crates/sim-line/src/handling.rs:6-8・108-164、crates/sim-line/src/speed.rs:9-12、crates/sim-line/src/lib.rs:7-9
- 該当箇所: Cargo.toml `# sim-vehicle への依存は &VehicleParams を読むためだけ（人間承認 2026-09-09）。` / handling.rs `use sim_vehicle::{ControlInput, FlatGround, Vehicle, VehicleParams, PHYSICS_DT};` … `car.step(&ControlInput { steer, throttle: thr, gear, ..Default::default() }, &g, &[], PHYSICS_DT);` / speed.rs `/// sim-line が sim-vehicle に依存する唯一の理由。`
- 何が問題か: `HandlingMap::measure` は車両物理を 6 速度 × 最大 9 点 × 14 秒（最大約 18 万 step）回し、ステア PI 制御（AI の操作量生成に相当）まで sim-line の中で持つ。承認された依存範囲と文書（「唯一の理由」）が実態と食い違い、ライン生成層が車両の動的挙動に依存するようになった。
- 根拠: 上記の import と `steady()` の実装。呼び出し元は sim-core world.rs:52（`Arc::new(sim_line::HandlingMap::measure(p))`、参照のみ確認）。
- 確度: 確実
- 直し方の提案: `HandlingMap` を sim-core（車両を走らせてよい層）へ移すか、依存契約と文書を改めて承認を取る。少なくとも Cargo.toml と speed.rs の文書を実態に合わせる。
- ビット一致への影響: 変わらない（移動だけなら同じ演算）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 設計判断が要る（crate の責務と承認済み依存の変更）

### [MEDIUM] `PerformanceEnvelope::wheel_mu` が凍結クレートの `effective_mu` の逐語コピーで、一致を確かめるテストがない（ID: A1-1-20）
- 場所: crates/sim-line/src/speed.rs:144-159、crates/sim-vehicle/src/tyre.rs:74-81
- 該当箇所: speed.rs `/// sim_vehicle::tyre::effective_mu と数式・クランプを逐語で一致させたコピー（sim-vehicle は凍結のため写す。片方を変えたらもう片方も直すこと）`
- 何が問題か: つぎはぎコード（同じ処理のコピー）。車両側の荷重感度式を変えると、速度計画だけ古い式のまま黙って食い違う。`effective_mu` は `pub(crate)` なので外から比較テストも書けない。
- 根拠: 2 つの関数本体が同じ式（`ratio`/`denom`/`(1/denom.max(0.2)).clamp(0.2,2.0)`）。sim-line のテストに両者を突き合わせるものはない（tests/line.rs・envelope_vs_vehicle.rs を読了して確認）。
- 確度: 確実
- 直し方の提案: 凍結解除のときに `effective_mu` を `pub` の自由関数として公開し、sim-line から呼ぶ。それまでは、同じ入力列で `Vehicle` の `friction_limit / load` と `wheel_mu` を比べる統合テストを足す。
- ビット一致への影響: 変わらない（同じ式を呼ぶだけ）
- 凍結クレート: 触れる（公開化する場合）。テスト追加だけなら触れない
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（共通化は凍結解除が要る。比較テストの追加は安全に直せる）

### [LOW] テストからしか使われない公開 API と、使われない重み付きの組み立てが本体に残る（ID: A1-1-21）
- 場所: crates/sim-line/src/trajectory.rs:78-98（`linear_for_test`）・228-255（`reference_kkt_for_test`）・283-392（`assemble_reference_system_weighted`）
- 該当箇所: `#[doc(hidden)] pub fn linear_for_test(...)` / `let weights = vec![1.0_f64; n]; assemble_reference_system_weighted(corridor, track, step_m, &weights)`
- 何が問題か: つぎはぎコード（テスト用の配線・使われない古い道）。`linear_for_test` は閉トラックで `t = slope * s` を作るため `s = L` で `slope * L` から 0 へ不連続になり、本番で呼ばれると壊れた軌跡になる。重み付き版は呼び出しが重み 1 の 1 か所だけで、速度重み（TASK-2-6）は棄却済み（sim-core racing_line.rs:40-42 の文書）。
- 根拠: grep で `linear_for_test` の呼び出しは sim-driver のテストだけ、`assemble_reference_system_weighted` は trajectory.rs:288 の 1 か所だけ。
- 確度: 確実
- 直し方の提案: テスト用関数を `#[cfg(any(test, feature = "test-hooks"))]` の背後に移す。重み付き版は重み 1 の式に戻すか、棄却の記録を残して削除する（`w ≡ 1` で同じビットになることは T-LINE-18 相当のテストで確認済みとコメントにある）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 設計判断が要る（sim-driver のテストが `linear_for_test` を使うため feature の追加が要る）

### [LOW] 古い文書・空の節見出しが残る（sim-line）（ID: A1-1-22）
- 場所: crates/sim-line/src/trajectory.rs:12-15、crates/sim-line/tests/envelope_vs_vehicle.rs:330-332・389-391・444-527、crates/sim-line/tests/line.rs:725-728・1059-1073、crates/sim-line/tests/envelope_vs_vehicle.rs:101-117
- 該当箇所: trajectory.rs `/// 本タスク（TASK-2-1）で生成できるのは [TrajectoryKind::Reference] のみ。`（`PitIn` は `derived` で生成される） / envelope_vs_vehicle.rs `// run_straight_brake / brake_decel_verbatim / … （すべて上の TASK-2-15 節で定義済み）を逐語で再利用する。`（該当関数はファイルに存在しない） / `let _ = n;`
- 何が問題か: 削除済みの計測ハーネスの見出しと説明だけが 80 行以上残り、存在しない関数を「上で定義済み」と書いている。読み手を誤らせる。
- 根拠: grep で `run_straight_brake` 等の定義がファイル内にない（説明文中にしか出ない）。
- 確度: 確実
- 直し方の提案: 空の節とその説明を削除し、`TrajectoryKind` の文書を現状（`PitIn` は `Trajectory::derived` で生成）に直す。`least_squares_slope` の未使用変数 `n` を消す。
- ビット一致への影響: 変わらない（コメントとテストのみ）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（コメントと未使用変数のみ）

### [LOW] 基準線のアクティブセットが収束しなかったとき、release では黙って劣化解を返す（ID: A1-1-23）
- 場所: crates/sim-line/src/trajectory.rs:744-761
- 該当箇所: `debug_assert!(false, "Trajectory::reference active set did not converge");` の後に `t[i] = t[i].clamp(lo, hi);` で返す
- 何が問題か: 製品ビルドでは警告も記録もなく、診断値（INFINITY）は `reference_kkt_for_test` でしか読めない。トラックを追加したときに劣化ラインで走っても気づけない。
- 根拠: `solve_and_finish` は診断を捨てている（trajectory.rs:115 `.0`）。
- 確度: 確実（収束しない入力は未確認）
- 直し方の提案: `Trajectory` に「収束したか」の読み取り専用フラグを持たせ、sim-core のライン生成時に確認してログか失敗にする。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 設計判断が要る（失敗時の扱いを決める必要がある）


### [CRITICAL] 周回の折り返し計算が wrap_s / signed_delta_s を通らず、各所で手書きされている（不変条件 6）（ID: A1-1-24）
- 場所:
  - crates/sim-track/src/pit.rs:80-82（`ahead`）、102・127（`in_cap_zone` / `cap_at` の起点）、108-109（`box_class` の符号付き差）、168（`box_s`）、172（`in_bay_span`）
  - crates/sim-track/src/venue.rs:152（`s.rem_euclid(track.length())`）
  - crates/sim-race/src/blue_flag.rs:482-488（独自の `signed()`）、623・629・633（`(… - …).rem_euclid(self.length)`）
  - crates/sim-race/src/pit.rs:295（`at_call_gate`）、372・375-381（`d_call` / `d_box`）、545（`past_road`）、583-590（`lane_clear` の `d`）、696-697（`car_alongside`）
  - 折り返しを考えない差: crates/sim-race/src/state.rs:280・313、crates/sim-race/src/pit.rs:535（`(c.s - …).abs()`）
  - 独自の正規化: crates/sim-line/src/lib.rs:88-94（`Stations::wrap_s`）
- 該当箇所（例）: blue_flag.rs:482-488
  ```
  fn signed(&self, from: f64, to: f64) -> f64 {
      let mut d = (to - from).rem_euclid(self.length);
      if d > self.length / 2.0 {
          d -= self.length;
      }
  ```
  pit.rs（sim-race）:375-381 も同じ形を 4 か所目として書いている。
- 何が問題か: 監査の不変条件 6（ラップ処理は `wrap_s` / `signed_delta_s` / `detect_lap_crossing` に一本化）に反する。手書き版は (a) 開いたトラック（`is_closed() == false`）の扱いがない（正規の `signed_delta_s` は spline.rs:514-516 で開いたトラックは素の差を返す）、(b) 長さ 0 近傍の扱いがない（spline.rs:518-520）、(c) 正規版を将来直しても（例: A1-1-01 の「L を返す」件）手書き版には届かない。state.rs:280・313 と pit.rs:535 の「進んだか」の判定は折り返しを考えないため、S/F（s=0）をまたいで小刻みに揺れる車は毎 tick ほぼ 1 周ぶん「進んだ」と数えられ、停止リタイアの計時がいつまでも始まらない。
- 根拠: 正規の `signed_delta_s` は crates/sim-math/src/spline.rs:513-527。`rem_euclid` と `rem_euclid_fast` はビット一致（crates/sim-math/tests/rem_euclid_fast.rs）で、`/ 2.0` と `* 0.5` も厳密に同じ値なので、**閉じたトラックでは今の数値は正規版と同じ**。違いが出るのは開いたトラック・長さ 0 近傍・正規版を変えたときと、折り返しを考えない差（state.rs / pit.rs:535）。
- 確度: 確実（違反の存在）。数値の差は閉じたトラックでは出ない。
- 直し方の提案: `PitLaneDef` / `BlueFlagAuthority` / `PitControl` / `RaceControl` に `&Track` か「長さと閉じているか」を持つ小さな周期型を渡し、`Track::signed_delta_s` / `wrap_s` を呼ぶ。進捗判定は `track.signed_delta_s(last, s).abs()` にする。
- ビット一致への影響: 閉じたトラックの置き換え部分は変わらない見込み（上の根拠）。state.rs / pit.rs:535 の進捗判定を直すと、S/F 上で揺れる車のリタイア時刻が変わりうる（通常走行では変わらない）。
- 凍結クレート: 触れない
- KJPC での確認: 要る（digest 一致の確認）
- 修正の可否: 設計判断が要る（`PitLaneDef` などの API が `length: f64` を取る形のため、引数の型を変える判断が要る）

### [HIGH] S/F の跨ぎ判定が 3 通りあり、境界の規則が違う。周回数も 2 系統が並走する（ID: A1-1-25）
- 場所: crates/sim-track/src/lap.rs:27-46（`detect_lap_crossing`）、crates/sim-race/src/lap_timer.rs:261-270、crates/sim-race/src/blue_flag.rs:525-536、呼び出し側 crates/sim-core/src/world.rs:115-127
- 該当箇所:
  - lap.rs:40-42 `if rel_prev < 0.0 && raw >= 0.0 { Forward } else if rel_prev > 0.0 && raw <= 0.0 { Backward }`（線ちょうど `rel_prev == 0.0` からは後退を数えない非対称）
  - lap_timer.rs:263-264 `crossed_forward = rel_prev < 0.0 && raw >= 0.0; crossed_backward = rel_prev >= 0.0 && raw < 0.0;`（対称）。同 255-260 のコメント「非対称だと往復のたびに前進側だけ誤検出し、振動免疫が壊れる」
  - blue_flag.rs:536 `delta > 0.0 && rel < 0.0 && rel + delta >= 0.0` を 3 つ目として手書き
  - world.rs:117 `LapCrossing::Forward => self.laps_completed += 1`、同 120-126 のコメントが「S/F 線上で振動する車は 1 往復ごとに +1 される」と認めている
- 何が問題か: 不変条件 6（`detect_lap_crossing` への一本化）に反し、しかも規則が違う。`World::laps_completed`（非対称・後退で減らさない）と `LapTimer::laps_completed`（対称・高水位）が別の値を持ちうる。sim-session は `laps_completed`（World 側）を順位・ピット・レース状態に、`timing.timer(car).laps_completed()`（LapTimer 側）を別の用途に使っている（sim-session/src/lib.rs:345・432・556・1575、参照のみ確認）。スピンなどで S/F 上を後退→前進した車は World 側だけ 1 周増え、順位（不変条件 7）とチェッカー判定が LapTimer 側とずれる。
- 根拠: 上の引用。world.rs:126 のコメントは「振動を踏む経路は Driver AI / レース状態機械が未実装のため現状ゼロ」と書くが、現在はどちらも実装済み。
- 確度: 可能性高（規則の違いは確実。実レースで後退跨ぎが起きる頻度は要確認）
- 直し方の提案: `detect_lap_crossing` を対称規則（lap_timer.rs:263-264 と同じ）にそろえ、LapTimer と BlueFlag はそれを呼ぶ。World 側の周回数を LapTimer の高水位方式に寄せるか、どちらか一方だけを正とする。段階 3（sim-core / sim-session）と合わせて決める。
- ビット一致への影響: 変わりうる（後退跨ぎが起きたレースでは周回数が変わる）
- 凍結クレート: 触れない
- KJPC での確認: 要る（長いレースで World 側と LapTimer 側の周回数が一致するかの記録）
- 修正の可否: 設計判断が要る

### [HIGH] start_finish_s ≠ 0 のトラックで (laps, s) の順位と積算距離が壊れる（ID: A1-1-26）
- 場所: crates/sim-race/src/classification.rs:184-186（`total_s`）、218-226（順位の並べ替え）、81-92（`History::push` の debug_assert）。同じ規則の crates/sim-core/src/world.rs:2189-2202（`standings`、参照のみ確認）
- 該当箇所: classification.rs:185 `laps as f64 * self.track_length + s`、同 222 `cb.laps.cmp(&ca.laps).then_with(|| cb.s.partial_cmp(&ca.s) …)`
- 何が問題か: 周回数は S/F（`start_finish_s`）で増える（lap.rs:33-41）が、`s` は弧長の原点 0 で折り返す。`start_finish_s = sf > 0` のとき、S/F を越えて同じ周回数のまま原点 0 を過ぎた車（例: laps=k+1, s=0.1L）は、まだ原点手前の車（laps=k+1, s=0.9L）より後ろに並ぶ（実際は前）。積算距離 `total_s` も原点通過で L だけ減り、`History::push` の debug_assert（85-91）が debug ビルドで落ち、release では Gap/Interval の二分探索が誤る（同 82-84 のコメント自身がそう書く）。BlueFlag は `self.sf` を引いて比べており（blue_flag.rs:623・633）、この問題を避けている。Classification と World::standings だけが避けていない。
- 根拠: 出荷トラック aoyama_ring は `start_finish: 0.0`（assets/tracks/aoyama_ring.track.json:4733）なので今は表に出ない。sim-race の tests/classification.rs はすべて `start_finish: 0.0`（28 行）で、この場合を試していない。一方 tests/blue_flag.rs:27 と sim-core/tests/blue_flag_transport.rs は 0.3 を使っており、sf ≠ 0 のトラックは想定内。
- 確度: 確実（論理）。今の出荷トラックでは発生しない。
- 直し方の提案: 順位と `total_s` に使う `s` を `track.wrap_s(s - sf)`（S/F からの前進距離）にする。監査の不変条件 7 の「s」も「S/F からの前進距離」と読むよう文書をそろえる。sf ≠ 0 の円周トラックで順位と Gap を確かめるテストを足す。
- ビット一致への影響: sf = 0 なら変わらない見込み（ただし `wrap_s(s)` が L を返す端の扱い A1-1-01 に注意）。sf ≠ 0 では変わる（今は誤っている）。
- 凍結クレート: 触れない
- KJPC での確認: 要らない（クラウドのテストで確かめられる）。新しいトラックを足すときは要る。
- 修正の可否: 設計判断が要る（不変条件の文言と sim-core の standings も同時に変えるため）

### [MEDIUM] PitPlan::for_field は文書の「laps.0..=laps.1」と違い、上端の周回を引かない（ID: A1-1-27）
- 場所: crates/sim-race/src/pit.rs:78-85、テスト 911-918、呼び出し crates/sim-session/src/lib.rs:1415-1419（参照のみ確認）
- 該当箇所: pit.rs:78 `/// Draws the plan of n cars: a stop lap uniform over laps.0..=laps.1`、85 `r.range_i64(i64::from(laps.0), i64::from(laps.1)) as u32`
- 何が問題か: `Rng::range_i64` は `[lo, hi)`（crates/sim-math/src/rng.rs:117）なので、`RACE_STOP_LAPS = (16, 20)` では 20 周目のピットは一度も引かれない（16〜19 の一様）。同じクレートの strategy.rs:211-212 は「`range_i64` excludes its upper end」と書いて `+ 1` しており、こちらだけ漏れている。テスト（916）は `(16..=20).contains(l)` しか見ず、上端が出ないことを検出できない。
- 根拠: 上の引用。
- 確度: 確実
- 直し方の提案: 意図が「16〜20」なら `i64::from(laps.1) + 1` にする。意図が「16〜19」なら文書と `RACE_STOP_LAPS` の説明を直す。テストは各値が出ることも確かめる。
- ビット一致への影響: `+1` にすると変わる（ピット周回の抽選が変わり digest が変わる）。文書だけ直すなら変わらない。
- 凍結クレート: 触れない
- KJPC での確認: 要る（`+1` にした場合のレース結果・digest の更新）
- 修正の可否: 設計判断が要る（どちらが意図かを決める必要がある）

### [MEDIUM] lane_clear が 3 つのフラグで別ロジックに分かれ、本番では通らない道と魔法の数が多い（ID: A1-1-28）
- 場所: crates/sim-race/src/pit.rs:577-688（`lane_clear`）、270-286（設定 3 つ）、361-367、呼び出し crates/sim-session/src/lib.rs:1468-1470（参照のみ確認）
- 該当箇所:
  - pit.rs:602-610 `if !self.swept_release_forecast { let rear = if self.anticipate_fast_lane { … * 4.1 + 6.0 } …; return … }`
  - sim-session/src/lib.rs:1468-1469 `set_fast_lane_release_forecast(brisk_pits || formula_stop); set_swept_release_forecast(brisk_pits || formula_stop);`
  - pit.rs:624-628 と 639-644 に同じ形の「前回サンプルとの差分」クロージャが 2 つ
  - 617 `(-40.0..=22.0)`、622 `5.0`・`2.4`、632 `3.4`・`0.45`・`5.0`、635 `1.2`、651-652 `1.65`・`0.35`・`8.5`・`3.1`・`12.0`、665 `+ 2.0`・`3.1`・`6.0`、671・673 `0.55`・`7.0`、675 `5.8`、679-680 `1.9`・`3.7`、682 `0.45 + 0.27`・`0.7 + 0.30`、683 `2.15`
  - 611-612 `if !o.s.is_finite() … { return false; }`（他車の値が非有限だと解放が永遠に止まる。期限まで）
  - 627・651・678 は rustfmt が当たっていない書き方（`(o.t-previous.t)/dt`、`|clock:f64,duration:f64|`）
- 何が問題か: 本番（sim-session）では `anticipate_fast_lane` は必ず `swept_release_forecast` と同じ値で設定されるため、603-604 の「anticipate」側の式は本番では一度も評価されない（テスト 1005 だけが通る）。同じ関数に名前のない定数が 30 個近くあり、`RELEASE_BEHIND_M` などファイル冒頭の名前つき定数（26-40 行付近）と流儀が混ざっている。場当たりの特例を積み増した「つぎはぎ」の形。
- 根拠: 上の引用と grep（`set_fast_lane_release_forecast` の呼び出しは sim-session/src/lib.rs:1468 のみ）。
- 確度: 確実
- 直し方の提案: 解放判定を「旧ヒューリスティック」と「掃引予測」の 2 つの関数に分け、モードは 1 つの enum にする。使われない組み合わせは消すか enum から外す。数値は名前つき定数にまとめ、出所（測定・文書）を書く。差分クロージャは 1 つにする。
- ビット一致への影響: 定数の名前づけ・関数分割だけなら変わらない。本番で通らない道の削除も変わらない。
- 凍結クレート: 触れない
- KJPC での確認: 要る（分割後に digest が変わらないことの確認）
- 修正の可否: 設計判断が要る（モードの整理は sim-session の設定と一緒に決める必要がある）

### [LOW] 5 秒停止の判定が浮動小数の完全一致（==）になっている（ID: A1-1-29）
- 場所: crates/sim-race/src/pit.rs:502（関連 39・474-478）
- 該当箇所: `} else if car.stopped_outside_ticks as f64 == STOPPED_OUTSIDE_S * per_s {`
- 何が問題か: `ticks_per_s * 5.0` が整数でない設定（例えば 1/dt が整数でない値）では一度も成立せず、箱の外での停止違反と打ち切りが起きない。`stopped_outside_ticks` は 1 ずつ増えて範囲外で 0 に戻る（474-478）ので、`>=` で書いても今の設定では最初に成立する tick は同じ。
- 根拠: 上の引用。
- 確度: 確実（今の 60 / 240 tick/s では実害なし）
- 直し方の提案: `>=` にする。
- ビット一致への影響: 変わらない（整数の閾値では最初に成立する tick が同じで、成立した tick に状態が Released へ移るため）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる

### [LOW] tick の引き算と添字が、入力の前提が崩れると panic する（ID: A1-1-30）
- 場所: crates/sim-race/src/pit.rs:497（`tick - z`）、527（`tick - released`）、539（`tick - car.progress_tick`）、370-371（`cars[i]` を `self.cars.len()` で回す）；crates/sim-race/src/state.rs:265-267（`self.last_progress_s[i]` を `cars.len()` で回す）；crates/sim-race/src/strategy.rs:241-242・260（`self.cars[i]`・`own[i]` を `field.len()` で回す）
- 該当箇所: pit.rs:527 `&& tick - released <= watch`、state.rs:266 `self.last_progress_s[i] = car.s;`、strategy.rs:242 `let car = &mut self.cars[i];`
- 何が問題か: tick が単調でない呼び出し（巻き戻し・再生）や、車の数が初期化時と違う入力で、debug では panic、release では u64 の折り返しで誤判定する。同じファイルの他の箇所は `saturating_sub` を使っており（pit.rs:356・360・365・539 の後半）、流儀がそろっていない。state.rs は 277 行で `.get(i).unwrap_or(true)` と守っているのに 265-267 だけ守っていない。
- 根拠: 上の引用。
- 確度: 確実（今の呼び出し側は単調 tick・同じ台数で渡しているため実害は未確認）
- 直し方の提案: 引き算は `saturating_sub` にそろえる。入口で `assert_eq!(cars.len(), self.cars.len())` を置く（classification.rs:202-206 と同じ形）。
- ビット一致への影響: 変わらない（前提が守られている入力では同じ値）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる

### [LOW] wrap_s が L を返すと BlueFlagAuthority が座標エラーで止まる（A1-1-01 の波及）（ID: A1-1-31）
- 場所: crates/sim-race/src/blue_flag.rs:505-507
- 該当箇所: `if !car.s.is_finite() || !(0.0..self.length).contains(&car.s) { return Err(BlueFlagError::Coordinate(i)); }`
- 何が問題か: A1-1-01 のとおり `wrap_s` はごく小さな負の入力で `L` そのものを返しうる。その `s` をそのまま渡すと、半開区間 `[0, L)` の検査で `Coordinate` エラーになり、その tick の青旗判定全体が失敗する。
- 根拠: python3 で `fmod(-1e-13, 4138.123) + 4138.123 == 4138.123` を確認済み（A1-1-01）。
- 確度: 可能性高（発生には s が負のごく小さい値になる必要があり、頻度は要確認）
- 直し方の提案: A1-1-01 の修正（`wrap_s` の結果が L なら 0 にする）で一緒に直す。
- ビット一致への影響: A1-1-01 を直すと、まれに s が L → 0 に変わる
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 設計判断が要る（A1-1-01 と同じ判断）

### [LOW] 「最後の呼び出し」余裕 150 s が 2 か所に別名で書かれている（ID: A1-1-32）
- 場所: crates/sim-race/src/pit.rs:26、crates/sim-race/src/strategy.rs:510-511
- 該当箇所: pit.rs:26 `const WINDOW_LAST_CALL_MARGIN_S: f64 = 150.0;`、strategy.rs:510-511 `/// pit.rs's last call comes this long before the window closes [s].` `const LAST_CALL_MARGIN_S: f64 = 150.0;`
- 何が問題か: strategy 側はコメントで pit 側の値の写しだと認めている。片方だけ変えると戦略 AI とピット制御の「最後の呼び出し」がずれる。コピーによるつぎはぎ。
- 根拠: 上の引用。
- 確度: 確実
- 直し方の提案: pit.rs の定数を `pub(crate)` にして strategy.rs から参照する。
- ビット一致への影響: 変わらない（同じ値）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる

### [LOW] 同じ事実を二重に持つ入力・写したロジック（sim-race）（ID: A1-1-33）
- 場所: crates/sim-race/src/grid.rs:107-121（`GridSpec::start_finish_s`）、crates/sim-race/src/state.rs:280-282 と 313-315
- 該当箇所: grid.rs:121 `pub start_finish_s: f64,`。呼び出し側はすべて `start_finish_s: track.start_finish_s()` を渡している（sim-core/tests の 9 か所、grep で確認）。state.rs:280 と 313 は同じ「進んだか」の判定と更新を 2 回書いている。
- 何が問題か: `GridSpec` は `track` も受け取る（grid.rs:150 の `build_with_row_spacing(track, …)`）ので、S/F 位置を別に受け取る必要がない。違う値を渡せば、グリッドとラップ計時の S/F がずれる。state.rs の重複は片方だけ直す事故の元（A1-1-24 の進捗判定を直すときも 2 か所必要）。
- 根拠: 上の引用と grep。
- 確度: 確実
- 直し方の提案: `GridSpec` から `start_finish_s` を外して `track.start_finish_s()` を使う（違う位置が要るテストは別の口を用意する）。state.rs の判定は小さな関数にまとめる。
- ビット一致への影響: 変わらない（今の呼び出しは同じ値を渡している）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 設計判断が要る（`GridSpec` は公開 API で sim-core のテストが多数使う）。state.rs の関数化だけなら安全に直せる。

### [LOW] sim-race のテストに判別力のないアサートと、本体と同じ式で期待値を作るテストがある（ID: A1-1-34）
- 場所: crates/sim-race/tests/lap_timer.rs:495-502・551-558（N2）、670-676（N5）、crates/sim-race/tests/classification.rs:34-43・77-82
- 該当箇所:
  - lap_timer.rs:575-580 のコメント自身が「前 2 本の N2 テストは diff <= 1 を主張するのみで … 判別力ゼロだった」と書いているが、その 2 本はそのまま残っている
  - lap_timer.rs:670-676 `assert!(diff <= 1, "teleport permanently dropped a lap confirmation …")` — 検出したいバグは「恒久的に 1 周少ない」（619-623 のコメント）なので、`diff == 1` のバグでもこのアサートは通る（`is_timed` の確認 681-685 だけが判別している）
  - classification.rs:34-43 `expected_order` は本体（classification.rs:218-226）と同じ比較を書き写しており、どちらも sf = 0 のトラックだけで試している
- 何が問題か: テストが落ちるべきときに落ちない。A1-1-26（sf ≠ 0 の順位）を検出できない。
- 根拠: 上の引用。N5 の筋書きでは終了時に両車とも 6 周（基準車は 0 から約 6.2 周、テレポート車は 50 m から 5 周 + 既に 1 周）なので、`assert_eq!` にしても正しい実装では通る見込み（クラウドでテスト実行して確認が要る）。
- 確度: 確実（判別力がないこと）
- 直し方の提案: N5 は `assert_eq!(reference.laps_completed(), teleported.laps_completed())` にする。N2 の 2 本は N6 に置き換わった旨を書いて消すか、意図を「発散しない」だけに書き直す。Classification のテストに sf ≠ 0 の円周トラックを足す（A1-1-26 を直すまでは失敗する）。
- ビット一致への影響: 変わらない（テストのみ）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（N5 の締め付けと N2 の整理。sf ≠ 0 のテスト追加は A1-1-26 と一緒に設計判断）

### [LOW] 順位の比較が NaN を「等しい」とみなし、全順序にならない（ID: A1-1-35）
- 場所: crates/sim-race/src/classification.rs:219-226、crates/sim-core/src/world.rs:2191-2200（参照のみ確認）
- 該当箇所: `cb.s.partial_cmp(&ca.s).unwrap_or(core::cmp::Ordering::Equal)`
- 何が問題か: `s` に NaN が 1 台でも入ると比較が推移律を満たさない。Rust 1.81 以降の `sort_by` は全順序でない比較関数で panic してよいことになっており（ツールチェーンは 1.95.0）、NaN 混入時に順位表示が落ちるか、並びが入力順に依存して不定になる。
- 根拠: 上の引用、rust-toolchain.toml の 1.95.0。
- 確度: 可能性高（NaN が入る経路は未確認。sim-vehicle の `invariants_hold` が状態の有限性を見ているので頻度は低い）
- 直し方の提案: 入口で `s.is_finite()` を検査して弾くか、`total_cmp` を使う。
- ビット一致への影響: `total_cmp` は -0.0 と 0.0 を区別するため、同着の並びが変わりうる。入口の検査だけなら変わらない。
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 設計判断が要る（NaN を受けたときの扱いを決める）

### [LOW] rustfmt が当たっていない行があり、CI も rustfmt を確認していない（ID: A1-1-36）
- 場所: crates/sim-race/tests/state.rs:336-356、crates/sim-race/src/pit.rs:627・651・678、.github/workflows/ci.yml:23-26（参照のみ確認）
- 該当箇所: state.rs:337 `let mut race=RaceControl::new(&[0.;4],cfg());`、ci.yml:26 `components: rustfmt, clippy`（入れるが `cargo fmt --check` の手順がない）
- 何が問題か: 後から足したコードだけ書式が違い、差分レビューで本質の変更と書式の変更が混ざる。CI が見ていないので広がる。
- 根拠: 上の引用。ci.yml に fmt の実行手順はない（1-80 行を確認）。
- 確度: 確実
- 直し方の提案: 該当ファイルに rustfmt をかけ、CI に `cargo fmt --all --check` を足す（他のクレートにも未整形があれば同時に出る）。
- ビット一致への影響: 変わらない（空白のみ）
- 凍結クレート: 触れない（凍結クレートに未整形があれば CI 追加時に除外が要る）
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（sim-race の 2 ファイルの整形。CI への追加は他クレートの状況次第）
