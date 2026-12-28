# 第4段：実用ツールと最終確認（進行中）

KJ 2026-12-28 19:09:46 JST 「推奨：第4段へ進む」承認。
19:10台に同じsnapshot worktreeを別Orca sessionも編集開始し、競合を検知して停止。
19:18 KJがDot担当・別session停止を選択し、別sessionの停止と自動再開無効を確認後、
合成済み差分を巻き戻さず引き継いだ。別担当の既存log（stage4-cli-smoke/
stage4-cli-final/stage4-acceptance）を保持して必要な実証だけ追加した。

## 実用機能・改善と根拠

- native snapshot CLI の save / --info / run / verify / verify-file / checkpoints / scenario。
  7製品preset、F/G/W/Rのdrive_reviewモード（既定v2・旧old-）、collision-* 診断
  専用presetは異なる条件を区別。車番号は1始まり、時刻を60Hzのtickへ丸める。
- stage4のlookupは疎anchorを短く再演して抽出する。厳密な独立無中断Aと
  復元Bの比較はverify/verify-file。全比較tickの動的正規byteとケース内exact
  construction binding token、外部観測digestを照合、保存T/end全文を照合。
  失敗時の最初のtick/内部field/車/byteをStage2の診断と同じ形式で返す。
- scenarioはstart（green2秒前〜40秒）、overtake（実PassEvent8秒前〜15秒）、
  pit-entry（実入庫10秒前〜PitControl::Done後5秒）、wall-recovery（実壁拘束を
  伴うコース外rejoin3秒前〜走路内正速度・rejoin終了）を実際の事象で選択。
  既存WIPのpit-end private module参照E0603は公開sim_race::PitStateへ修正。
  事象記録をtarget/snapshots/scenarios.json（同ディレクトリlock+temp+atomic更新）
  と個別JSONへ、保存はrevision/case-seedに置く。架空事象は作らない。
- runのCSVはdrive_reviewと同じ列、絶対tick＋区間elapsed_s/run_stateを追加。
  区間passes/stops/contact_car_ticksは復元開始以後だけ。checkpointsは先頭実周回
  境界/全結果確定/開始、秒間隔を選べ、結果確定より無意味に走り続けない。
- 別exe診断 drive_review / collision_eval の--from/--forは引継ぎ実装を使用。
  strict source fileを要求、native build/実設定/構築/素材同一を要求する一方、
  別exe由来なので診断carry-overとして警告、製品ゲートには使用しない。
- 区間集計のAstra指摘: recovered_stepsの再開時履歴を除いて変化したtickだけ
  count、yawはT時点状態に初期化（中間ヒステリシスの過去状態が不明な場合は
  保守的に0.5radを越えていればリセットまで既存excursionとして扱う）。
  途中周回だった最初のlapの時間は除外、以後停止増分のない完結lapだけ集計。
  無観測lapはNaN。race_total分類/累積racecraftと区間カウンタを明示、green前だけの
  60tick区間はgreen観測0tickと明示する。接触cooldownは保存された現時点のlast
  contactで初期化、再開前のcooldown履歴全体はないため境界近傍エピソード数は概算。
  通常モードの旧指標は保持。監査APPROVED WITH NOTES。
- フォーマット21 snapshot限定ファイルに実行（pre/post SHA mapping保持）。
  最新fmt残差は既存HEADの通常vehicleコード7ファイル、これを今回のscopeで変更しない。
  stage3からの旧265source pinsは246不変・18 rustfmt-only・1 observation read-only
  pit-done helper、対応はstage4-proof-source-mapping.txt。既実証を新ソースで
  走ったことにはしない。全体release / WASM / 最終静的試験は別の結果として記録。

## 実CLIゲート：stage4-current（旧版exact exe 38da6c58…）

