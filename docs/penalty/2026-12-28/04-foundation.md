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
