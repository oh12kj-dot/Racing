# 段階 4 指摘（担当 4: sim-ffi / sim-wasm / sim_ffi_smoke / view-engineering / build-wasm-mt.sh / race_digest_wasm.mjs）

対象コミット: master = abd3c6a0（クラウドのクローン /home/user/audit/repo）。読むだけ。cargo は回していない。
対象ファイル 24 本・8,875 行をすべて読了（reads-4.csv）。基準として DECISIONS.md の ADR-0007 節を読んだ。

---

### [HIGH] `sim_race_*` の読み出し 14 関数が `catch_unwind` で包まれていない（ADR-0007 の契約違反。panic で UE プロセスが abort する）（ID: A4-4-01）
- 場所: crates/sim-ffi/src/lib.rs:975（sim_race_surfaces）, :1034（sim_race_wheel_brake_slip）, :1325（sim_race_vehicle_count）, :1338（sim_race_clock）, :1366（sim_race_body_poses）, :1386（sim_race_wheel_poses）, :1406（sim_race_car_status）, :1427（sim_race_enable_contact_consequence）, :1440（sim_race_contact_power_loss）, :1464（sim_race_engine_rpm）, :1501（sim_race_gears）, :1532（sim_race_pedals）, :1563（sim_race_classification）, :1704（sim_race_passes）
- 該当箇所:
  ```rust
  pub unsafe extern "C" fn sim_race_car_status(...) -> i32 {
      if race.is_null() { ... }
      // SAFETY: 呼び出し側契約により有効なポインタ。
      let status = unsafe { &*race }.inner.car_status();
      copy_to_buffer(status, out, cap, written)
  }
  ```
- 何が問題か: ADR-0007 は「全ての可失敗呼び出しは int32_t ステータスを返し、境界全体を catch_unwind で包む」と決め、`sim_world_*`・`sim_race_create*`・`sim_race_step` などはそのとおり包んでいる。ところが後から足した `sim_race_*` の読み出し 14 関数は包んでいない。Rust 1.95（rust-toolchain.toml 固定）では、`extern "C"` の外へ抜けようとする panic はプロセスの abort になる。SimWorker スレッドから毎 tick 呼ばれる関数なので、panic があれば UE アプリがその場で落ち、`SIM_ERR_PANIC` もログも残らない。
- 根拠: 公開 32 関数の本体に `catch_unwind` があるかを機械的に数えた（包んでいる 14、包んでいない 18。包んでいない 18 のうち中身が自明なのは sim_last_error / sim_ffi_abi_version / sim_road_family_for_slot / sim_race_create_with_setup（包まれた関数へ委譲）の 4 つだけで、残り 14 が上の関数）。包まれていない中には panic しうる処理がある: `RaceSession::car_status` は `let mut position = [0u32; CARS]` と `&self.world.vehicles()[i]` を `0..CARS` で添字アクセスする（crates/sim-session/src/lib.rs:2008-2020）、`sim_race_surfaces` は車ごとに `last_wheel_ground` / `last_vehicle_contact` を呼ぶ。UE は 14 関数のうち 13 を呼んでいる（ue/Source を grep。呼ばないのは sim_race_contact_power_loss のみ）。
- 確度: 可能性高（包まれていないことは確実。実際に panic する入力は見つけていない）
- 直し方の提案: 14 関数の本体（null 検査の後）を `catch_unwind(AssertUnwindSafe(|| ...))` で包み、`Err` で `set_last_error(panic_message(..))` と `SIM_ERR_PANIC` を返す共通ヘルパに寄せる。`sim_race_vehicle_count` は `sim_world_vehicle_count` と同じく 0 を返す。シグネチャは変わらないのでヘッダも変わらない。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない（`cargo test -p sim-ffi` で足りる。UE は DLL を差し替えるだけ）
- 修正の可否: 安全に直せる（sim-ffi だけの変更で、シミュレーションの計算経路に触れず、シグネチャも変わらない。クラウドの cargo test で確かめられる）

