# PLAN.md — Development Roadmap

> **再開するときは先に [`HANDOFF.md`](HANDOFF.md) を読むこと。** 現在地・実装済み API・環境・手順が 1 本にまとまっている。


Last updated: 2026-12-08
Current Phase: **APP1 — UE5 リアルタイム観戦アプリ（見られる最初の版）**（下の節。Phase 5 の追い抜きの細部はユーザー決定 2026-12-08 で保留、TODO「後で」）

---

## Phase APP1 — UE5 リアルタイム観戦アプリ（Opus 設計契約 2026-12-08）

**判定: APPROVED WITH NOTES**。注記: ADR-0007 の「ゲームスレッド専用」を「1 本の専有スレッド専用」に改める追記を本契約で承認する（M1 で DECISIONS.md に追記）。ADR-0003/0004/0006 は変えない。
Phase 8（中継カメラと計時表示）・Phase 9（自動ディレクター）・Phase 10（見た目）の「最初に見られる部分」を前倒しして 1 本にしたもの。残りは各 Phase に残す。

### ユーザー決定（2026-12-08、再検討しない）
- 形は **PC アプリでリアルタイム**。UE5 の実行ファイルを起動すると、その場でレースを計算して中継風に映す（事前レンダリングの動画・ブラウザではない）。
- 最初の画面は **自動 TV 中継が既定、いつでも車とカメラを手動で選べる**（両方）。
- 最初の版は **短いレース**（既定 5 周、約 10 分以内）。早送り・巻き戻し・「次の抜きへ」で見どころを見る。
- レース挙動は `Pb2Config::pb2_current`（AO1・AA2・MM1・MJ1 ほか）＋追従ギャップ補正（`FOLLOW_GAP_DR` と `FOLLOW_GAP_GEOM` の両方オン）。

### 1. アーキテクチャ
1. **リンク**: `sim-ffi` は既存の cdylib（`sim_ffi.dll` と `sim_ffi.dll.lib`）のまま。静的リンクしない（CRT・アロケータの二重化を避ける）。UE 側は C++ ランタイムモジュール `ue/Source/RaceSpectator/` を 1 つ。`Build.cs` がヘッダ `crates/sim-ffi/include/sim_ffi.h`、インポートライブラリ、`RuntimeDependencies`（DLL を Binaries/Win64 へ複写）を設定。Blueprint とエディタ GUI 作業はなし（ADR-0004）。
2. **時間の持ち主は sim**: 物理 240 Hz（`PHYSICS_DT`）、ドライバー 60 Hz（`SIM_DT`）の固定ステップ。UE 側の**専用ワーカースレッド**（FRunnable）が `SimRace` ハンドルを生成から破棄まで 1 本で専有し、最高速で先行計算する。他スレッドから FFI を呼ばない。
3. **先読み記録**: ワーカーは 60 Hz ごとに 1 フレーム（ボディ姿勢 24、ホイール姿勢 96、`car_status` 24、`classification`、sim tick）を追記する。追記専用、確保後のチャンクは動かさない。公開済みフレーム数を atomic（release/acquire）で知らせ、ゲームスレッドはそれより前だけ読む。抜きイベントは mutex 付きリスト。メモリは 15 分のレースで 1 GB 以下。記録形式の細部は Sonnet が決める。
4. **再生**: 描画側の再生時刻は sim と独立。一時停止・速度・シーク・巻き戻しは記録の読み出し位置を動かすだけ。**sim へは書き戻さず、巻き戻しのための再計算もしない**。再生時刻は計算済みの端（LIVE）を越えない。追いつかなければ待ち表示。開始は 10 秒先読みしてから。
5. **補間**: 60 Hz フレーム間で位置は線形、回転は slerp。ホイールの回転角は 60 Hz で折り返すので、M1 では車速から積分した見た目でよい（忠実度は Phase 10）。
6. **座標変換**: UE 側 C++ の 1 関数に集める。`build_scene.py` の変換（(x, z, y)×100 cm）と `bake_sim_ffi.py` の四元数変換に一致させる。`sim-ffi` はエンジン非依存のまま。
7. **決定性の証拠**: 記録したボディ姿勢のバイト列の FNV-1a 64 を、UE アプリと、同じ DLL を ctypes で呼ぶ参照スクリプトで一致させる（同じ設定・seed・tick 数）。
8. **sim-ffi に足すもの（M2、ABI 版を上げ cbindgen ヘッダを再生成、差分ゼロのテスト）**: `sim_race_create_with_setup(..., const SimRaceSetup*, SimRace**)`（repr(C) POD: `preset`（0 既定 / 1 `pb2_current`）、`mixed`、`follow_gap_dr`、`follow_gap_geom`、`seed`、`arm`、`total_laps`）と `sim_race_passes(SimPassEvent* out, cap, written)`（`{tick u64, car u32, opponent i32(-1 = なし)}`、`RaceSession::passes()` を読むだけ）。既存の `sim_race_create` は挙動不変で残す。
9. **不変条件**: CLAUDE.md §5 の 1〜8。`crates/sim-vehicle/**`・`crates/sim-driver/**` は触れない。ディレクター・カメラ・UI は UE 側だけ。`view-engineering` はデバッグ用の計器のまま（ADR-0003）。
10. **既知の事実**: `sim-session::race_rules()` は `total_laps: 1_000_000`（レースが終わらない）。短いレースのチェッカーは M2 の `total_laps` か、記録から描画側で決める。追従ギャップ補正は今は試験の環境変数から `World::set_follow_gap_fix` を呼ぶだけで、セッション設定の口がない（M2 で足す）。

