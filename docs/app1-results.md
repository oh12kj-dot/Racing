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

## M3 計時タワーと再生操作（2026-12-08、合格）

ブランチ `claude/app1-g0`。Opus 監査は対象外（PLAN の表）。

### 構成
- `SRaceHud`（`RaceHud.h/.cpp`、Slate、C++ のみ）: 左上に計時タワー、上中央にバナー、下に再生バー。表示するのは `FHudModel` だけで、ボタンは `FHudActions` を呼ぶ。記録には触れない。
- タワー: 順位、車番（車 ID + 1）、GAP、INT、PIT/DNF、完了周回、見出しは `LAP n / 5`。並びは表示中のフレームの `classification` そのまま。
  - GAP・INT は計時ループ方式で、記録から求める。前の車が「この車の今の (laps, s)」に初めて達したフレームを二分探索し、そこからの経過時間を出す。
  - 1 周以上の差は `+N LAP`。
  - sim の `gap_to_leader_s` / `interval_s` は使わない。S/F 通過でしか更新されないので、周の途中で抜くと INT が負になる（1 回目の実行で `+-1.900` が出た）。
- 最終結果:
  - 先頭が `total_laps` に達したフレーム以降は `FINAL RESULT` を表示する。各車のチェッカーは、先頭のフィニッシュ後に初めてラインを越えたフレーム。
  - 並びは周回数、次にチェッカーの時刻の順。走行中の車、DNF の順に続く。
  - 先頭のフィニッシュから 5 秒間は `CHEQUERED FLAG` を出す。
  - チェッカーの判定は記録全体から一度だけ増分で求める。表示は「表示中のフレームまでに起きた分」だけなので、巻き戻しても同じ結果になる。
- 再生: 一時停止、×0.5/1/2/4/8、−60 s、−10 s、+10 s、シーク（スライダー）、LIVE（計算済みの端へ）、次の抜きへ。動かすのは読み出し位置だけ。端を越えて待つときは `WAITING` を表示する。
- 次の抜きへ:
  - `pass_completed` は仕掛けが決着した時刻で、2 台が実際に入れ替わったのはその 7〜10 秒前（2 件の実測）。
  - そこで、抜いた車が相手より前にいる最後の連続区間の最初のフレームを入れ替わりとし、その 4 秒前へ飛ぶ。遡るのは最大 60 秒。
  - 抜いた車をタワーで強調し、カメラの追従対象を優先する。バナーは `PASS #a ON #b`。
- キー: Space 一時停止、←−10 s、Shift+← −60 s、→ +10 s、↑↓ 速度、Home 先頭、L LIVE、N 次の抜き、Esc 終了。ボタンはフォーカスを取らない（Space がボタンに奪われない）。
- 検証用の `-SimAppScript="op;op;..."`: wait、waitframes、pause、play、speed、skip、seek、seekfinish、live、nextpass、key（プレイヤーの入力経路を通る。Shift は 1 フレーム前に押す）、shot、pose、quit。`-SimAppNoHud` で HUD を消せる。

### コマンド
```powershell
powershell -ExecutionPolicy Bypass -File tools/ue_build/build_app.ps1
powershell -ExecutionPolicy Bypass -File tools/ue_build/run_m3.ps1      # seed 1812594824、スクショは target/app1/m3_*.png
python -I tools/ue_build/ref_digest.py --setup app --mode frames --ticks 25141 --seed 1812594824
```

### 結果（seed 1812594824、5 周、1920×1080）
| 項目 | 値 | 判定 |
|------|----|------|
| 巻き戻し後の姿勢（30.000 s で一時停止、24 台の位置と回転の FNV）| 最初・各操作の後・最終結果の後の 3 回とも `0x093482679ad37080`。前の実行とも同じ | 合格 |
| 各操作 | 一時停止、×4、←、Shift+←（−60 s）、Space、↑↑↓↓、→、L、N、Home がログどおり。スクリーンショット 11 枚（`m3_01_paused` 〜 `m3_11_final`）| 合格 |
| 次の抜きへ | 2 回押して 2 件目まで（tick 4889 の #4→#3、入れ替わり 4478 → 70.6 s へ。tick 10758 の #12→#11、入れ替わり 10181 → 165.7 s へ）。画面では #4 が #3 の 0.083 s 後ろ | 合格 |
| 最終結果 | 先頭のフィニッシュ 20,862、最後のチェッカー 25,020、抜き 6（`app_race_check.py` と同じ値）。チェッカー時と全車完走後の表示を確認 | 合格 |
| 決定性 | 全 25,142 フレームのハッシュ `0x1c4aac01c6a674df` ＝ ctypes 参照、NaN 0 | 合格 |
| フレーム時間 | p50 8.24 ms、p95 9.42 ms、最大 527 ms（スクリーンショット撮影の止まり）。先読みの待ち 0 | 記録 |