### [HIGH] 製品の FFI 経路のレース結果がプロセスの環境変数で変わる（`RACING_TEAM_PITS` / `RACING_BRISK_PIT` / `RACING_EXPERIMENTAL_GREEN_PREP`）。同じ変数の既定が 2 か所で逆向き（ID: A4-4-02）
- 場所: crates/sim-session/src/lib.rs:1369, :1389, :1414 / crates/sim-driver/src/green_preparation.rs:52-57 /（経路）crates/sim-ffi/src/lib.rs:1645
- 該当箇所:
  ```rust
  // sim-session/src/lib.rs:1369（GT3 拡張・5/8 周のとき）
  let enabled = std::env::var("RACING_EXPERIMENTAL_GREEN_PREP").as_deref() != Ok("0");
  // :1389
  && std::env::var("RACING_BRISK_PIT").as_deref() != Ok("0");
  // :1414
  && std::env::var("RACING_TEAM_PITS").as_deref() != Ok("0");
  // sim-driver/src/green_preparation.rs:52-57（Driver::new の既定）
  static ENABLED: OnceLock<bool> = ...;
  std::env::var("RACING_EXPERIMENTAL_GREEN_PREP").ok().as_deref() == Some("1")
  ```
- 何が問題か: UE の `sim_race_create_with_setup` / `_with_weather` → `RaceSession::new_with_config` の製品経路で、ピットの呼び方・ピット作業時間・グリーン前の準備動作が、種ではなくプロセスの環境変数で切り替わる。ユーザーの PC にたまたまこの変数があると、同じ種・同じ設定で別のレースになり、受け入れ済みの digest が再現しない（決定性の前提「同じ種で同じ結果」が環境に依存する）。さらに `RACING_EXPERIMENTAL_GREEN_PREP` は sim-session では「"0" 以外なら有効」、sim-driver では「"1" のときだけ有効」と既定が逆で、`World::set_green_pass_preparation` が上書きするのは GT3 拡張 5/8 周の場合だけなので、それ以外のフィールド（Formula・Road など）では sim-driver 側の逆の既定が効く。sim-driver 側は OnceLock でプロセスに 1 回だけ読むので、テストの中で変えても効かない。
- 根拠: 3 つの変数を設定しているのはリポジトリのどこにもない（grep。docs/pit-team-strategy.md:28 が A/B 検証用の「内部診断スイッチ」と書くだけ）。sim-core/src/world.rs:1013-1019 が上書きの唯一の経路。`PIT_TEST_SEED` / `PIT_TEST_LAPS`（sim-ffi/src/lib.rs:1981-1982）は `#[cfg(test)]` かつ `#[ignore]` のテスト内だけなので製品には効かない（問題なし）。
- 確度: 可能性高（読み取りが製品経路にあることは確実。実際に変数が設定された環境は確認していない）
- 直し方の提案: 環境変数の読み取りを `Pb2Config` のフィールド（既定 = 今の既定値）へ移し、A/B 検証は設定で切り替える。sim-driver の OnceLock は凍結解除のうえで外し、`World` からの明示設定だけにする。どうしても残すなら `#[cfg(any(test, feature = "diagnostics"))]` に閉じる。
- ビット一致への影響: 変わらない（変数が未設定なら今と同じ値になるように移す場合）
- 凍結クレート: 触れる（sim-driver/src/green_preparation.rs）
- KJPC での確認: 要らない（ただし docs/pit-team-strategy.md の A/B 手順の書き換えが要る）
- 修正の可否: 設計判断が要る（sim-session 側は凍結外だが、診断スイッチの残し方の判断と、sim-driver 側の凍結解除が要る。担当段階は 2・3 と重なる）

### [MEDIUM] FFI と WASM で同じ詰め替えが二重になっている（前回監査の指摘 8 が未解消）（ID: A4-4-03）
- 場所: crates/sim-ffi/src/lib.rs:177-209（body_poses_of / wheel_poses_of）, :853-894（config_from_setup）, :1127-1150（From<CarStatus>）／ crates/sim-wasm/src/lib.rs:458-479（body_poses_of / wheel_poses_of）, :617-650（from_json_with_preset）, :757-784（car_status）
- 該当箇所:
  ```rust
  // sim-wasm/src/lib.rs:634-639
  let config = match preset {
      0 => sim_session::Pb2Config { mixed, ..sim_session::Pb2Config::default() },
      1 => sim_session::Pb2Config::pb2_current(mixed),
      2 => sim_session::Pb2Config::app(mixed, sim_session::UNLIMITED_LAPS),
  ```
  ```rust
  // sim-ffi/src/lib.rs:866-870 と同じ match。FFI 側はこの後 follow_gap の上書き・total_laps・with_desktop_pits() を足す
  ```
