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

## M1 リアルタイム駆動（2026-12-08、合格）

ブランチ `claude/app1-g0`、実装 commit a55dd2eb。Opus 監査（C1〜C7）全合格、必須指摘なし。

### 構成
- `FSimWorker`（FRunnable）が `SimRace` を生成から破棄まで 1 本で専有し、1 tick ずつ最高速で進めて毎 tick 1 フレーム（ボディ 24・ホイール 96・`car_status` 24・`classification`・sim tick、9,520 B）を記録する。フレーム 0 は生成直後。
- `FSimRecording`: 256 フレームのチャンクの追記専用。チャンク表は生成時に一度だけ確保。公開数は atomic（release/acquire）。15 分で約 514 MB。
- `ARaceSpectatorGameMode`: 10 秒先読みしてから再生。再生時刻はフレームの DeltaSeconds で進み、LIVE（計算済みの端）を越えない。60 Hz フレーム間を位置は線形、回転は slerp。`SimCar_NN` の部品アクタを動かす（重心から `mass.cg_height` だけ車体の下へずらした位置が車の原点）。sim へは書き戻さない。
- 座標変換は `SimCoords.h` の 1 か所: 位置 (x, z, y)×100 cm、四元数 (qx, qy, qz, qw) → (−qx, −qz, −qy, qw)（y↔z の入れ替えは鏡映なので軸ベクトルの符号が反転する）。
- カメラ: レベルの CineCamera を位置固定で使う。200 m 以内で最も近い車へパンし、焦点距離で約 30 m 幅に収める。範囲内に車がなければ元の向きに戻す。
- ADR-0007 に「1 本の専有スレッド専用」を追記（DECISIONS.md）。

### コマンド
```powershell
powershell -ExecutionPolicy Bypass -File tools/ue_build/build_app.ps1
powershell -ExecutionPolicy Bypass -File tools/ue_build/run_m1.ps1 -Seconds 180 -VideoSec 30 -VideoDelaySec 3
python -I tools/ue_build/ref_digest.py --mode frames --ticks 10800
python -I tools/ue_build/check_coords.py target/app1/m1_run.log
```

### 結果（3 分、1920×1080、`-game`）
| 項目 | 値 | 判定 |
|------|----|------|
| 終了コード・クラッシュ | 0・なし | 合格 |
| NaN（ボディ・ホイール全フレーム）| 0 | 合格 |
| 決定性ハッシュ（全 10,801 フレームのボディ姿勢）| UE `0xb2d9e0318a4513d7` ＝ 参照 `0xb2d9e0318a4513d7` | 合格 |
| 描画フレーム時間 | p50 6.88 ms、**p95 8.82 ms**、最大 31.05 ms（n 25,507）。GPU p95 5.27 ms、ゲームスレッド p95 8.40 ms、描画スレッド p95 7.60 ms | 合格（≤ 16.6 ms）|
| VRAM ピーク（nvidia-smi、GPU 全体）| 5,240 MiB（起動前 1,972 MiB）| 合格（≤ 7.0 GB）|
| 再生 | レース 180.00 s を実時間 180.01 s、先読みの待ち 0 フレーム | 記録 |
| sim の実時間倍率 | 3.78 倍（ワーカー 1 本、描画と並行。G0 のゲームスレッド単独では約 8 倍）| 記録 |
| 座標変換 3 サンプル（フレーム 600・3000・9000、車 0）| 位置の誤差 0、軸の誤差 ≤ 1.2e-9 | 合格 |
| 車体の向きと進行方向の差（参考）| −5.4°、+7.4°、−2.4° | 記録 |
| 先頭 5 台（180 s）| 0,1,2,3,4 | 記録 |

- 計測値は ffmpeg で録画しながらのもの（録画の負荷を含む）。
- 解像度: 表示倍率 150 % の画面では窓が 2,880×1,620 に引き伸ばされるが、ビューポートは 1,920×1,080（ログの `viewport=` で確認）。動画は 1,920×1,080 に縮小して保存。
- 証拠: `target/app1/m1_run.log`、`m1_vram.csv`、`m1_video.mp4`（再生 3〜33 秒）、`m1_shot1.png`、`m1_shot2.png`。

### Phase 0.5 M5（動きの破綻・ゴースト）の判定
連続 6 フレームと 30 秒の動画で、車の形の崩れと二重像は見当たらない。背景はカメラのパンでモーションブラーがかかる。車の画面位置が数 px 揺れる（30 fps 録画の抽出のばらつきか、カメラ追従の遅れ。原因は切り分けていない）。

### 途中で分かったこと
- GDI 録画（gdigrab）は DX12 の窓では途中から同じ画面しか取れない。Desktop Duplication（ddagrab）で、DPI を考慮して求めた窓のクライアント領域を切り出す方式にした。
- 遠くの車を長玉で狙うと画面が白く飛ぶ。`r.Fog 0` で比べても白いので、フォグは原因ではない。路面にほぼ水平な視線のときに起きるので反射が原因と推定しているが、検証していない（見た目は Phase 10）。M1 では追従範囲を 400 m から 200 m に絞った。画面全体が白っぽいのは Phase 0.5 からのプレースホルダの見た目。
- 車体の向きと進行方向の差は ±2〜7° で、符号が入れ替わるので変換の一定のずれではない。当初は 5° の判定を自分で置いていたが、これは変換ではなく物理量（スリップ角。既知の直線での蛇行 P1 と整合）なので、参考値に変えた。変換の正しさは位置と軸の完全一致で判定する。

### 監査の非必須指摘（修正していない）
1. 記録の上限が `-SimAppSeconds` に比例する（3,600 を渡すと約 2 GB）。計測用の引数を誤用したときだけ起きる。
2. `FMemory::Malloc` の null を確認していない（UE は確保失敗で fatal にする）。
3. 補間しているのが重心から下へずらした後の位置で、2 次の微小量だけずれる。
4. カメラの追従候補に撤去車が含まれる（経験則の範囲）。
5. `sim_ffi.h` の「ゲームスレッド専用」のコメントは M2 の ABI 更新で直す。

### 未検証
- ホイールの回転（車体と一緒に動くだけ。忠実度は Phase 10）。
- コースは L_Spike の 600 m のスライスだけ。それ以外の場所では車が地面のない所を走る（全周のコースは M4 のコース脇カメラの前に必要）。
- パッケージ版（M5）。
