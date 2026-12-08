# APP1 結果

契約は [PLAN.md の APP1](../PLAN.md)。キャプチャ・ログは `target/app1/`（コミットしない）。

## G0 ツールチェーンゲート（2026-12-08、合格）

ブランチ `claude/app1-g0`（分岐元 84142e89）。

### 確認した事実
- `cargo build --release -p sim-ffi` で `target/release/sim_ffi.dll`・`sim_ffi.dll.lib` ができ、ヘッダは `crates/sim-ffi/include/sim_ffi.h`（ABI 2）。
- `sim_race_step(race, n)` は Simulation Tick を n 回進める（1 tick = `SIM_DT` = 1/60 s。`RaceSession::step` は `step_one` の繰り返しなので、分割の仕方に結果は依存しない）。20 秒 = 1200 tick。
- `arm` は `SIM_ARM_ALL`（1、受け入れ済みのレースと同じ配線）。seed は ctypes スモークテストと同じ 1。車両 spec は `assets/vehicles/gt_proto_a.spec.json`。

### コマンド
```powershell
cargo build --release -p sim-ffi
powershell -ExecutionPolicy Bypass -File tools/ue_build/build_app.ps1
powershell -ExecutionPolicy Bypass -File tools/ue_build/run_g0.ps1
python -I tools/ue_build/ref_digest.py
```

### 結果
| 項目 | 値 | 判定 |
|------|----|------|
| Build.bat（RaceSpectatorEditor Win64 Development）| 終了コード 0、`-Compiler` 指定なしで UBT が自動選択 | 合格 |
| コンパイラ | Visual Studio 14.44.35227 toolchain（MSVC 14.44.35207）、Windows SDK 10.0.26100.0。ISPC 1.24.0 | 記録 |
| `-game` 起動 | 終了コード 0、クラッシュなし、エディタ GUI 操作なし | 合格 |
| `SIMAPP abi` / `cars` / `sim_tick` / `nan` | 2 / 24 / 1200 / 0 | 合格 |
| `digest`（UE）| `0x6ddbdd6f3554f8c1` | — |
| `digest`（`ref_digest.py`、chunk 7 と 1200）| `0x6ddbdd6f3554f8c1`（両方） | **一致** |
| `step_ms_per_sim_s` | 124.6 ms（sim 1 秒の計算時間、ゲームスレッド 1 本。実時間の約 8 倍速）| 記録（M1 の入力）|
| `class`（先頭 5 台）| 0,1,2,3,4（20 秒時点、グリッド順のまま）| 記録 |

ログ: `target/app1/g0_build.log`、`target/app1/g0_run.log`。

### 実装メモ
- エディタ実行（`UnrealEditor.exe -game`）では exe が engine 側にあり、遅延読み込みは `ue/Binaries/Win64/sim_ffi.dll` を探さない。GameMode の BeginPlay で `FPlatformProcess::GetDllHandle` によりフルパスで先に読み込む（パッケージ版での要否は M5 で確認）。
- GameMode は `.uasset` を作らず URL 引数 `?game=/Script/RaceSpectator.RaceSpectatorGameMode` で指定。
- PS 5.1 の `>>` は UTF-16 で追記するため、ビルドログは `Out-File -Encoding utf8` で書く。

### 未検証・注意
- 起動から GameMode 開始まで約 93 秒（初回のシェーダー・アセット読み込み）。ゲーム時間 20 秒の進行に実時間約 37 秒（471 フレーム）かかった。エンジンの DeltaTime 上限と初期のヒッチによるものと見られるが、フレーム時間は測っていない（描画性能は M1 のゲート）。
- Game ターゲット（`RaceSpectator`）単体のビルドとパッケージは未実施（M5）。
- コンパイラ 14.51 は試していない（14.44 で通ったため不要）。