19:27:18〜19:42:37、約15分19秒、共有20分上限以内。各コマンドのexit/所要時間・
引数はindex.csvに保持。先行の全12成功コマンドは再走なし。最終wallコマンドは
119.84秒、exit1、明確なnot-found（実壁復帰場面なし、保存なし）。
PowerShellラッパのmixed stdout/bool誤評価で存在しないJSONを読み全gateはexit1。
これは不一致ではなく実在場面不在のエラーを誤集約したもの。wall-result.txtに
正しい個別exitと原因を分離。F5同seedを再走しない。新seed探索なし。
第2段の独立Formula World実壁1817比較点は保持するが、実レースCLI壁復帰は未確認。
このゲートを全項目PASSとは称しない。

| 実用入口 | 証拠 |
|---|---|
| start gt3_5 | green120、T0、40秒指定の保存、--info・1秒run成功、CSV 1464データ行+見出し |
| overtake app5 | 実PassEvent4080、車#18、T3600（480tick=8秒前）、15秒の抽出PASS、30秒verify-fileで全tick一致 |
| pit-entry gt3_8 | 実入庫15527、車#2、T14927（600tick=10秒前）、Done後5秒まで4717tick=78.616667秒、全窓runはT19644まで到達。区間stop増分6、contact_car_ticks0。30秒strict verify-file全tick一致 |
| checkpoints road | 252.59秒、全結果確定36719、8ファイル生成（開始0、239/7511/14445/21115/27390/33746、全結果36719） |
| road 30秒 | T21115→22915、全tick一致 |
| drive_review / collision_eval | 正しいG5C・collision-gt3-v2のstrict sourceから1秒--from/--for実行exit0 |
| wall F5 | 指定seedの実事象なし、artifactなし、実World壁証明は別 |

### 時間比較（3製品プリセット、各30秒、同一file厳密復元）

| プリセット・場面 | T〜T+1800 | 頭からA秒 | ファイル読込・復元・区間走行B秒 | 倍速 |
|---|---:|---:|---:|---:|
| app5追抜き | 3600–5400 | 32.750 | 13.802 | 2.37 |
| gt3_8実ピット入口 | 14927–16727 | 86.465 | 12.849 | 6.73 |
| road中盤周回 | 21115–22915 | 155.406 | 19.322 | 8.04 |

32.750/13.802などは比較計算の時間を除外、Aはbuild+prefix+30秒走行、Bは
build+identity+file読込/新RaceSession復元+30秒走行。保存作成は初回だけ別費用。
旧gt3_5ピットなし5周では該当pit入庫がなく、実pitのあるgt3_8を選んだ。
3窓は各1801比較点・T/end全文一致。旧Stage2/3の全証拠は再走していない。
全く同じファイル出力を作るため、旧exeを
target/snapshot-20261228/runs/stage4-current/snapshot-qualified-38da6c58.exe
に3,534,336byteだけ保全、SHA38da6c5839cd599c59385e5a1697e7b29e597d3febb0c5fcc8fb4dba69488a82。
後段診断差分はcrate manifestに含まれるため最新exeで旧sceneをstrict/carry-overに
読み込ませず旧exeで読める。来歴を付け替えない。

## 最新診断補正の短期回帰

pure interval_tests 2/2、release3例build29.14秒。新strict source
G5C T240、G5C T0、collision-gt3-v2 T240から各1秒実--from/--for exit0。
pre-green log elapsed_ticks60/observed_green_ticks0、postgreen 60/60。
collision列race_total/interval/containedを分離、完結lapなしNaN。以前の同場面
全prefix/全周の再検証を増やさず、新版の診断部分のみ確認。
最新snapshot.exe SHA29641d62f911a422f3e4287ca771360412a08f6686b9c5ef4210caa706e4afae。
Astra主CLI/区間delta監査 APPROVED WITH NOTES。累積状態・境界approxの制約は上記。

## Final release and native/WASM verification