### 2. 兄弟セッションの demo（commit 023a816c、ブランチ `claude/charming-ardinghelli-81ada8`）
TODO の「追い抜きの瞬間を demo で見せる」はこの commit で実装済み（`Pb2Config` と `RaceSession::new_with_config`、`RaceSession::passes()`、sim-wasm の `with_preset`、Web の「次の抜きへ」。cargo test 955 合格、既定の digest 不変）。**M2 の最初に作業ブランチへ merge** し、`Pb2Config` を UE と Web 共通の**唯一のレース設定の入口**、`passes()` を**唯一の抜きイベント源**にする。`Pb2Config` に `follow_gap_dr`・`follow_gap_geom`（既定値でないときだけ `set_follow_gap_fix` を他の setter と同じ順序規則で呼ぶ）と `total_laps` を足す。

### 3. マイルストーン（証拠は `docs/app1-results.md`、キャプチャは `target/app1/`、コミットしない）
| ID | 内容 | Sonnet | Opus 監査 |
|----|------|--------|-----------|
| G0 | ツールチェーンゲート: UE 5.8 C++ モジュールを VS2026/MSVC でコマンドラインからビルド、`sim_ffi.dll` をリンク、`-game` で 24 台を 20 秒進めて読む（TODO 先頭） | medium | なし |
| M1 | リアルタイム駆動: ワーカースレッド＋先読み記録＋補間再生で `L_Spike` の 24 台を動かす。固定の長玉カメラ 1 台 | high | **要**（並行処理・ADR-0007 追記） |
| M2 | レース設定と抜きイベント: 023a816c を merge、§1-8・§2 を実装 | medium | **要**（公開 FFI・設定経路） |
| M3 | 計時タワーと再生操作（Slate、C++ のみ） | medium | なし |
| M4 | カメラ 3 種とディレクター v0、手動上書き | medium | なし |
| M5 | 見られるアプリ版（BuildCookRun で Win64 パッケージ） | medium | **要**（重要リリース） |

