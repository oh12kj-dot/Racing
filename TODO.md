# TODO.md — 現在実行するタスク

更新: 2026-12-08。まず [HANDOFF](HANDOFF.md) を読む。完了した項目は Git（`git show 7d679ff:TODO.md`）。
現行フェーズは [PLAN.md の APP1](PLAN.md)（UE5 リアルタイム観戦アプリ、Opus 契約 2026-12-08）。順番は G0 → M1 → M2 → M3 → M4 → M5。

# NEXT SONNET TASK — APP1 G0: UE 5.8 C++ モジュールのツールチェーンゲート

**目的**: VS2026 の MSVC で、UE 5.8 の C++ ゲームモジュールをエディタ GUI なしでビルドし、`sim_ffi.dll` をリンクする。`-game` 起動で 24 台のレースをリアルタイムに進め、正しい値が読めることを示す（描画への反映は M1）。推論レベル: Sonnet medium。Opus 監査なし。

**作業前**: `git status` と HEAD を記録する。作業ブランチを切る（例: `claude/app1-g0`、分岐元は今の HEAD）。

**触ってよいファイル**:
- `ue/Source/**`（新規: `RaceSpectator.Target.cs`、`RaceSpectatorEditor.Target.cs`、`RaceSpectator/RaceSpectator.Build.cs`、モジュールの .h/.cpp、`ARaceSpectatorGameMode`）
- `ue/RaceSpectator.uproject`（`Modules` 欄だけ）
- `.gitignore`（`ue/Binaries`・`ue/Intermediate`・`ue/Saved` は登録済み。足りないものがあれば追加）
- `tools/ue_build/**`（新規: `build_app.ps1`、`run_g0.ps1`、`ref_digest.py`）
- `docs/app1-results.md`（新規、G0 の節）
- `TODO.md`、`HANDOFF.md`（状態の更新）

**変えてはいけないもの**:
- `crates/**`（Rust は一切変えない。既存 API だけを使う）。`crates/sim-vehicle/**`・`crates/sim-driver/**` は凍結
- `ue/Content/**`（.uasset を編集しない。GameMode は URL 引数 `?game=` で指定する）
- `tools/ue_python/**`、`view-engineering/**`
- エンジンのインストール先、ユーザー単位や全体の UBT 設定ファイル
- 新しいソフトのインストール

**手順**:
1. `cargo build --release -p sim-ffi` で `target/release/sim_ffi.dll` と `sim_ffi.dll.lib` ができ、`crates/sim-ffi/include/sim_ffi.h` があることを確かめる。`sim_race_create` の `arm` の値と、`sim_race_step` の 1 step が 1/240 秒か 1/60 秒かをソースのドキュメントから確かめて記録する。
2. `Build.cs`: `PublicIncludePaths` に `<repo>/crates/sim-ffi/include`（`ModuleDirectory` からの相対パスで解決）。`PublicAdditionalLibraries` に `sim_ffi.dll.lib`。`PublicDelayLoadDLLs` に `sim_ffi.dll`。`RuntimeDependencies` で `$(BinaryOutputDir)/sim_ffi.dll` へ複写。
3. `ARaceSpectatorGameMode`:
   - BeginPlay: `ProjectDir/../assets/tracks/aoyama_ring.track.json`、`.pit.json`、既存の ctypes スモークテスト（`tools/sim_ffi_smoke`）と同じ車両 spec を読み、`sim_race_create` を呼ぶ（seed と arm はスモークテストと同じ）。
   - Tick: 固定の時間アキュムレータで、実時間 20 秒ぶんを sim に進める（ゲームスレッドでよい。スレッド化は M1）。
   - 進め終えたら 1 行ずつログに出す: `SIMAPP abi=`、`cars=`、`sim_tick=`、`nan=`（全ボディ姿勢の NaN/Inf 数）、`digest=0x...`（全ボディ姿勢 `SimPose` 配列のバイト列の FNV-1a 64）、`step_ms_per_sim_s=`（sim 1 秒あたりの計算時間）、`class=`（`classification` の先頭 5 台）。
   - そのあと `sim_race_destroy`、`RequestExit`。失敗コードなら `sim_last_error` をログに出し 0 以外で終了。