- 何が問題か: 姿勢の読み出し（`World::vehicles()` → 位置・クォータニオン）、preset 番号から `Pb2Config` への読み替え、`CarStatus` の並べ替えが 2 つのクレートに別々に書かれている。並びも違う（FFI の `SimCarStatus` は u32 を先に並べ、WASM の `car_status` は `car, position, laps, s, t, speed, pit_phase...` の順）。WASM の doc は preset 2 を「FFI `SIM_PRESET_APP` と同じ（GT3 を除く）」と書くが、FFI は setup の follow_gap・total_laps・`with_desktop_pits()` を足すので、周回数を限るとすぐ食い違う。
- 根拠: 両方を全文読んで比べた。preset の読み替えを変えるときに片方だけ直す事故が起きやすい形。
- 確度: 確実（コードの重複そのもの）
- 直し方の提案: preset・setup から `Pb2Config` への読み替えと姿勢・状態の詰め替えを sim-session（または新しい薄い共通モジュール）に 1 つだけ置き、FFI は `#[repr(C)]` への写し、WASM は `Vec<f64>` への平坦化だけをする。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 設計判断が要る（共通部分をどのクレートに置くかの判断が要る。計算は変えない）

### [MEDIUM] `SimRaceSetup::mixed` が 5 つの意味に重ねて使われ、`config_from_setup` が作った設定を特例分岐で丸ごと捨てている（ID: A4-4-04）
- 場所: crates/sim-ffi/src/lib.rs:863-890, :784-785 / crates/sim-ffi/include/sim_ffi.h:467-470
- 該当箇所:
  ```rust
  let gt3 = matches!(setup.mixed, 2 | 3) && setup.preset == SIM_PRESET_APP;
  let road = setup.mixed == SIM_APP_FIELD_ROAD && setup.preset == SIM_PRESET_APP;
  let mixed = if gt3 { true } else if road { false } else { flag("mixed", setup.mixed)? };
  ...
  if road {
      if setup.total_laps != 5 { return Err("production road class requires exactly five laps".into()); }
      config = sim_session::Pb2Config::app_road();
  } else if gt3 {
      config = sim_session::Pb2Config::app_gt3(setup.mixed == 3, config.total_laps);
  ```
- 何が問題か: ヘッダの doc では `mixed` は「4 車種の混走。0 なら全車が渡した spec」（真偽値）だが、実際は 0/1 = 真偽、2 = GT3、3 = GT3 拡張、4 = ROAD の列挙として使われ、2 と 3 には名前付きの定数がない。preset の match で作った設定は road / gt3 のとき丸ごと上書きされ、ROAD だけ「ちょうど 5 周」の特例がある。UE とのやり取りが番号の暗黙の約束に依存している。
- 根拠: ヘッダ sim_ffi.h:467-470 の doc と lib.rs:863-865 の分岐を比べた。2/3 の定数はヘッダにない（SIM_APP_FIELD_ROAD = 4 だけ）。
- 確度: 確実
- 直し方の提案: `field` を独立した列挙（SIM_FIELD_*）として名前付き定数を出し、`mixed` は真偽に戻す（ABI の追加版として）。少なくとも 2 と 3 の定数とヘッダの doc を足す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE 側の呼び出し値を合わせて直す場合）
- 修正の可否: 設計判断が要る（ABI の形を変えるため。定数と doc を足すだけなら安全）