受け入れ条件:
- **M1**: `-game` で 3 分、NaN 0・クラッシュ 0・終了コード 0。決定性ハッシュが参照と一致。1080p で描画フレーム時間 p95 ≤ 16.6 ms（`stat unit` ログ）、VRAM ピーク ≤ 7.0 GB。sim の実時間倍率を記録（ゲートではない）。スクリーンショット 2 枚と 30 秒の動画。Phase 0.5 で未判定の M5（動きの破綻・ゴースト）をこの動画で判定。座標変換の 3 サンプルが Python の変換と一致。
- **M2**: `cargo test --release` 全件合格。既定経路の `pb2_session_equivalence` のハッシュ不変。`sim_race_create` 旧経路がビット一致。`sim_race_passes` がセッションの `passes()` と同じ行（レース 12）。アプリ用プリセット（`pb2_current`＋補正両方オン、5 周）を seed 3 つで完走、NaN 0・panic 0。抜き・接触・コース外・ピット回数を補正オフと比べて報告（ゲートではない）。
- **M3**: 計時タワー（順位・車番・先頭差・前車差・PIT/DNF・周回。順位は記録した `classification` を表示するだけ）。再生バー（一時停止、×0.5/1/2/4/8、−10 s、−60 s、シーク、LIVE、次の抜きへ＝抜きの 4 秒前へ飛び抜いた車を追う）。キーボードでも操作。先頭が `total_laps` に達したら最終結果を表示。各操作のスクリーンショット、巻き戻し後に同じ時刻の姿勢がバイト一致。
- **M4**: カメラはコース脇の長玉（`assets/tracks/aoyama_ring.cameras.json` に s・t・高さ・焦点距離、スクリプトで生成してコミット）、チェイス、オンボード。ディレクターは規則で動く（優先: 抜きイベントの直前 > 前車差 1.0 秒未満のバトル > 先頭。1 ショット 3〜12 秒）。手動上書き（タワーの車をクリック／数字キーで車、C でカメラ、A で自動へ戻る）。5 周通しのログで 3 秒未満のカット 0、抜きイベントの 80 % 以上で前後 2 秒以内に当事者のどちらかが画面に入る。動画 1 本。
- **M5**: exe 起動ですぐ 5 周の中継が始まる（seed・周回数は引数でも指定可）。パッケージ版で最初から最後まで見られる動画、p95 ≤ 16.6 ms、VRAM ≤ 7 GB、ハッシュが参照と一致、エディタ GUI なしの再ビルド手順を文書化。

**最初の版に入れないもの**（Phase 10 以降）: 車とコースの見た目の作り込み（材質 > 照明 > メッシュ密度、R9）、コース脇の小物、時間帯、音、天候、損傷、ViewerInterestScore のディレクター v1、ヘリカメラ、リプレイ演出、ホイールの忠実度、メニュー画面、追い抜きの細部（保留中）。

### 4. 好みの既定値（ユーザーが変えない限りこれで進める）
画面表示の言語は中継グラフィックが英語・操作ヘルプが日本語。既定の周回数は 5。起動時はメニューなしで中継を始める。

### 5. G0 不合格時
(a) UBT のコマンドライン引数でコンパイラを固定（`-Compiler=` / `-CompilerVersion=` で 14.44・14.51）。Sonnet が試してよい。永続する設定ファイルは書かない。(b) なお通らなければ UBT のエラー全文を添えて Opus が原因を判定。(c) 追加のツールのインストールが要るなら**ユーザー承認**。(d) オフライン焼き込み経路（ADR-0007 §4）は「リアルタイムのアプリ」の要件を満たさないので、採るなら要件変更として**ユーザー判断**。

---

## 旧ヘッダ（2026-10-02 時点）

Phase 4 完了（ACCEPTED WITH NOTE, ACCEPTED_BY_TEST, ADR-0008）。TASK-4-9統合受け入れは判定1/2/3(補正: centre gap)/5/6 PASS。判定4 R1 は NO_EXPOSURE（自然レースで旗が出ない。周回遅れなし）で、周回遅れが発生するようになったら Stage C を再実行する（docs/phase-4-task-4-9-results.md）。詳細な現在状態はHANDOFF.md。
（Phase 0〜3 完了。Phase 3 Exit Criteria = UE5 実現可能性検証は TASK-3-11 で
確定——推奨「UE5 続行」。詳細は `HANDOFF.md` 参照）

---

## Phase 構成の変更点と理由

