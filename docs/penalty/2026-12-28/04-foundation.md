# 第4段 非重複基盤（2026-12-28、画面への接続は未完）

21:11 KJが「推奨：重複しない部分を並行実装」と指定したため、依存関係を再確認の上、同じ作業ブランチ `fb690aab` から非重複部分だけを実装。master/origin `a2289e55`。personality-20261227（HEAD 46ca85b6）、F1改修枝、個性/レース構成Orca枝に、新規RacePenaltyTimeline/AbiとSimRecording.h/.cppの差分はなかった。一方personalityのSimWorker/HUD/Startupおよびsim-ffi, sim-sessionに編集があるため、関連箇所は未編集。F1のRaceHudDesk/Startupも未編集。元指示の停止条件を今回非重複に限った承認で解除し、残る共有部は依存解消まで止める。

## 実装基盤

- `RacePenaltyTimeline.h`: 単一writer、可変容量の固定長非移動chunk・二段directory。実際の受領frame tickとABIのobserved/decision tickを双方保持。各frameのcursor（immutable epoch/index, view/penalty数）だけを用いて再生し、未来tickまたは異なるframe cursorのアクセスは拒否。INV件数、警告180tick、加算秒、帯300tick、最終公式結果と再Pendingの状態を疎なimmutable epochに記録。閾値開始/Closed/Complete、同tickの処分、警告3回加算、公式Result status/metadata/行順、未知/不整合を検証。不整合は永続失敗で新frameを公開しない。
- `RacePenaltyAbi.h`: ABI7はlegacy、ABI8は新7symbol全一致のみReady。部分一致や不適合は拒否。現在のprefix FFIを利用し、status counts変化時だけprefix再取得して新suffixを記録。ONの容量をstep前に予約し、拡張失敗は同tick再試行可能。Final行は最初のFinal化・再Final化にのみ取得。C++のバッファとchunkはstep後には新規確保しない（Rust側は後述未解決）。
- `SimRecording.h/.cpp`: OFFでは既存FSimFrameサイズ・固定chunk経路を保持（クラスに少量の管理ポインタ追加のみ）。ONは既存frameとは別のcursor chunkと、拡張frame chunk、timelineを作る。事前Reserve→step→Record→frame公開の契約。writerの公開releaseを最後に行ってreaderの取得acquireがframeとその同tickのcursor/epoch/event値を保証。ONの確保失敗でも既存公開分を移動せず、未公開部分を握ったままリトライできる。失敗判定で通常完了にしないのは次のworker接続で必須。実際のメモリOS制約を超えるほど大きなdirectory上限で、枠上限到達も明示的なcapacity failure。固定長chunkのアドレスを再確保しない。C++ CRT確保の戻値を直接確認する。
- シミュレーションの途中から再開（Rust診断snapshot）と視聴の録画/seekは別。incident ONのRust snapshotは第3段のfail-closed制約を維持しており、今回の録画タイムラインは診断snapshotの対応を意味しない。

## 試験証拠・監査

`tools/check/race_penalty_timeline_test.cpp` は実際の基盤headerをMSVC C++17でstandalone compile。テスト用TEMP/TMPは既存worktreeの`target/penalty-20261228/stage4-pure`に限定。初期テスト、監査指摘修正後テスト、Stage3実CSVを加えた最終テストは成功。時系列・seek・時刻境界・公開前不可視、公式同tick/Pending化/旧Final、未確認未来tick拒否、警告3回・帯、capacityの注入失敗から再試行、readerを動かしたまま4slot chunkを2000追加し（1024件で追加page）旧アドレスと値不変、ABI7/8/部分symbol/受領suffixのmock。Stage3 GT3 seed42の実CSV80 views・警告3件・確定接触8件を新レースなしで7320frameに再生して全一致、各警告は決定前frameで消え、実取得のframeで表示、規定tickで消える。`fixture.log`に最終出力。独立再監査 APPROVED WITH NOTES（非重複基盤として承認、接続・実製品Stage4未完）。

## 共有部の接続 TODO（依存解消後、順序必須）