### [MEDIUM] UE が DLL の ABI 版を比べていない。版の番号も v4 以降に足した関数では上がっていない（ID: A4-4-05）
- 場所: ue/Source/RaceSpectator/SimWorker.cpp:260 / ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp:3923 / crates/sim-ffi/src/lib.rs:726-728
- 該当箇所:
  ```cpp
  Abi = sim_ffi_abi_version();          // SimWorker.cpp:260（比べずに保存）
  UE_LOG(..., TEXT("SIMAPP abi=%u"), Worker ? Worker->GetAbi() : 0u);  // 表示だけ
  ```
  ```rust
  /// ABI 版。旧ヘッダ（`sim_world_*` のみ）は暗黙の 1。Phase 6D で `sim_race_*` を足して 2。
  /// APP1 M2 で `sim_race_create_with_setup` と `sim_race_passes` を足して 3。
  pub const SIM_FFI_ABI_VERSION: u32 = 4;
  ```
- 何が問題か: 実行時の `sim_ffi_abi_version()` とヘッダの `SIM_FFI_ABI_VERSION` を比べる箇所がないので、古い sim_ffi.dll が残っていても起動時に検出できない。git の履歴では v4 は試乗（b438317d）で上がり、その後に `sim_race_surfaces`・`sim_race_create_with_weather`・`sim_race_wheel_brake_slip` などを足したが版は 4 のまま（git log -S で確認）。比べたとしても、古い DLL に足りない関数は検出できない。doc は v3 までしか説明していない。
- 根拠: ue/Source を `GetAbi` / `SIM_FFI_ABI_VERSION` で grep（ログ出力 1 か所だけ）。
- 確度: 確実
- 直し方の提案: SimWorker::Run の最初で `sim_ffi_abi_version() != SIM_FFI_ABI_VERSION` ならエラーにする。関数を足すたびに版を上げ、doc に各版で足したものを書く。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE のビルドと、古い DLL で起動が止まることの確認）
- 修正の可否: KJPC確認が要る（UE C++ の変更。版を上げると sim-ffi のテスト `abi_version_matches_constant` も直す）

### [MEDIUM] UE から使われていない旧 API `sim_world_*` と、それだけが使う「テストから写した配線」が残っている（ID: A4-4-06）
- 場所: crates/sim-ffi/src/lib.rs:135-174（D_LAT_M・varied_models）, :211-323（WorldHandle）, :470-701（sim_world_* 7 関数）/ tools/sim_ffi_smoke/smoke_test.py 全体 / tools/ue_python/bake_sim_ffi.py
- 該当箇所:
  ```rust
  /// `crates/sim-core/tests/perf_budget.rs::varied_models` と同一の生成規約
  /// （範囲・分布）を転記する。
  fn varied_models(seed: u64, n: usize) -> Vec<DriverModel> {
      let mut rng = Rng::from_seed(seed).derive("sim_ffi::varied_models");
  ```
- 何が問題か: ue/Source は `sim_world_*` を 1 つも呼ばない（grep）。呼ぶのは M8 スパイクの代替経路の 2 ツール（smoke_test.py、bake_sim_ffi.py）だけ。この経路のために、テストファイル（perf_budget.rs の varied_models、task4_5_grid_widen.rs の E0_MAX_M = 2.6）から写した能力値生成とグリッド幅が製品 DLL に入っている。写した側とラベル（"varied_models" と "sim_ffi::varied_models"）が違い、片方を直してももう片方は変わらない。
- 根拠: crates/sim-core/tests/perf_budget.rs:74-94 と lib.rs:154-174 を比べた。tools/ue_build/check_coords.py・ref_digest.py は `sim_race_*` を使う。
- 確度: 確実
- 直し方の提案: smoke_test.py を `sim_race_create_with_setup` 経路に移し、bake_sim_ffi.py（ADR-0007 §4 の代替経路）を退役させたうえで `sim_world_*` と WorldHandle を外す（ABI の版を上げる）。残すなら「診断専用・製品は使わない」と doc に明記する。
- ビット一致への影響: 変わらない（`sim_race_*` は WorldHandle を使わない）
- 凍結クレート: 触れない
- KJPC での確認: 要る（bake_sim_ffi.py を使う手順が残っていないかの確認）
- 修正の可否: 設計判断が要る（ABI からの削除とツールの退役の判断）