4. `build_app.ps1`: `Engine/Build/BatchFiles/Build.bat RaceSpectatorEditor Win64 Development -Project=<abs>/ue/RaceSpectator.uproject -WaitMutex`。ログは `target/app1/g0_build.log`。コンパイラが選ばれない・失敗するときは `-Compiler=` / `-CompilerVersion=` で 14.44 と 14.51 を順に試す（設定ファイルは書かない）。
5. `run_g0.ps1`: `UnrealEditor.exe <uproject> /Game/Spike/Maps/L_Spike?game=/Script/RaceSpectator.RaceSpectatorGameMode -game -windowed -ResX=1280 -ResY=720 -nosplash -log -abslog=<abs>/target/app1/g0_run.log`。終了コードと `SIMAPP` の行を抜き出す。
6. `ref_digest.py`: 同じ DLL を ctypes で呼び、同じ設定・seed・step 数で同じハッシュを出す。

**受け入れ条件**（すべて）:
- Build.bat の終了コード 0。使われたコンパイラの版をログから記録。
- `-game` 起動の終了コード 0、クラッシュなし、エディタ GUI 操作なし。
- ログに `abi`、`cars=24`、`nan=0` があり、`sim_tick` が 20 秒ぶん。
- `digest` が `ref_digest.py` の出力と一致。
- `step_ms_per_sim_s` を記録（ゲートではない。M1 の先読み設計の入力）。
- `docs/app1-results.md` の G0 節に、コマンド・ログのパス・上の値・未検証の事項を書く。自分が変えたファイルだけ個別に指定してコミット。

**不合格時**: 手順 4 の引数固定まで試しても通らなければ止める。UBT のエラー全文、`vswhere` の出力、試した引数を添えて Opus に判定させる。インストールや要件変更は [PLAN APP1 §5](PLAN.md) のとおりユーザー判断。修正するかどうかをユーザーに聞かない。

## APP1 の残り（[PLAN](PLAN.md) の表と受け入れ条件）

- [ ] M1 リアルタイム駆動（Sonnet high、Opus 監査。ADR-0007 の「1 本の専有スレッド」追記を DECISIONS.md へ）
- [ ] M2 レース設定と抜きイベント（最初に `claude/charming-ardinghelli-81ada8` の 023a816c を merge。Opus 監査）
- [ ] M3 計時タワーと再生操作
- [ ] M4 カメラ 3 種とディレクター v0、手動上書き
- [ ] M5 見られるアプリ版（パッケージ、Opus 監査）

## 追い抜き（保留中。ユーザー決定 2026-12-08: アプリとして見られるまで新しい修正をしない）