### 未検証
- マウスでのボタン・スライダー操作（クリックで呼ぶ関数はキーと同じだが、クリック自体は自動確認していない）。Esc は FinishRun を呼ぶだけで、未確認。
- PIT と DNF の表示（5 周ではピットもリタイアも起きない）。
- タワーの車番は車 ID + 1。実車の番号・クラスの色は Phase 10。
- 抜きの場面でも、車が L_Spike の 600 m の外を走っていると画面に映らない（M4 の全周のコースとカメラが前提）。

## M4 カメラ 3 種とディレクター v0、手動上書き（2026-12-08、合格）

ブランチ `claude/app1-g0`、commit 6098d3c3。Opus 監査は対象外（PLAN の表）。

### 構成
- 全周のコース: L_Spike の 600 m スライスは実行時に隠し、sim-track の `frame_at` から作った断面表（`assets/tracks/aoyama_ring.frames.json`、`cargo run --release -p sim-track --example track_frames`）で UProceduralMeshComponent を作る（路面・縁石 1.2 m・芝 14 m・壁 1.1 m）。build_scene（Python）ではなく実行時生成にした（エディタ・アセット保存が要らず、sim の幾何と必ず一致する）。
- カメラ:
  - コース脇の長玉 17 基（`tools/tracks/make_cameras.py` → `assets/tracks/aoyama_ring.cameras.json`、約 230 m おき、次のコーナーの外側 22 m、高さ 7 m）。焦点距離は車が画面幅の約 1/16 になるよう距離から決める（18〜1000 mm）。
  - チェイス（後ろ 9.5 m・上 3 m）。
  - オンボード（ロールフープ付近）。
- ディレクター v0（`RaceDirector.h/.cpp`、描画を知らない純ロジック）:
  - 優先度は次のとおり。
    - 5: 手動。
    - 4: まだ映していない抜きの窓。交代窓は実際の入れ替わりの 4 秒前〜2 秒後、確定窓は `pass_completed` の ±2 秒。
    - 3: 映し終えた抜き、または窓と窓の間。
    - 2: 前車差 1.0 秒未満のバトル（計時ループ方式）。
    - 1: 先頭。
  - 1 ショットは 3〜12 秒。
  - 同時期に別の場所で起きた抜きは、窓の締め切りが早い順に交互に映す。
  - 抜きはコース脇から撮る。バトル・先頭は、コース脇・チェイス・コース脇・オンボードの順に回す。
  - 車がリグから外れたときの扱い:
    - 抜きのショットは次のリグへ渡す。
    - バトル・先頭のショットはアングルを変える。
- 手動上書き:
  - タワーの行をクリックするとその車を映す。
  - 数字キー 2 桁、または 1 桁 + 0.8 秒でその車番を映す。
  - C でカメラの種類を順に切り替える。
  - A で自動に戻る。
  - シーク・手動でのカットは、カットの数には数えない。

### コマンド
```powershell
powershell -ExecutionPolicy Bypass -File tools/ue_build/build_app.ps1
powershell -ExecutionPolicy Bypass -File tools/ue_build/run_m4.ps1      # 5 周を x1 で通し、target/app1/m4_video.mp4 と m4_run.log
python -I tools/ue_build/ref_digest.py --setup app --mode frames --ticks 54000 --seed 1812594824
```