初期指示の Phase 0〜12 に対し、Audit 結果を踏まえて以下を変更した。

| 変更 | 理由 |
|------|------|
| **Phase 0.5「Renderer Spike」を新設** | プロジェクトが Greenfield かつエンジン未選定。実測なしでエンジンを選ぶのは最大の不可逆リスク（ADR-0002） |
| **Phase 1 を 1A（Track）/ 1B（Vehicle Physics）に分割** | Track Coordinate System が他の全システムの前提。ここを固めずに物理へ進むと全体が壊れる |
| **Phase 8（Broadcast Camera）の一部を Phase 3 へ前倒し** | Phase 2〜5 の AI 挙動を人間が評価するには「見て分かる」カメラが必要。ただし最小限に留める |
| **Engineering View を Phase 1A に前倒し** | AI 挙動・物理の検証手段が無ければ Phase 2 以降を検収できない（ADR-0003） |
| Phase 10（Visual Fidelity Pass）を継続的作業に変更 | エンジン選定後は継続的に磨く性質のもので、単一フェーズに閉じない |

---

## Phase 0 — Discovery / Audit / Architecture

**Goal**: 実装を開始できる状態を作る。

- [x] リポジトリ監査（結果: 空。既存コードなし）
- [x] 実行環境実測（RTX 4060 Ti 8GB / Ryzen 7 5700X / 32GB）
- [x] Performance Budget 確定
- [x] Target Architecture 設計
- [x] PROJECT.md / ARCHITECTURE.md / PLAN.md / TODO.md / DECISIONS.md / TESTING.md 起草
- [x] **ADR-0001（言語=Rust）/ ADR-0004（エンジン=UE5）の人間承認**（2026-09-06 取得）
- [x] Rust toolchain 確認（rustc 1.95.0 導入済み）

**Exit Criteria**: 達成。Phase 1A へ移行。

---

## Phase 0.5 — UE5 Feasibility Spike（Phase 1〜2 と並行）

エンジンは ADR-0004 により **Unreal Engine 5 に確定**。本フェーズは *比較* ではなく
**採用済みエンジンの実現可能性検証**である。

**Goal**: UE5 の 2 つの残存リスクを、深くコミットする前に実測で潰す。

| リスク | 検証項目 | 合格基準 |
|--------|---------|---------|
| **8GB VRAM で目標画質に届くか** | M1 画質 / M2 反射 / M3 GPU time / M4 VRAM / M5 モーション / M6 物理カメラ | GPU <= 14.0 ms, VRAM <= 7.0 GB @1080p DLSS Quality, 車両 24 台 |
| **Code-First 運用が実務で回るか** | **M7**: 「車両 1 台を配置しマテリアルを設定しライティングを組む」を **Python スクリプトのみ**で実行 | 人間のエディタ GUI 作業ゼロで完了する |
| FFI が繋がるか | M8: `sim-ffi` 経由で Rust core から Transform を受け取り描画 | 動作すること |

| **自作アセットのパイプラインが回るか** | **M9**: `spec.json` -> Blender Python -> glTF -> UE5 インポート -> マテリアル適用 を**全自動**で通す | 人間の GUI 作業ゼロで車両 1 台が UE5 に立つ（ADR-0006） |

**Scope**: UE5 導入（**5.8 導入済み**）、Blender（**5.2.1 LTS 導入済み・headless 動作確認済み。ADR-0006 追記の起動方法を厳守**）、`Config/DefaultEngine.ini` によるレンダラ設定、
`tools/ue_python/` および `tools/blender/` のスクリプト群、
最小シーン（直線 + 1 コーナー、車両 24 台、動的太陽、放送カメラ 1 台）

**Out of Scope**: 製品用アセットの作り込み、ゲームプレイ実装、Unity との比較。

**Exit Criteria**: M1〜M8 の実測結果が記録され、合格基準を満たす。
**Deadline**: **Phase 3 完了時まで**。ここで不合格の場合は ADR-0004 の Fallback
（Unity 6 HDRP へ退避。Simulation Core は無傷）を発動するか人間に判断を仰ぐ。