### [MEDIUM] WASM のスレッド版ビルドだけが固定されていない nightly を使う（ID: A4-4-07）
- 場所: tools/build-wasm-mt.sh:10 / view-engineering/README.md:38-40
- 該当箇所:
  ```sh
  rustup run nightly wasm-pack build crates/sim-wasm --target web --out-dir ../../view-engineering/pkg-mt --release -- -Z build-std=panic_abort,std
  ```
- 何が問題か: rust-toolchain.toml は「ビット一致再現の前提」として 1.95.0 に固定しているが、pkg-mt だけは日付のない `nightly` で std ごと作り直す（`-Z build-std`）。wasm32 の `f64::sin` などは std 側の libm 実装なので、nightly が上がると数学関数の結果が変わりうる。docs/phase-6d-native-wasm-bits.md は「ブラウザ内では 1 スレッド・複数スレッドに依らず同じビット」と書くが、その前提はビルドした日の nightly に依存する。
- 根拠: rust-toolchain.toml の channel = "1.95.0"、build-wasm-mt.sh:10。nightly の日付を残す仕組みもない。
- 確度: 要確認（実際に結果が変わるかは nightly の版を変えて比べないと分からない）
- 直し方の提案: `nightly-YYYY-MM-DD` に固定し、README と docs に書く。pkg と pkg-mt の `state_digest` を比べる確認（race_digest_wasm.mjs の MT 版）を手順に加える。
- ビット一致への影響: 変わらない（シミュレーションのコードは変えない）
- 凍結クレート: 触れない
- KJPC での確認: 要る（固定する日付で pkg-mt が作れることの確認）
- 修正の可否: 設計判断が要る（どの日付に固定するかの判断）

### [LOW] Engineering View の JS が Rust の並び・定数・規則を手で写している（ID: A4-4-08）
- 場所: view-engineering/src/race_replay.js:246-252（standings を JS で並べ直す）, :78-79・race_worker.js:187-188（35・25・12 の手書きストライド）, main.js:73-90・942（PHYSICS_DT、32、8、12、DRIVER_MODES、25）, main.js:977-981（sectorOf）, race_view.js:9-13（STATUS_FIELDS）, track_mesh.js:45-46（stationS）, main.js:100-144（JS の簡易グリッド）
- 該当箇所:
  ```js
  /** World::standings と同じ規則（laps, s の降順）。 */
  standings() {
    ...
    ids.sort((a, b) => st[b * this.stride + 2] - st[a * this.stride + 2] || st[b * this.stride + 3] - st[a * this.stride + 3]);
  ```
- 何が問題か: 順位の規則（原則 7）、セクター判定、ステーションの s、各配列の要素数、DriverMode の番号を JS が独自に持っている。Rust 側を変えると JS は黙ってずれる。README 自身が「ビューア側で再計算してはならない」と書いている。`?world=free` の JS グリッドは ADR-0007 §2 の申し送り（build_grid に置き換え）が残ったまま。
- 根拠: 全ファイルを読んだ。今の値は Rust と一致している（DriverMode の判別子 0/1/5/6 と DRIVER_MODES の位置、STATUS_FIELDS と car_status の並びを確認した）。
- 確度: 確実（重複そのもの。今の時点での食い違いはない）
- 直し方の提案: ストライド・定数・`WasmRace::standings` の記録を WASM から渡す（`car_status_stride()` と同じ形）。JS の並べ直しと sectorOf をやめる。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（ブラウザでの表示確認）
- 修正の可否: 設計判断が要る（WASM の API を足す判断。wasm-pack のビルドがクラウドで確かめられない）

### [LOW] doc とヘッダの説明が古い・自己矛盾している（SIM_ERR_PANIC、ABI 版、sim_world_destroy）（ID: A4-4-09）
- 場所: crates/sim-ffi/src/lib.rs:357-359, :695-696, :726-727 / crates/sim-ffi/include/sim_ffi.h:53-56, :59-62
- 該当箇所:
  ```rust
  /// ステータスコード: 境界内で Rust panic を捕捉した
  /// （**release cdylib では到達しない** — クレートドキュメント参照）。
  pub const SIM_ERR_PANIC: i32 = -8;
  ```