### 結果（seed 1812594824、5 周、x1、1920×1080）
| 項目 | 値 | 判定 |
|------|----|------|
| 3 秒未満のカット | 60 カット（シーク・手動を除く）で 0。最短 3.00 s、最長 12.01 s | 合格 |
| 抜きイベント（`pass_completed`）±2 秒に当事者が画面内 | 6/6（100 %） | 合格（基準 80 %） |
| 実際の入れ替わり（交代窓）に当事者が画面内 | 5/6（83 %）。#5→#4 の交代は #4 のオンボードを映していて画面外 | 記録 |
| 画面内の判定 | カメラの視野内・600 m 以内・車が画面幅の 2 % 以上 | — |
| カメラの種類 | トラックサイド 37、オンボード 20、チェイス 4 | 記録 |
| 手動上書き | C で onboard→trackside→chase、`1`+`2` で #12、`select:4` で #4、A で自動へ（カットは数えない）。スクショ `target/app1/m3_m4_*.png`、ログ `m4_manual_run.log` | 合格 |
| 決定性 | 全 54,001 フレームのハッシュ `0xfdb3f78d57749a15` ＝ ctypes 参照、NaN 0 | 合格 |
| フレーム時間（録画中） | p50 9.55 ms、p95 12.30 ms、最大 32.1 ms。先読みの待ち 0 | 記録 |
| 動画 | `target/app1/m4_video.mp4`（440 s、38 MB） | — |

初回の実行（ディレクター修正前）では、交代窓のカバーが 4/6 で、全カットがトラックサイドだった。同時期の 2 件の抜きで先の車を撮り続けたのが原因。優先度の段と交代窓を入れた 2 回目では、確定窓が 4/6（67 %、不合格）になった。抜きの窓を「まだ映していないもの優先」にした 3 回目で合格した。合格基準は変えていない。

### 未検証・既知の制約
- 交代窓の「映した」の判定は、当事者がオンエアかどうかで行っている。相手車のオンボードでも映したと数えるので、その抜きの交代を見逃すことがある（上の #5 の 1 件）。
- マウスでのタワー行のクリックは自動確認していない（呼ぶ関数は `select` 操作と同じ）。
- ピットレーンの形は描いていない（5 周ではピットに入らない）。
- L_Spike のスライスはレベルから消さず、実行時に隠している。マテリアルはパス指定で読み込んでいる（M5 のパッケージで、クックに含まれるか確認する）。
- 見た目: 明るい場面で白飛びする（自動露出・素材）。全車が同じカラーリング。Phase 10 の範囲。

## M5 見られるアプリ版（Win64 パッケージ）（2026-12-08、合格）

- ブランチ `claude/app1-g0`。
- Opus 監査: C1〜C7 で合格（C5 は不足あり）。指摘 3 件（F1〜F3）は修正済み。下の判断台帳を参照。

### 構成
- `tools/ue_build/package_app.ps1`: BuildCookRun で Win64 Development のパッケージを作る（ビルド、クック、ステージ、pak、アーカイブ）。
  - 出力は `target/app1/package/Windows/`。
  - sim の入力 JSON 5 つを `Windows/RaceSpectator/SimAssets` へコピーする。
  - `sim_ffi.dll` は既存の RuntimeDependencies で `Binaries/Win64` に入る。
- 設定:
  - `GameDefaultMap` を L_Spike、`GlobalDefaultGameMode` を RaceSpectatorGameMode にした。exe を起動すると、すぐ 5 周の中継が始まる。
  - `MapsToCook` に L_Spike、`DirectoriesToAlwaysCook` に `/Game/Spike/Materials` を加えた（パス指定で読み込むマスターマテリアルのため）。
- コード:
  - `SimAssetsDir()`: `<project>/SimAssets` があればそこを読み、なければ `<repo>/assets` を読む。パッケージは自己完結する。
  - `-SimAppOut=`: スクリーンショットの出力先。
  - `-SimAppLaps=` は 1〜50 に制限し、範囲外なら警告ログを出す。記録の容量は周回数から決める（1 周 120 秒 + 300 秒、最低 15 分）。
  - 起動に失敗したときは、無人実行でなければ理由とログの場所をダイアログで出す。
- 引数（任意）: `-SimAppSeed=<n>`、`-SimAppLaps=<1..50>`。ログは `Windows/RaceSpectator/Saved/Logs/RaceSpectator.log`。