---

## Phase 1A — Track Foundation

**Goal**: トラック座標系と幾何が、以降の全システムの信頼できる基盤になる。

**Components**: `sim-math`, `sim-track`, `view-engineering`(最小)
**Deliverables**:
- 弧長パラメータ化スプライン、`TrackFrame` テーブル
- `world_to_track` / `track_to_world` の相互変換
- サーフェス種別、コース幅、標高、バンク、カンバー
- テスト用トラック 1 本（実在サーキットを模さないオリジナル：直線 + 高速コーナー + 低速ヘアピン + 複合 + 高低差）
- Engineering View: トラック描画 + centerline + corridor 境界

**Acceptance**: TESTING.md T-TRK-01〜06 全通過。
**Out of Scope**: 車両、AI、縁石メッシュ、ピットレーン（データ構造の予約のみ）。

---

## Phase 1B — Vehicle Physics

**Goal**: 1 台の車が、人間の入力に対して物理的に妥当に振る舞う。

**Components**: `sim-vehicle`
**Deliverables**: 剛体 + サスペンション + Pacejka タイヤ + パワートレイン + 空力 + ブレーキ
**Acceptance**:
- 加速でスクワット、制動でダイブ、旋回でロールが**創発**する（直接代入していない）
- 定常円旋回でアンダー/オーバーが荷重とスリップから出る
- 60 分連続実行で NaN / 発散なし
- TESTING.md T-VEH-01〜10 全通過
**Out of Scope**: タイヤ摩耗・温度、燃料消費、ダメージ、車車間衝突。

---

## Phase 2 — Racing Line + Single Driver AI

**Goal**: 1 台の AI が、人間らしく 1 周を走りきる。

**Components**: `sim-line`, `sim-driver`
**Deliverables**: Corridor / Trajectory / SpeedProfile（前進・後退パス）、Perception、Decision(FreeAir のみ)、
Planner、Pure Pursuit + 縦方向制御、Driver Model 能力値の作用
**Acceptance**:
- コース逸脱なしで 20 周完走
- ステア角の 1 次・2 次差分が閾値内（振動なし）
- 能力値の異なる 3 名でラップタイムに**創発的な**差が出る（定数で差をつけていない）
- 同一 Seed で完全再現
- TESTING.md T-AI-01〜08 全通過
**Out of Scope**: 他車、追い抜き、ピット、天候。

---

## Phase 3 — Multiple Cars + Basic Race System

**Goal**: 20 台以上が同時に走り、レースとして成立する。

**Components**: `sim-race`, `sim-core`
**Deliverables**: グリッド、スタート、ラップカウント、セクター計測、順位、Gap/Interval、
Classification、フィニッシュ、車車間衝突（基本）、最小 Following（前車追従・
追突回避の最小形。横方向のライン変更・追い抜き・ディフェンスは含まない／TASK-3-8。
Architect 裁定 2026-09-19「Phase 3 のスコープ裁定」4 により Phase 4 から前倒し）、
簡易 Broadcast Camera（Trackside + Chase）
**Acceptance**:
- 24 台 60 分レースが破綻なく完走（追突が発生しないことを含む）
- 順位・Gap が常に整合
- Simulation 予算 4.0 ms 以内
- TESTING.md T-RACE-01〜10 全通過
**Exit Criteria**: **ここで Phase 0.5 の UE5 実現可能性検証を締める。** 不合格なら Fallback を発動。

---

## Phase 4 — Following + Traffic Awareness

**Goal**: 車が「前車を認識して走る」。

**Deliverables**: スリップストリーム、ダーティエア、衝突回避、Blue Flag、
周回遅れ処理
（Following モード・車間維持は TASK-3-8 で Phase 3 へ前倒し済み。Architect 裁定
2026-09-19「Phase 3 のスコープ裁定」4・2026-09-22 TASK-3-7a 承認時に本記述へ反映）
**Acceptance**: 高密度トラフィック下でも不自然な車間の詰まり・離れが起きない。