- 何が問題か: クレート doc（lib.rs:29-39）とワークスペースの Cargo.toml（[profile.release] は unwind）は「release cdylib でも catch_unwind が効く」と書くのに、SIM_ERR_PANIC と sim_world_destroy のコメントは「release では到達しない／限界がある」と逆のことを書いている（panic = "abort" だった頃の名残り）。ABI 版の doc は v3 までで止まっていて、値は 4。
- 根拠: Cargo.toml:13-19 で panic の指定がないことを確認。
- 確度: 確実
- 直し方の提案: 2 か所のコメントを「release でも捕捉する」に直し、ABI 版の doc に v4（試乗の入力 API）を足す。ヘッダは `cargo test -p sim-ffi -- --ignored write_header` で作り直す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（コメントとヘッダの再生成だけ。CI のヘッダ一致テストで確かめられる）

### [LOW] 一部のエラーの戻り値で `sim_last_error` が更新されず、前のエラー文字列が残る（ID: A4-4-10）
- 場所: crates/sim-ffi/src/lib.rs:1428-1431（sim_race_enable_contact_consequence）, :1443（sim_race_contact_power_loss）, :1544-1545（sim_race_pedals）
- 該当箇所:
  ```rust
  if race.is_null() { return SIM_ERR_NULL_HANDLE; }
  if enabled > 1 || !unsafe { &mut *race }.inner.configure_contact_consequence(enabled != 0) {
      return SIM_ERR_INVALID_ARGUMENT;
  }
  ```
- 何が問題か: 他の関数はエラーのたびに `set_last_error` を呼ぶが、この 3 関数は呼ばない。UE の SetError が `sim_last_error()` を読むと、無関係な古いメッセージ（または空文字列）を出す。
- 根拠: 同じファイルの他の関数（例 :1338-1346）と比べた。
- 確度: 確実
- 直し方の提案: 3 か所に `set_last_error(...)` を足す（「race is null」「enabled must be 0 or 1」「contact consequence can only be configured before the first tick」など）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（エラー文字列だけの変更。cargo test で確かめられる）