### エディタ GUI なしの再ビルド手順（新しく clone した場合）
1. 前提:
   - UE 5.8（既定 `C:\Program Files\Epic Games\UE_5.8`）と Win64 C++ ツールチェーン（VS 2026 / MSVC 14.44）。
   - Rust（cargo）、Python 3.10、Store 版 Blender。
2. 車両: `python tools/blender/generate.py --spec assets/vehicles/gt_proto_a.spec.json` → `build/vehicles/gt_proto_a.glb`。Blender は blender-launcher 経由で起動する（[tools/blender/README.md](../tools/blender/README.md)）。
3. シーン: `tools/ue_python/import_vehicle.py`、次に `tools/ue_python/build_scene.py` を、`ue_env.py` の `run_ue_python`（UnrealEditor-Cmd `-run=pythonscript`）で実行する（[tools/ue_python/README.md](../tools/ue_python/README.md)）。これで `ue/Content/Spike` ができる（git 管理外）。
4. `cargo build --release -p sim-ffi`。sim を変えたら必ず作り直す。スクリプトは `target/release` にある DLL をそのまま入れる。
5. `powershell -ExecutionPolicy Bypass -File tools/ue_build/package_app.ps1` を実行する。ゲームターゲットのビルドもこの中で行う。約 3 分、出力は約 1 GB。

### 確認のコマンド
```powershell
powershell -ExecutionPolicy Bypass -File tools/ue_build/run_m5.ps1          # 実体の exe で 5 周を x1、動画・VRAM・digest
powershell -ExecutionPolicy Bypass -File tools/ue_build/run_m5.ps1 -Stub -NoSeed -Tag m5_stub -VideoSec 0 -Script "waitplay:15;shot:m5_stub;quit"
python -I tools/ue_build/ref_digest.py --setup app --mode frames --ticks 54000 --seed 1812594824
```

### 結果（パッケージ版、seed 1812594824、5 周、x1、1920×1080）
| 項目 | 値 | 判定 |
|------|----|------|
| パッケージ | BuildCookRun 成功（終了コード 0、クックのエラー 0、警告 3 は cvar の優先度だけ）。約 1,006 MB | 合格 |
| 起動ですぐ中継 | 起動用の `RaceSpectator.exe` を seed 指定なしで起動すると、既定の seed で 5 周の中継が始まる（コース、リグ 17 基、NaN 0） | 合格 |
| 最初から最後までの動画 | `target/app1/m5_video.mp4`（440 s、48 MB）。レース 425 s を再生し、先読みの待ち 0、終了コード 0 | 合格 |
| フレーム時間 | p50 7.98 ms、p95 11.29 ms、最大 25.5 ms（録画中） | 合格（≤ 16.6 ms） |
| VRAM ピーク（nvidia-smi、GPU 全体） | 5,214 MiB（起動前 1,940 MiB） | 合格（≤ 7.0 GB） |
| 決定性 | 全 54,001 フレームのハッシュ `0xfdb3f78d57749a15` ＝ ctypes 参照、NaN 0 | 合格 |
| ディレクター（M4 と同じ数値） | カット 60、3 秒未満 0、抜きイベント ±2 秒 6/6、交代 5/6 | 合格 |
| エディタでの実行（設定変更後） | `run_m4.ps1` の短い実行で終了コード 0、コースを読み込み、カットあり | 合格 |
| 周回数の引数 | `-SimAppLaps=13` で記録の容量が 111,601 フレーム（1,860 s）、`-SimAppLaps=0` は警告を出して 1 に制限。最後まで見たのは 5 周だけ | 合格 |

### 監査の判断台帳
| 指摘 | 採否 | 対応 |
|------|------|------|
| F1（C1）: `-SimAppLaps=13` は記録の上限 900 s を超え、チェッカーも結果も出ずに黙って終わる | 採用 | 周回数から記録の容量を決め、1〜50 に制限して警告ログを出す |
| F2（C5）: 手順の前提が不足（Blender の GLB → import_vehicle → build_scene の順） | 採用 | 上の手順と `package_app.ps1` の冒頭に書いた。L_Spike がなければ先に止める |
| F3（C7）: 失敗の理由がログにしか出ない | 採用 | 無人実行でなければダイアログを出す |
| 注記: DLL が古くても気づかない、`ue/SimAssets` があるとエディタ実行でも優先される、cvar 警告 3 件 | 修正せず（具体的な失敗例なし） | 手順に「sim を変えたら DLL を作り直す」と書いた。他は記録のみ |