1. **sim-session/sim-ffi**: personality枝の共有編集を取り込んでから。現APIは`copy_to_buffer`呼出前に`iter.take.collect()`でVec確保、official statusも毎tick`official_classification()`（Vec/分類確保）を作る。C++の事前予約だけではpost-step Rust確保/OOMを封じない。既存ABI8 prefixゲッターは直接sliceからcap範囲copy・written、追加の`offset`/`from`付きsuffixゲッターを直接copyで実装し、無割当/失敗明示・null/cap境界をfixtureで確認。`official_status`は車の判定フラグ/pending件数をallocなしで算出。最終行のgetterもcaller提供固定24行/事前確保したstandingsを使う。新symbolの互換性を取り決める。現段階はC++側のみ前予約保証。Rust/共通ABIの変更は未実施。既存公開ABI8のlayoutを破壊しない。Readbackのprefix方式は互換用、結線時にsuffixへ移行する。
2. **RaceStartup.cpp/.h / SimWorker.cpp/.h**: ABI7旧DLLは現行生成/推測、ペナルティ表示・記録なし。ABI8は7symbol＋上記追加symbol一致でのみON。setup V2 production raceに新create (incident_log=1,stewards=1)、player/旧setupの扱いは既存のまま。NoPenaltiesは表示のみOFF。`EnablePenaltyRecording`はframe0前。各tick（frame0同様）`Readback::Prepare`と`ReservePenaltyFrame`を **sim step前**、両方成功でstep→`RecordFrame`の物理frameと`ReadAfter`→`RecordPenaltyFrame`→`Readback::Commit`→`Publish()`のbool確認。一方予約失敗は両方CancelしてRace・既存frame・未確定を保持した停止待機（同tick再試行、容量回復時のみ進む）。post-step capture/証拠失敗は未確定停止、通常終了や採点に使わない。現workerはlegacy Publishのboolを無視しているため、この未接続のままONにしない。現在のFieldFinishは4秒末尾のみ、ONは全車終了+pending contact解消+公式Final（新しいcontactで再Pending）まで継続。capacity停止をUIに通知し、利用者停止は未確定のまま。
3. **RaceIncidentLog/RaceReplayDesk**: 新DLLの場合は`GetPenaltyCursor(frame)`を使って当該frameの `ReadView` rangeだけ取り込み、正の実接触pair IDでnote/replay。黄色旗既存計算を維持。旧DLLの近接・傷推測はfallback。表示frameは`FSimFrame.SimTick`を使用、観測tick t を取得した最初のframeは通常 t+1（物理step後）で、未公開の過去frameへ遡って書かない。リプレイは表示frame以下のcursorで再構成、未来最大値、責任、正式結果は漏らさない。
4. **RaceHudDesk/RaceHud/RaceSeriesDesk/SimAppOptions**: 表示frameのcursorから `Timeline::Read`, `MarksAt`, `BannerAt` を読む。INV/審議、WARN/警告3秒、+5s/+10s、帯5秒、Pending (容量不足時は指定文言)、Finalで元ゴール順・正式順位・加算秒。言語設定に合わせて英/日、必要なら文字小/折返し。シリーズ確定時は公式Final行で採点。`-SimAppNoPenalties`は表示/実況だけOFF、記録保持。docs/simapp-options.md、tools/list_simapp_options.pyを更新。Stage5の音声はこの段で編集しない。
5. **製品確認**: 現worktreeにはUE Content/Intermediate/Binariesなし。personality側には既存UBT RSP/PCHがあるが他枝所有物で、約2.58GB PCHを読む実UE直接compileを今回追加していない。Stage4結線後に現在の同一ABIの対象UE object/ビルド、英日スクリーン、seek、HUD負荷、旧DLL fallbackを検証。現時点でUE本体コンパイル/packaging/デスクトップ実行なし。判定5秒以上は0のため作為的に作らず、警告実例と決定性fixture、必要なら明示UI fixtureで5/10秒表示。元契約の段末STOPまで第5段、master/push、配布しない。

片付け: このタスクが作成したstandalone fixture exe（333,824 bytes）とobj（676,627 bytes）だけを削除し、計1,010,451 bytes解放。`fixture.log`と既存測定CSV・報告は保持。他作業・未コミット変更には触れない。

## 21:57 KJ承認後の個性統合・第4段接続（非F1部分）

KJが「個性を統合・push後、ペナルティ接続」を承認。master/origin cfa4851c（personality統合済み、ABI8）をペナルティ専用枝に通常merge b9517497。8競合を双方保全して解消。F1作業枝 5cd26421 はABI5・DefaultEngine.ini未コミット。RaceStartup.cpp、RaceHudDesk.cpp、SimAppOptionTable.inl、docs/simapp-options.mdにはペナルティ独自の編集なし。F1やmaster・他の作業枝・配布は変更しない。