### [LOW] `str_from_c` が `&'static str` を返す（寿命の嘘）（ID: A4-4-11）
- 場所: crates/sim-ffi/src/lib.rs:399-407
- 該当箇所:
  ```rust
  unsafe fn str_from_c(ptr: *const c_char) -> Result<&'static str, FfiError> {
      ...
      // `'static` は嘘だが、この関数の戻り値は同一呼び出しの中でしか使わない
  ```
- 何が問題か: 今の呼び出し先（`WorldHandle::create`、`RaceSession::new*`、`configure_venue_walls`）は `&str` を受けて中身を写すだけなので実害はない（シグネチャを確認）。しかし `'static` を名乗るので、将来 `&'static str` を保持する API に渡してもコンパイラが止めず、呼び出し側のバッファ解放後の参照になる。
- 根拠: sim-session の `new` / `new_with_config` / `configure_venue_walls` のシグネチャを確認（いずれも `&str`）。
- 確度: 確実（今は未定義動作にならない）
- 直し方の提案: `unsafe fn str_from_c<'a>(ptr: *const c_char) -> Result<&'a str, FfiError>` にする（`CStr::from_ptr` と同じ形）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（型の注釈だけ。cargo build/test で確かめられる）

### [LOW] 路面の種類を転がり抵抗の浮動小数の一致で逆引きしている（ID: A4-4-12）
- 場所: crates/sim-ffi/src/lib.rs:997-1004
- 該当箇所:
  ```rust
  let surface = variants.iter().position(|kind| {
      (kind.properties().rolling_resistance - hit.rolling_resistance).abs() < 1e-8
  }).map_or(0, |k| 1 + k as u32);
  ```
- 何が問題か: 今は sim-core の路面プローブが `kind.properties()` の値をそのまま渡し（crates/sim-core/src/ground.rs:128-137）、5 種の値も別々（sim-track/src/surface.rs:39-63）なので正しく引ける。しかしコメントが言う「overrides」や天候で転がり抵抗を変えた瞬間、黙って 0（none）や別の種類になる。
- 根拠: 上の 2 ファイルを確認。
- 確度: 確実（今は正しく動く。壊れやすさの指摘）
- 直し方の提案: `GroundHit` に `SurfaceKind` を持たせて直接出す（`GroundHit` は sim-vehicle の型）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れる（sim-vehicle/src/ground.rs の GroundHit）
- KJPC での確認: 要らない
- 修正の可否: 凍結クレート（GroundHit の変更に凍結解除が要る）

### [LOW] RACE_DUMP の出力がネイティブと WASM で同じ形ではない（ID: A4-4-13）
- 場所: crates/sim-wasm/examples/race_digest.rs:37 / tools/race_digest_wasm.mjs:30-38
- 該当箇所:
  ```rust
  println!("{name} {i} {:016x} {x:e}", x.to_bits());   // 4 列
  ```
  ```js
  v.forEach((x, i) => out.push(`${name} ${i} ${bits(x)}`));   // 3 列。コメントは「same lines as the native example」
  ```
- 何が問題か: 2 つの出力を diff して最初に違う値を探す道具なのに、ネイティブ側だけ 4 列目（値の 10 進表記）があるので、全行が違って見える。
- 根拠: 両方を読んで比べた。
- 確度: 確実
- 直し方の提案: ネイティブ側の `{x:e}` を外す（または JS 側にも値を足す）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（example の出力だけ。cargo build -p sim-wasm --examples で確かめられる）

### [LOW] スモークテストは旧 API だけを実 DLL で確かめ、製品の `sim_race_*` は DLL 経由で一度も通らない。コメントの出典も違う（ID: A4-4-14）
- 場所: tools/sim_ffi_smoke/smoke_test.py:59-65, :98-146
- 該当箇所:
  ```python
  # Aoyama Ring's length, from crates/sim-core/tests/grid_spawn.rs
  # (`assert!((wv.track_length() - 4139.0).abs() < 2.0)`)
  AOYAMA_RING_LENGTH_M = 4139.0
  ```
- 何が問題か: ctypes で宣言しているのは `sim_world_*` と `sim_last_error` だけ。UE が使う `sim_race_*` の書き出し（記号名・呼び出し規約）を実 DLL で確かめる手段がない（rlib のテストは DLL を通らない）。引用している assert は grid_spawn.rs にはなく、crates/sim-wasm/src/lib.rs:1451 にある。CI もこのスクリプトを走らせない。
- 根拠: grep で 4139 の出典を確認。.github/workflows/ci.yml を確認。
- 確度: 確実
- 直し方の提案: `sim_race_create_with_setup` → step → car_status / body_poses → destroy の 1 往復を足す。コメントの出典を直す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（Windows の DLL で走らせる確認）
- 修正の可否: 安全に直せる（コメントの出典の訂正と、`--dll` に Linux の .so を渡して走らせられる往復の追加。Windows の DLL での確認は別に KJPC で）

### [LOW] Engineering View の README の構成表とキー表が古い（ID: A4-4-15）
- 場所: view-engineering/README.md:78-88, :174-184
- 該当箇所:
  ```
  src/main.js           シーン構築・入力・ホバー読み取り・World の駆動
  src/track_mesh.js ... src/overlay.js
  ```
- 何が問題か: 構成に race_view.js・race_replay.js・race_worker.js・pool_worker.js と pkg-mt/ がない。表示レイヤの表に `u`（レーシングライン）・`i`（AI 目標）・`o`（ピットレーン）がない（overlay.js:21-23 にはある）。
- 根拠: 両方を読んで比べた。
- 確度: 確実
- 直し方の提案: 表に足す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（文書だけ）

### [LOW] スレッド版の起動に失敗したとき、待ちに上限がなく、先に作った WasmRace とワーカーが残る（ID: A4-4-16）
- 場所: view-engineering/src/race_worker.js:38-50, :22-31
- 該当箇所:
  ```js
  const r = newRace(m);
  const n = r.enable_threads(want);
  // 全ワーカーが走り始めるまで最初の step を出さない（プールの契約）。
  await Promise.all(t.ready);
  ...
  } catch (e) {
    threadInfo.reason = `スレッドなしに戻した: ${e.message ?? e}`;
  }
  ```
- 何が問題か: プールのワーカーが 'ready' も error も返さないと `Promise.all` が永久に待つ（タイムアウトがない）。途中のワーカーが error で reject すると 1 スレッド版に戻るが、作った `r`（free() されない）と起動済みのワーカー（プールのループで待ち続ける）はそのまま残る。Engineering View はデバッグ用なので影響は小さい。
- 根拠: コードを読んだ。sim-core の `StepPool::with_spawner` は起動したワーカーを join しない（crates/sim-core/src/pool.rs:96-109）。
- 確度: 要確認（ブラウザで失敗を起こして確かめていない）
- 直し方の提案: 待ちにタイムアウトを付け、失敗時に `r.free()` と起動済み Worker の `terminate()` を呼ぶ。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（ブラウザでの確認）
- 修正の可否: KJPC確認が要る（ブラウザでしか確かめられない）

### [LOW] sim-ffi の一部が rustfmt を通っておらず、`#[test]` が境界モジュールの中に散らばっている（ID: A4-4-17）
- 場所: crates/sim-ffi/src/lib.rs:795-803, :896-929（`pub mod ffi` の中の `#[test]`）, :975-1017, :1427-1446（1 行に詰めた if など）
- 該当箇所:
  ```rust
  if race.is_null() { return SIM_ERR_NULL_HANDLE; }
  ```