### 未検証・既知の制約
- 失敗時のダイアログの表示（無人実行の経路だけ確認）。
- パッケージのフォルダを別の場所へ移して動かすこと（コード上のパスは相対で、自己完結している）。
- 新しく clone したところからの手順 1〜3 の通し実行（各段は Phase 0.5 と M1〜M4 で実行済み）。
- 起動用 exe をダブルクリックしたときの既定の画面モード（検証は `-windowed` 1920×1080）。
- 13 周以上を最後まで通すこと（容量の計算だけ確認）。記録はフレームあたり 9,520 B なので、50 周を最後まで記録すると約 3.6 GB のメモリを使う。
- 監査後の修正（F1・F3）を入れた再パッケージ版で、5 周の通し実行はしていない。5 周では記録の容量が修正前と同じ 54,001 フレームになるので、通しの結果は変わらない。
- Shipping 構成（今回は Development。`SIMAPP` ログの判定に Development を使う）。
- M4 の完全なログと動画（`m4_run.log`、`m4_video.mp4`）は、M5 中に設定変更後の確認で `run_m4.ps1` を短く実行したとき上書きされた。M4 の数値は上の M4 節に記録済み。M5 のパッケージ版で、同じ digest とディレクターの数値が再現した。

### 観戦用の版（2026-12-08、ユーザー依頼「実行ファイルクリックで起動して見られるように」）
- `package_app.ps1 -Config Shipping -Shortcut` で観戦用の版を作り、`dist/RaceSpectator/` に置く（git 管理外、`cargo clean` でも消えない）。デスクトップに「Race Spectator」のショートカットを作り、`README.txt` に操作説明を入れる。検証用の版は従来どおり Development（`target/app1/package_Development`、`run_m5.ps1` が読む）。
- Shipping にした理由: Development の版では Unreal Trace の制御用ポート（TCP 1985）が開き、初回起動で Windows ファイアウォールの許可ダイアログが出た。これはコンパイル時の設定で、起動引数では止められない。Shipping 版では待ち受けのポートが TCP・UDP とも 0 で、ダイアログも出ないことを確認した。
- 既定の seed を 1 から 1812594824 に変えた（seed 1 は 5 周で抜きが 1 回、1812594824 は 6 回）。
- ショートカットから起動すると、全画面で seed 1812594824、5 周の中継が始まる。Shipping でもウィンドウ表示・全画面とも、ゲーム内スクリーンショットは Development と同じ絵になる。
- 白飛びについて: これまでの動画やデスクトップ取り込み（ffmpeg ddagrab）で白く飛んで見えたのは取り込み側の問題。同じ全画面の実行で、ゲーム内のスクリーンショットは正常で、取り込みは HUD まで含めて全体が白っぽい（HDR のデスクトップを SDR に変換するときのずれと推定。未確定）。M1・M4・M5 の動画の色は実際の表示より明るい。
- 未検証: Shipping 版のフレーム時間（ログがないため。Development 版で p95 11.3 ms）。Shipping 版で 5 周を最後まで見ること。

## スタートと事故の修正（2026-12-09、ユーザー依頼）

依頼: 操作説明はボタンで出す／全車一斉にスタート（1 台ずつではない）／クラッシュした車の後ろで全員が並んで待たない／スタートで斜めにならない／止まった状態から、現実の車間のグリッドでスタート。