- The deferred normal workspace release suite was run once using `py -I tools/test-fast.py -j 4 --timeout 240`: 19:45:57–20:05:05 JST, 1148.321 s, build 804 s / test 344 s. 94 binaries + doc-tests; 1245 passed, one failed, 154 ignored; exit 1. The existing wall-clock `world_ai` retry ran as part of the runner. Retained `full-release.log` and `full-release-result.txt`; no whole-suite rerun.
- Actual failure: `u11_source::the_driver_does_not_read_the_true_consumable_state` static lexical whitelist did not include the new snapshot-only `perception/checkpoint_schema.rs` declaration field ID 7 for the already-perceived `PerceivedSelf.grip_usage_max` sample. It adds no truth reader / grip-estimate input. The test whitelist is extended for that exact path, exactly one named field and one token; all other forbidden names and exact driver/perception counts remain checked. Runtime source unchanged.
- Independent of the one assertion failure, `sim_ffi/cdylib+rlib` timed out at 240 s, with 27 of 31 tests logged OK, 2 ignored and 2 not completed: `setup_v2_gives_the_races_of_the_menu` (3 classes old/new × 2400 ticks), `setup_v2_small_fields_run_a_lap` (5 grid-size variants, multi-lap). No sim-ffi source changes from HEAD; no qualified success logs located for those two. No extra long rerun under the time/I/O constraint. This does **not** count as an all-release-pass.
- Native/WASM parity PASS, 7/7 exact FNV output rows, default feature/off ordinary execution at seed 6c0a0051, arm 1, tick 0..3600 every 600. Final digest 52551502174e678d. Fresh locked/offline release builds, real Node WebAssembly runtime, same official wasm-bindgen 0.2.128 as Cargo.lock; official Windows binary archive installed only in the task folder. Total 98.147 s. Source `tools/race_digest_wasm.mjs` copied with root/pkg paths only adapted, no published package or WASM API changed. Both digest logs and binary SHA256 in `wasm-tools/parity-result.txt`.
- Earlier approved 7 product digests + 36 focused windows / 46632 representative ticks + 4 independent-process exact 601-point windows remain qualified through format-only and observation/diagnostics-only changes; no long reruns. The actual full-race CLI wall-recovery scene remains unverified because the specified F5 race contained none; Stage2 Formula World witness is distinct proof, not a substitute claim.

### Final verification status (20:11 JST)
- U11 targeted test-only correction: 3/3 PASS (release build 19.03 s, execution 0.04 s), log u11-source-regression.log. The independent Astra 6.2 high final review of the exact test diff and log was APPROVED. Scoped rustfmt then changed whitespace only (non-whitespace characters identical), and scoped check passed; no runtime source changed. Old strict snapshot identity remains tied to the exact executable used for each measurement.
- Latest snapshot-file-tools all-targets check and clippy exit 0 (warnings), git diff --check exit 0, total 16.982 s; final-static-result.txt. Workspace fmt initially found one new U11 wrap (now fixed and separately checked) plus existing formatting in 7 sim-vehicle files / 27 hunks; no unrelated source normalization. Workspace fmt remains not passing. Prior Stage4 source scope formatting passed.
- WASM 7/7 means seven measurement points of the SAME preset/seed/arm, not seven product presets in WASM. The seven product native digests are a separate Stage2 gate. Stage4 focused source and actual evidence Astra review APPROVED WITH NOTES; notes on diagnostic episode approximation, absent F5 scene, previous evidence qualification, release FFI timeouts and preexisting format remain visible.
- Git branch snapshot-20261228 HEAD afd64c66b49236ac3a31d48d79094267e6949639, 104 modified + 100 new path entries (204), all preserved uncommitted. Master/origin master f3a92896b9670e97f51e5ec01f180ce24f95603f; no changes to UE, assets, FFI or WASM public API. No commit, push, merge, desktop, product package publication.
- Cleanup: deleted only the task-created downloaded wasm-bindgen archive (7,802,241 bytes freed), after exact SHA256 match; official URL and hash, extracted executable, runtime evidence and checkpoints kept. Other tasks' files and reusable artifacts untouched. No own test/benchmark process remains.
- Stage4 implementation is ready for KJ's review, **not** unqualified acceptance of all original test gates. Remaining limits are real race CLI wall recovery not observed, two FFI tests not completed because the runner timed out, and 7 preexisting vehicle format files. Broad tests and prior proofs are not rerun. Stop for KJ's instruction on next action.