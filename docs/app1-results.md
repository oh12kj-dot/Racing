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

## M2 レース設定と抜きイベント（2026-12-08、合格）

ブランチ `claude/app1-g0`、実装 commit 2931509a。Opus 監査（C1〜C6）全合格、APPROVED WITH NOTES、必須指摘なし。最初に 023a816c（demo の `Pb2Config`・`RaceSession::passes()`）を merge（ee0ce36a、衝突なし）。

### 構成
- `Pb2Config` に `follow_gap_dr`・`follow_gap_geom`（既定 false）と `total_laps`（既定 `UNLIMITED_LAPS` = 1,000,000、従来の `race_rules()` と同じ）を追加。`Pb2Config::app(mixed, total_laps)` は `pb2_current` に補正両方オンと周回数を足したもの。補正の setter は既定値でないときだけ、他の setter の後で呼ぶ（runner の `FOLLOW_GAP_DR/GEOM` と同じ順序）。
- 先頭が `total_laps` に達すると RaceState が Finished になる（車は走り続け、青旗と抜きの観測が止まる）。チェッカー後の表示は M3。
- `sim-ffi` ABI 3: `SimRaceSetup`（32 B、パディングなし。真偽値は u32 で 0/1 以外は INVALID_ARGUMENT）、`sim_race_create_with_setup`、`SimPassEvent {tick u64, car u32, opponent i32(-1)}`、`sim_race_passes(out, cap, written)`（`written == cap` なら大きな配列で呼び直す）。旧 `sim_race_create` は不変。ヘッダ再生成、コメントは「1 本の専有スレッド専用」。
- UE: `FSimWorker` は `SimRaceSetup` で生成し、記録を公開するたびに新しい抜きを読み、`FCriticalSection` 付きのリストに追記する。ゲームスレッドは `CopyPasses` で写しを取る。既定はアプリ用プリセット（`-SimAppPreset=1 -SimAppMixed=1 -SimAppFollowGap=1 -SimAppLaps=5`）。
- `ref_digest.py --setup app` と `app_race_check.py`（完走・NaN・抜き・ピット・DNF を JSON に出す）。

### コマンド
```powershell
cargo test --release --workspace
cargo test --release -p sim-core --test pb2_acceptance -- --ignored --exact pb2_session_equivalence
cargo test --release -p sim-ffi -- --ignored --exact race_tests::pb2_current_passes_match_session_race12 --nocapture
powershell -ExecutionPolicy Bypass -File tools/ue_build/run_m1.ps1 -Seconds 60
python -I tools/ue_build/ref_digest.py --setup app --mode frames --ticks 3600
python -I tools/ue_build/app_race_check.py --seed 1812594824 --follow-gap 1
```

### 結果
| 項目 | 値 | 判定 |
|------|----|------|
| `cargo test --release --workspace` | 967 合格、失敗 0（ignored 141）| 合格 |
| `pb2_session_equivalence`（既定経路）| runner ＝ session `0xd0c6151ba97c28ff`（114,120 tick）。M2 前の値は記録がないので、既定経路が変わっていない証拠は下の旧 `sim_race_create` のハッシュ一致で取る | 合格 |
| 旧 `sim_race_create` | 10,800 tick 全フレームのハッシュ `0xb2d9e0318a4513d7`（M1 と同じ）。既定の setup との 4 点ビット一致テストも合格 | 合格 |
| `sim_race_passes` 対 `passes()`（レース 12、`pb2_current`、93,600 tick）| 17 行が一致（demo の記録も 17 行）| 合格 |
| UE（アプリ用設定、60 s、1080p）| ハッシュ `0x801ca39c0e28a140` ＝ 参照、abi 3、NaN 0、先読みの待ち 0、frame p95 8.74 ms、sim 実時間倍率 3.09 | 合格 |
| アプリ用設定で 5 周完走（seed 3 つ）| 下表。全車完走、NaN 0、panic 0、DNF 0 | 合格 |

完走確認（`app_race_check.py`、tick は 60 Hz。ピットは 5 周では 0 回）:
| seed | 補正 | 先頭のチェッカー | 全車チェッカー | 抜き |
|------|------|------|------|------|
| 1812594824 | オン | 20,862 | 25,020 | 6 |
| 1812594824 | オフ | 20,866 | 22,540 | 3 |
| 1812594826 | オン | 20,822 | 22,667 | 5 |
| 1812594826 | オフ | 20,822 | 23,050 | 1 |
| 1812594828 | オン | 20,797 | 22,530 | 4 |
| 1812594828 | オフ | 20,797 | 22,519 | 1 |

補正オン・オフの比較（報告のみ、ゲートではない。runner の race_mj 設定、レース 8・10・12、600 s、`target/app1/m2_cmp/`）:
| | 抜き（`pass_completed`）| ブレーキ区間外の追突 tick | コース外の回数 | うち 8 m 超 | 詰まり（中心 6 m 未満 1 s 超）|
|---|---|---|---|---|---|
| オン | 10 / 9 / 7（計 26）| 0 / 3 / 0 | 8 / 7 / 2（計 17）| 3 / 0 / 0 | 1 / 2 / 0 |
| オフ | 8 / 3 / 6（計 17）| 0 / 0 / 0 | 1 / 4 / 0（計 5）| 0 / 0 / 0 | 1 / 0 / 0 |

補正オンは抜きが増えるが、コース外も増える（レース 8 で 8 回、1 m 超はみ出した車輪点 22,428 対 15）。600 s ではピット窓に届かないので、ピットの行（criterion 6・F1）は全車未停止で比較できない。補正を採用したときの評価（commit 2a9dcc42、両方オンでコース外 34→36）より差が大きい。原因は調べていない（追い抜きの作業は保留中）。

### 監査の非必須指摘（修正していない）
1. `RecordFrame` は記録を公開してから抜きを読むので、走行中に読むと、表示中のフレームと同じ tick の抜きが 1 回分遅れて見えることがある。今は join 後にしか読まない。M3 で抜きを使うときは「tick ≤ 表示中の tick」で絞る（または読む順序を入れ替える）。
2. `sim_race_passes` には `catch_unwind` と `set_last_error` がない（`sim_race_classification` と同じ形。panic する経路はない）。
3. `app_race_check.py` と `ref_digest.py --passes` は 4,096 行で打ち切り、`written == cap` を確かめない（26 分のレースで 17 行なので届かない）。

### 未検証
- `total_laps` 到達後の表示（M3）。チェッカー後も車は走り続ける。
- 15 分を超える長いレースのアプリ実行。