### 採用した設計（`Pb2Config::app` で有効、各スイッチの既定はオフでオフはビット一致）
- `real_grid`: 1 ポジション 8 m の実グリッド（sim-race）。
- `start_lanes`（S10b、Opus 承認）: 2 列のスタートレーンが走行ラインに沿って動く（ペア中心＝ライン、端では内側に寄せる。レーン＝中心＋各車の横位置）。合流は 40 m/s 以上、または 400 m 以上かつ 30 m/s 以上で、横に車がいないときだけ始める（上限なし）。1 周目の終わりまで合流できない車はその横位置のまま通常走行へ引き継ぐ。後続の車は前を横切る車に v ≥ 30 で 1000 m まで譲る。
- `incident_flags`（修正 I）: スピンして REJOIN 中の車を、他の車の `track_hazards` に事故として渡す（本人の項目はレースコントロールのまま）。
- sim-ffi に `SIM_PRESET_APP = 2`（`Pb2Config::app`、構造体は不変）。UE の既定プリセットをこれに変更。HUD に HELP ボタン（H キー）を追加し、操作説明は押したときだけ出す。

### 結果（app 設定、seed 1812594824〜28、5 周）
| 行 | 基準 | 結果 | 判定 |
|----|------|------|------|
| P1 一斉発進 | 発進のばらつき ≤ 1.0 s、t+3 の速度 ≥ 4 m/s | 0.17 s、12.9〜13.0 m/s | 合格 |
| P2 止まらない | t+3〜20 の最低速度 ≥ 12 m/s | 12.9〜13.0 | 合格 |
| P3 詰まり | 他車に縛られた減速 ≤ 8 m/s | 17.6〜21.2（後方車がターン1入口で約 35→15 m/s） | **不合格（ユーザーが受け入れ、2026-12-09）** |
| P4 レーン | 計画レーンからのずれ ≤ 2.0 m、隣との隙間 ≥ 0.5 m | 0.84〜1.14 m、1.09〜1.42 m | 合格（基準はユーザー確認済み） |
| P4b 合流 | 強制合流 0、横に車がいる状態での開始 0、合流 ≥ 30 m/s、引き継ぎ ≤ 2/seed | 0、0、30.0、0 | 合格（t+25 s の完了期限はユーザーが削除） |
| P5 最初の 30 s | 接触 ≤ 5（seed あたり ≤ 2）、復帰 0 | 0/0/1/0/0、0 | 合格 |
| P6 1 周目の順位変動 | 平均 ≤ 3.0 | 0.75〜2.00（ポールは P1〜P2） | 合格 |
| P8 ターン1の 2 列 | 報告のみ | 8〜11 組 | — |
| 1 周目の残りの接触 | 報告のみ | 3〜28 / seed | 別タスク（ユーザー決定） |

- P3 の原因: 外側のレーンがコース端に押し付けられる区間（ペア中心のクランプの角）で列の先頭が減速し、列全体が詰まる。S10e（滑らかなクランプ）では列先頭は直ったが、端に寄ったレーンで車が目標速度より下の層でブレーキを踏む別の原因が見つかった（未特定）。
- 修正 I: app 設定の 5 seed では事故 6 回、後続車の停止 0.0 s（比較用のフラグなしも 0.0 s）、事故車との接触 0。以前の設定での唯一の再現（seed 24、車 3）は停止時間 3.0→2.4 s で **I1 不合格**、I4 は未計測。ユーザーが不合格のまま記録し後続タスクに回すと決定（2026-12-09）。

### 不採用の設計（事前登録の確認で不合格）
レーン保持（定数 t）、S2 ラッチ、ローリングスタート（ユーザーが却下）、S5〜S9、S10（距離トリガーで遅い合流）、S10a（距離トリガーなし：レーンが長く残り P4・P5 不合格）、S10d（全体の平滑化：P2 不合格）、S10e（滑らかなクランプ：単体テスト 1.58× > 1.5×、P4・P6 不合格）。

### Opus 監査（APPROVED WITH NOTES）
| 指摘 | 採否 | 対応 |
|------|------|------|
| F1: 1 周の 3/4 近く合流できない車で、先読み点の横目標が 0 に飛ぶ | 採用 | `LanePath::x` の巻き戻しの閾値を 0.75→0.9 周（seed 24 の結果は不変） |
| N1: 周回処理を独自に書いている、S/F が s=0 前提 | 不採用（現在のコースは start_finish 0） | 記録のみ |
| N2: 2000 m 未満のコースで譲りが止まらない | 不採用（現在のコースでは起きない） | 記録のみ |
| N3: 合流前のレーンは回避の横移動を抑える | 不採用（承認済み設計、接触 0） | 後続の密集タスクのリスクとして記録 |
| N4: 窓の終端で傾きに段差 | 不採用（小さい） | 記録のみ |
| Q2: 修正 I を「未実施」として閉じるのは不可 | 採用 | I1 不合格として記録し、ユーザーが受け入れ |