---

## Phase 5 — Overtaking + Defending + Side-by-side

**Goal**: 攻防が「見ていて面白い」水準になる。**プロジェクト最大の山場。**

**Deliverables**: `Engagement` 多段モデル全フェーズ、Defending、並走、
コーナー進入/脱出バトル、遅めのブレーキング、スイッチバック、譲り、接触からの復帰
**Acceptance**: TESTING.md の Scenario Test 全 8 種で Acceptance Criteria を満たす。

> **ここまでが本プロジェクトの中核。** Phase 1〜5 が安定するまで
> UI / メニュー / 演出 / コンテンツ量産へ工数を使わない。

---

## Phase 6 — Tyres + Fuel + Strategy
compound / 温度 / 摩耗 / デグラデーション、燃料重量と消費、ピットストップ、
StrategyAI（ピットウィンドウ、アンダーカット/オーバーカット）

## Phase 7 — Weather + Dynamic Track
Clear/Cloudy/Rain/HeavyRain/Fog、路面水膜と乾き、ウェットライン、
ラバーイン、マーブル、グリップ変化、アクアプレーニング

## Phase 8 — Broadcast Camera + Timing UI
全カメラリグ、実カメラパラメータ、放送カメラ言語の作り込み、タイミングタワー、
セクターグラフ、ギャップグラフ

## Phase 9 — Automatic TV Director
ViewerInterestScore、ショット選択、カット制約、文脈継続、リプレイ挿入判断

## Phase 10 — Visual Fidelity（継続的作業）
PBR マテリアル、カーペイント/クリアコート、カーボン、ガラス、ホイール、
ライティング、反射、露出/トーンマッピング、LOD、ストリーミング、時間帯変更

## Phase 11 — Audio / Replay / Damage
エンジン音、シフト、タイヤスキール、縁石、接触、風、観客、雨、ピット。
リプレイ再生。ダメージモデル。

## Phase 12 — Performance / Balance / Polish
プロファイリング、予算遵守の確認、AI バランス調整、長時間安定性検証

---

## Risk Register

| # | Risk | 影響 | 対策 |
|---|------|------|------|
| R1 | **8GB VRAM が Photorealism の上限を規定する** | 高 | 予算を PROJECT.md に明記。共有マスターマテリアル + livery マスク方式。1080p/DLSS を主目標に |
| R2 | UE5 がエディタ作業必須で AI 実装が進まない | 高 | ADR-0004 の Code-First 運用制約 6 項目を必須化。Phase 0.5 の M7 で実測。不合格時は Unity 6 へ退避（Core は無傷） |
| R3 | Pacejka + 車輪回転の低速発散 | 高 | relaxation length、低速正則化、サブステップ。T-VEH-06 で常時検証 |
| R4 | Phase 5 の攻防が「それっぽくならない」 | 高 | Engagement を多段化。Scenario Test で客観判定。Engineering View で内部状態を可視化 |
| R5 | Rust ↔ エンジンの FFI が後で繋がらない | 中 | `sim-ffi` を Phase 1B の時点で最小構成で実証する |
| R6 | Simulation Core と Presentation の境界が浸食される | 中 | crate 依存グラフで機械的に禁止。レビューで CRITICAL 判定 |
| R7 | 実装者による無断の設計変更 | 中 | Sonnet Task に Allowed Files / Do Not Change を必ず明記。差分監査 |
| R8 | ドキュメントとコードの乖離 | 中 | Phase 完了時に ARCHITECTURE.md を実装と突き合わせて更新 |
| R9 | **自作アセットの品質上限**（ADR-0006 により購入せず自作）。特にクローズアップでメッシュ品質が律速 | 高 | 実車の工学的数値を `spec.json` に落として Blender Python でパラメトリック生成。Phase 10 の優先順位を マテリアル > ライティング > メッシュ密度 とする。観戦距離のショットを主戦場にする |
| R10 | Engineering View が肥大化して工数を食う | 低 | 装飾的作業を明確に禁止（ADR-0003） |