- ABI9: 旧ABI7は旧推測、配布予定のpersonality-only ABI8は個性を維持してペナルティなし、ABI9は全必要export確認時のみ新記録。旧API/構造体を保持し、combined createで同じsetup+roster seedに個性とincident/stewardsを独立ON/OFF。lineupは既存persona_lineup_from_setupと同じ解決。FFI prefixは直接slice copy、append-only offset suffix2を追加し、毎tickの全prefix再取得を廃止。official statusはallocなし、行は固定24配列と順位比較・安定partitionで同一旧分類を再構成する。公式比較の最終ソートは一意car/元順位比較を持つためunstableでも同じ。既存物理・ドライバー判断は変更しない。2観測経路は同じsolver内のwrenchから取得、snapshot field77 battle診断とconfig field36 personaを保全。incident enabled snapshot拒否を維持。
- Worker: 新mode入力フラグは起動側未接続。ONではcreateのcombined API、frame0前に録画拡張、各step前にReadbackと録画を双方予約。UE側preflight容量不足は1秒待機、旧frameを保持し同tick再試行、解除後の予約成功のみ進行。Rust内のcapture容量失敗・wrench不一致・取得/公開不一致はlatch/SetError、同tickを再実行せず未確定停止。OFFのrecording fullは旧正常終了。FieldFinish末尾と現在のFinalを両方満たすまで延長。新接触でPending化しても続く。最終FW公開release→ReadPasses成功→正常seal release。正常seal acquire・最終公開frame・Final以外ではシリーズ点の不可逆保存と勝者/最大浮上の正式発表をしない。途中退出や一時Final、容量待ちは点数保存しない。
- IncidentLog/Replay: legacy近接・Scuff推測は元のまま、ONは各公開frame cursorから実Thresholdの2台ID/時刻を受領し、軽い接触は記録だけ。表示/実況で利用するnote.Frameは観測可能frame、リプレイの実接触発生frameとIDは別保持し、異なる実接触の重複潰しを避ける。clipにもIDを保持、replay Videoのcursorを逆引きして当該IDがその過去frameで審議中かを判定。後から閾値を超えた接触の初期映像に審議を出さない。既存黄旗は維持。逆走査はreplay clipの間だけだが履歴量によるHUD p95負荷は実機確認対象。
- HUD: RacePenaltyPresentation.hの独立FillとRaceHud model/widget用受け皿。警告・審議・加算欄はPIT/DNF/FINと独立、帯・録画字幕は日英個別/同時。worker正常sealと最終公開frameのFinalのみ正式順位/ OFFICIAL RESULTへ、元順位と加算秒。途中の暫定Finalや未確定はRESULT PENDING（RaceHudDeskの既存FINAL RESULTを置換する）。Fill呼出にworker IsOfficialComplete()を渡す。NoPenalties相当の明示boolで印・帯・字幕を隠しても記録/正式順位/シリーズ採点は維持する。実際のStartupでflag/export設定、RaceHudDeskでFill呼出（表示frame、言語、replay判定、容量待ち文言）、起動optionとdocs更新はF1重複が解消するまで保留。配布既定ONにはしない。実機Slate/UHT/UBT、スクリーン、旧DLL実起動、HUD性能、英日日本語フォントや幅、5/10秒表示、UE臨時停止/再開の実動作未確認。第5段実況音声未着手。

### 対象証拠（全周再走なし）

- `cargo check -p sim-ffi` PASS、`cargo check -p sim-session --features snapshot-tools,persona-battle-diagnostics` PASS。最初のsnapshot checkはmerge解決に重複contact_captureパターンがあり、一方だけ残して再check PASS。同一対象の不要な再検証なし。
- `combined_options_persona_incident_suffix_and_official` 1/1 PASS（release compile 34.45s、試験3.93s）。24人の実driverとlineup、無効mode、実CSV由来ではなく実生成のsuffix/offset/末尾/null、公式行が旧alloc版と同じ。
- `contact_capture_records_four_substeps_without_changing_world` 1/1 PASS（release compile31.82s、試験0.08s）。2車の4substep力/wrench・座標・速度の既存bit照合に、個性のtest-only pair/time/forceもON/OFF完全一致を追加。
- MSVC standalone 実装ヘッダ: ABI7/8 legacy・9 suffix、invalid・事前容量再試行・同時reader、時系列/seek/Final再Pending、SealOfficialAfterNormalEnd（正常sealなし/過去Final/後発Pending拒否）、DelayedThresholdReplay（閾値が20tick後・初期映像には表示なし）、実GT3 80 views/警告3/確定8 PASS。遅延fixture初回は連続tickを飛ばしていたため不合格。欠けた中間tickを補い再実行PASS、実仕様を緩めていない。証拠 `target/penalty-20261228/stage4-pure/fixture-abi9.log`。
- snapshotのincident enabled拒否・persona通常snapshot往復2/2 PASS（両機能feature同時、release compile 68秒、試験4.09秒）。
- 既存Stage2重点6/6とStage3実GT3/三者CSVは過去証拠として保持、合体ABI9の全7product digest・全周・正式+1%中央値などは新たに測っていない。製品版Stage4の完了・配布は宣言しない。

片付け: 今回作成のstandalone EXE 346112 bytes、OBJ 695583 bytesのみ削除、計1041695 bytes。fixture-abi9.log・以前のCSV/報告・共有キャッシュは保持。no UBT/no desktop/no push。