### 検証
- `cargo test --release`: 全件合格（sim-driver 446、sim-ffi 14＋ヘッダ、sim-session 7 ほか）。
- 評価ツール（診断用、`crates/sim-session/examples/`）（監査 2026-12-21 注記: `start_eval` は `examples/archive/` に移り、2026-12-13 の `41db172c` 以降ビルドできない。当時の版は `git show 41db172c^:crates/sim-session/examples/start_eval.rs`）: `start_eval`（P1〜P8）、`p3_diag`（詰まりの原因）、`incident_eval`（事故の行）、`lane_dbg`・`lane_s0`。

## 周回数・見た目・ディレクター v1・1 周目の密集（2026-12-09、ユーザー依頼「1〜4」）

### 1. 周回数（1535f293、合格）
- グリッドはスタートラインの後ろ（N4）にあるので、スタート直後の通過を周回に数えないようにした（`GRID_LINE_CROSSINGS = 1`）。
  - sim: `race_config` の total_laps に 1 を足す。
  - UE: `RacingLaps()` で終了判定とタワーの LAP を揃えた。
- 回帰テスト `launch_crossing_is_not_a_racing_lap` を追加した。修正を外すと失敗し、修正後は合格する。
- Shipping の `-SimAppLaps=1` で、6 秒の時点が LAP 1/1 でチェッカーなしになることを確認した。

### 2. 1 周目の密集（不合格のまま記録。ユーザーの判断待ち）
- **Y1**（スタートの譲りを、横から近づく車に限る）: seed 24〜28。
  - A3: 譲りの発火は基準値の 23〜36 %、上限を下回った tick は 35〜49 %。
  - A2: P3 の減速は 19.6〜22.3 で、変わらない。
  - 悪化: P4（seed 27・28）と P5（seed 28）。
  - 1 回目の不合格。
- **確認 D**: 43.9 %（基準 70 %）で、2 回目の不合格。ただし標本が Y1 オンの残りに偏っていた（Opus の指定ミス）。
- **Opus の全体見直し**（読み取りのみの確認 E・F、`diag_lap1_p3`・`diag_lap1_p3grid`）:
  - 相手がレーン保持中の譲りのうち 90 % は、横に近づいていない相手への譲りだった。
  - P3 の悪化分（+12〜14 m/s）は、次の 2 つが重なったもの:
    - 端で止める処理の角が作る、s≈275 の直線上の 19〜20 m/s の上限
    - 平行なレーンへの譲り
  - スタートレーンを使わない場合、P3 は 4.8〜8.4 で合格する。ただし P2 が不合格になる。
  - 片方だけ直しても P3 は下がらない。
- **結論**: 項目 2 はここで止める。P3 はユーザー決定（2026-12-09）で不合格のまま受け入れた。Y1 は不採用で既定オフ（43a5804a、Opus 監査 C1〜C4 合格）。改善するには、スタートレーンの形を全体として作り直す必要がある。
- 1 周目の接触の約半分は、ヘアピンの部分重なり（BP1 の領域）による。

### 3. 見た目（850c208e）
- 追加したもの:
  - 24 色の塗装（`M_Body`・`M_GridAccent` の MID）
  - タワーの色見本
  - 曲率 1/300 以上のコーナーの赤白の縁石
  - 白線
  - 防護壁の上の広告板
- Shipping の画面 `build/startfix-20261209/shots2/` で確認した。
- 白飛び（露出）は未対応。

### 4. ディレクター v1（080b340f）
- 契約と結果は [director-v1.md](director-v1.md)。
- 3 回目で、A5 の「v0 − 0.02 以上」を除く全行が合格した。
  - air_leader 0.147
  - air_battle 0.840
  - 映した車 22 台
  - 平均ショット 5.59 s
  - ダイジェストは v0 と一致
- A5 の v0 比較の条項は A6 と両立しない（v0 の air_battle が 0.997 のため）。ユーザー承認（2026-12-09）で削除し、全行合格。