- [x] S1 タイヤ、S0 原因、S2 追従、S3 基準ライン、S4 直線全開とピット出口。S3 の行4・5は不合格のまま受け入れ済み。
- [x] 現行攻防の F1・F2・F3・F4・F6・F7 と、仕掛けを阻む条件・中止・復帰を追う診断の実装。F5は実運用分岐の試験を追加。単体の公開 Driver が使う旧分岐の廃止は G で再判断。
- [ ] **P 行 → G2 仕掛け → G1 譲り（ユーザー判断 2026-12-04: S5 より先）**。契約は [overtaking-v3-g2.md](docs/overtaking-v3-g2.md)（改訂4・4b・4c まで）。既定は off。**改訂4の結果（[結果](docs/overtaking-v3-g2-result.md#amendment-4-4b-4c-2026-12-05-hairpin-first-failures-attributable)）**: ヘアピンの接触 22→1、諦め 6→0。G2-1・G2-2・G2-4 は不合格（改訂4で2回目の不合格）。**次（Opus、パッチ前に設計全体を見直す）**: (1) レース12の対の接触18件とコース外19件を `OWN_DIAG` と同じ方法で原因別に分ける。(2) ユーザー判断待ち（下）の結果に従う。G2/G1 判定後に凍結クレートの Opus 監査1回。
- [ ] **ユーザー決定（2026-12-08）**: (1) 追従時の安全上限を先に直し、そのあと OK3（`OWN_PSF_B`）を同じ合格の行で再判定する（上限の修正は済み、OK3 は保留）。(2) コーナー別の抜きの目標（T3 ≥ 10 など）はやめ、レース全体の抜きの数と分布で評価する。(3) 抜きを増やす源は前車のミス（頻度・損失の見直し、乱数は原因に、前車へのマージンなし）。
- [x] **現実的な2台試験（ユーザー指示 2026-12-05、終了 2026-12-08）**: [文書](docs/overtaking-v3-realistic.md) 末尾。追従ギャップ補正（認知遅れ＋曲率・向き、`FOLLOW_GAP_DR/GEOM`）は合格し採用。前車の速さの見積もり修正（OK3）は**ユーザー決定（2026-12-08）で保留**: T3 の勘違いの飛び込みとヘアピンの No-Go 後の側面接触は既知の制約。残: T2 の RROW の Go 数が 0 になる集計の不一致。
- [ ] S5 再調整（G2・G1 の後。P4 は G2 の仕掛けで抜く割合に合わせる）。まず [診断の結果と再実行手順](docs/overtaking-v3-diagnostics.md) に従い、ブレーキ開始前の位置取り・追従の制約を判別する。レース3のコース外を攻撃とS3の有無で比較する。タイヤ・燃料、ミス、外乱、後流、通常制動を測り、実測で外れた量を調整してラインを再生成する。
- [ ] S6 26レース、S1〜S5の監査。予選なし。レースのシードでスタート順を並べ替える。
- [ ] G3 防御 → 最終26レース。

- [ ] **仕掛けの途中止まり（[棚卸し Y・Z・Z2 節と末尾](docs/overtaking-inventory.md)）**: AO1・AA2・MM1・MJ1 は実装済み（既定オフ）。行 1・3 は合格（8 本、0.190）。criterion 2 は原因を特定済み。保持系の 7 案と連続上限は、帰属判定と事前の予測確認で採らない（2026-12-08）。**ユーザー決定（2026-12-08）: criterion 2 は既知の制約として先送りし、現実的な2台試験へ進む。** 残りは判断待ち（下）の 2 件。

- [x] **追い抜きの瞬間を demo で見せる（ユーザー依頼 2026-12-07）**: 別セッション demo-pb2 がブランチ `claude/charming-ardinghelli-81ada8`（commit 023a816c）で実装済み。`Pb2Config` と `RaceSession::new_with_config`、`RaceSession::passes()`、sim-wasm の `with_preset`、Web の「次の抜きへ」。cargo test 955 合格、既定 digest 不変、レース12の抜き 17 行がネイティブ・WASM とも一致。**この作業ブランチへは未 merge。APP1 M2 の最初に merge** し、UE と Web 共通のレース設定・抜きイベントの入口にする。

## ユーザーの判断待ち

- [ ] **プラセボ判定（P4）を報告だけにするか**: 1 tick の揺らしでは分岐が弱く（r1〜r5 は重い接触の数が変わらない）、合否に使えない。
- [ ] **所有オン＋AO1・AA2・MM1・MJ1 をレースの既定にするか**: 8 レースで抜き 126、重い接触 / 仕掛け成立 0.190、区間の順位逆転 12.0 %（VIR 4.9 %）。（APP1 のアプリ用プリセットは `pb2_current`＋追従ギャップ補正を使う。sim 側の既定は変えない）
- [ ] **G2-1（抜く割合の行）を S5 に移すか**（2026-12-05）: 予測を正しくすると、前車が普段どおり制動する2台の試験ではどのコーナーも取れない（ヘアピンでも約3 m足りない）。抜くには前車の制動の余り（P4、S5で実データに合わせる）が要る。推奨: G2 は安全の行（G2-2・G2-3・G2-4）で判定し、抜く割合は S5 で判定。
- [ ] 接触の行に横の接触と押し出しを数えるか（推奨: はい）。
- [ ] 基準 12 で落とした確認を戻すか。demo の 60 s の停止判定。

## 後で

- [ ] **追い抜き拡張フェーズの最初の作業（ユーザー決定 2026-12-08）**: 「抜くと決める前にアウトブレーキしない」修正（ブレーキ点で決定し、Go までは前車と一緒に減速。案 BP1、行は文書末尾）→ 前車の速さの見積もり修正（OK3）を同じ6行で再判定。AF1 の通常追従の枝（T2 接触 26→6、抜き減）も候補。
- [ ] **追い抜きの拡張メモ（ユーザー 2026-12-08）**: 複数コーナーの組み立て（T2 立ち上がり→スリップストリーム・DRS で T3 手前に並ぶ）、車・ドライバーのペース差、ブレーキング勝負も将来実装したい。APP1 でアプリとして見られる状態になってから検討する。
- [ ] APP1 の後: Phase 10 の見た目（材質 > 照明 > メッシュ密度、コース脇の小物、時間帯）、Phase 9 ディレクター v1（ViewerInterestScore）、Phase 11 音・リプレイ演出・損傷、メニュー画面。
- [ ] A3 スタート（`wip/a3-starts`）。実際のリタイア率。
- [ ] Phase 7（天候）: グリップ低下を伴わない剛性低下。