- 何が問題か: 既存のスタイル（rustfmt 済み、テストは `mod tests` / `mod race_tests`）と違う書き方の追記が混ざっていて、継ぎ足しの跡が読み取りにくくしている。CI は `cargo fmt --check` を走らせていない。
- 根拠: ファイルを全文読んだ。.github/workflows/ci.yml に fmt の段がない。
- 確度: 確実
- 直し方の提案: `cargo fmt -p sim-ffi` をかけ、`ffi` モジュール内の `#[test]` を `race_tests` へ移す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（書式とテストの置き場所だけ。cargo test で確かめられる）

### [INFO] 確かめて問題がなかったこと（ID: A4-4-18）
- C ヘッダと Rust 構造体のレイアウト: ヘッダは cbindgen が `#[repr(C)]` の定義から作り、CI（.github/workflows/ci.yml:42-43）で再生成との一致を検査しているので、構造体の並びは構造上一致する。SimRaceSetup 32 B・SimPassEvent 16 B はテスト（lib.rs:2145-2148）あり。smoke_test.py の手書き ctypes（SimPose・SimCarTelemetry）もヘッダと一致。
- unsafe の前提: ハンドルは Box::into_raw / from_raw の対で、destroy は null を許す。二重解放は呼び出し側の責務と doc に明記。出力は `min(cap, len)` 個だけ書く。`copy_to_buffer` は `n > 0` のときだけ out の null を咎める（cap 0 の問い合わせを許す）。`sim_race_surfaces` / `_wheel_brake_slip` だけは `written` も必須（doc と一致）。スレッドは「1 本の専有スレッド専用」（ADR-0007 APP1 追記）を doc に書いている。
- `PIT_TEST_SEED` / `PIT_TEST_LAPS` は `#[cfg(test)]` の `#[ignore]` テスト内だけ。`RACE_DUMP` は example だけ。`SIM_POOL_SPIN`（sim-core/src/pool.rs:112）は速度だけに効き、UE の FFI 経路はプールを有効にしない（`set_step_pool` を呼ぶのは sim-ffi のテストだけ）。
- WASM の `unsafe` は wasm_bindgen のマクロ展開と `pool_worker_entry`（lib.rs:1057-1061）だけ。後者は JS から渡された u32 を `Box::from_raw` するので、pool_worker.js 以外が呼ぶと壊れる（公開された export。デバッグ用ビューアなので記録だけ）。
- ネイティブと WASM のビット差は docs/phase-6d-native-wasm-bits.md に既知として記録済み（UCRT と libm の差。案 B 待ち）。
- 修正の可否: 対象外（記録のみ）
