# 段階 5 (5a/5b) 指摘 — 担当 5ab

対象コミット: abd3c6a0（クラウドのクローン、読むだけ）。UE はビルドしていないため、コンパイル可否はすべて「要確認」。

## 5a: RaceSpectatorGameMode.cpp / .h（＋ワーカー・録画の境界）

### [MEDIUM] 起動オプション `-SimApp...` が 26 ファイル・GameMode だけで 71 か所に散らばり、ヘッダの説明とも食い違う（ID: A5-5ab-01）
- 場所: ue/Source/RaceSpectator/RaceSpectatorGameMode.h:47-66, :307-308／RaceSpectatorGameMode.cpp:524-637, :890, :1151, :1160, :1485-1603, :2210, :2733-2740, :3390, :3453, :5798 ほか
- 該当箇所:
  - h:307 `// Command-line values parsed once in BeginPlay (the command line is immutable`
  - cpp:890 `if (FParse::Param(FCommandLine::Get(), TEXT("SimAppGarageMenuTest")) && !bStartMenuTestInputSent && MenuAge >= 1.)`
  - cpp:1151 `if (FParse::Value(FCommandLine::Get(), TEXT("SimAppDriveInput="), Forced))`
  - cpp:2210 `if(bCockpitMouseCaptured && !FParse::Param(FCommandLine::Get(),TEXT("RenderOffscreen")) &&`
- 何が問題か: ヘッダは「BeginPlay で一度だけ解析」と書き、説明欄に 14 個だけ挙げるが、実際には `grep -c SimApp` で GameMode.cpp 114 行、GameMode が読む別名は 92 種、UE ソース全体で 152 種・26 ファイルが `FCommandLine::Get()` を読む。キャッシュされているのは 5 個（h:309-314）だけで、TickStartMenu（:890）・TickDrive（:1151, :1160）・Tick（:2210）では毎フレーム文字列解析している。
- 根拠: `grep -c "FCommandLine::Get()"` → GameMode.cpp 71、RaceAudio.cpp 13、他 24 ファイル。`grep -o 'TEXT("SimApp[A-Za-z0-9]*'` の重複除去で GameMode 92 種、全体 152 種。前回監査の指摘 7（オプションの散らばり）は未解消。
- 確度: 確実（grep の件数）
- 直し方の提案: 起動オプションを 1 つの構造体（例 `FSimAppOptions`）に BeginPlay で一度だけ読み、各所はそれを参照する。毎フレームの 4 か所はまず bool メンバーへのキャッシュに置き換える。ヘッダの説明は表に生成するか削る。
- ビット一致への影響: 変わらない（表示側のみ）
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE のビルドと、ショートカット起動・-SimAppScript 検証の動作）
- 修正の可否: KJPC確認が要る（毎フレームの 4 か所のキャッシュ化は機械的だが、UE はクラウドでビルドできない）

### [MEDIUM] 検証専用フック（自己テストで即終了、スクリプト解釈器、QA カメラ表）が製品ビルドの GameMode に常駐（ID: A5-5ab-02）
- 場所: RaceSpectatorGameMode.cpp:531-559（DisplayPreset/Hdr/HudAutoHide 自己テスト）, :1555-1574（LiveCamera/InstantReplay 自己テスト）, :1854-1896（Director/VenueSight/Facility/RoadDetail/FieldFinish 自己テスト）, :3315-3646（RunScript、約 330 行）, :5460-5762（AimCamera 内の bScripted 専用カメラ、約 300 行）, :775-806, :884-905（設定・メニュー試験の自動入力）
- 該当箇所:
  - cpp:531 `if (FParse::Param(Cmd, TEXT("SimAppDisplayPresetTest")))`
  - cpp:1854 `if (FParse::Param(FCommandLine::Get(), TEXT("SimAppDirectorTest")))`
  - cpp:5488 `if (bScripted && VenueScene.IsReady())` → `static constexpr FArtView Views[] = {` （45 個の固定視点）
- 何が問題か: `UE_BUILD_SHIPPING` などのガードが 1 つもなく（grep で 0 件）、自己テスト・スクリプト・写真撮影用カメラがすべて Shipping の製品経路に含まれる。毎フレーム関数 AimCamera（:5208-5868、約 660 行）の半分近くが `bScripted` 専用分岐で、製品の挙動を読むのを難しくしている。
- 根拠: `grep -n "UE_BUILD_SHIPPING\|WITH_EDITOR\|#if " RaceSpectatorGameMode.cpp` が 0 件。デスクトップのショートカットは `-SimAppVenueWalls` のみ（cpp:607 のコメント）なので製品では通らないが、コードは常に入る。前回監査の指摘 7 の残り。
- 確度: 確実（コードと grep）
- 直し方の提案: 自己テスト群と RunScript を `RaceSpectatorQa.cpp` のような別翻訳単位に移し、`#if !UE_BUILD_SHIPPING` で囲む（ただし KJPC の検証スクリプトが Shipping パッケージで -SimApp... を使っているなら囲めないので、先に `tools/ue_build` 側の使い方を確認）。AimCamera の QA 視点は `ApplyQaCamera()` に切り出す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（Shipping パッケージで検証スクリプトが -SimApp... を使うかどうか、UE ビルド）
- 修正の可否: 設計判断が要る（Shipping で検証を回しているかで囲み方が変わる）

### [MEDIUM] GameMode の肥大とつぎはぎ（1 クラス 7,284 行、Tick 約 380 行、AimCamera 約 660 行）（ID: A5-5ab-03）
- 場所: RaceSpectatorGameMode.h:69-590, RaceSpectatorGameMode.cpp:2114-2496（Tick）, :5208-5868（AimCamera）, :3879-4149（FinishRun、レポート出力 270 行）
- 該当箇所: h:144 `FRaceAudio RaceAudio;` から h:589 `TArray<uint8> PassSeen;` まで、ガレージ・試乗・スタジオ・表示/HDR・設定・メニュー・ディレクター・リプレイ・HUD・音声連携・スクリプト・計測レポートのメンバーが同じクラスに並ぶ。
- 何が問題か: 役割の違う 10 以上の機能が 1 クラスの状態とフラグ（bGarage, bTestDrive, bCockpit, bInspect, bFreeCam, VenueOverview 文字列, bScripted …）の組み合わせで分岐しており、例えば Tick の音声部（:2441-2443）と PitCompare 部（:2478-2479）は「放送中か」の同じ条件 `bUseDirector && Director && !Director->IsManual() && !bInspect && !bCockpit && VenueOverview.IsEmpty()` を別々に書き写している。条件の片方だけ直すと食い違う。
- 根拠: cpp:2443 `const bool bOnAir=!bReplay && bUseDirector && Director && !Director->IsManual() && !bInspect && !bCockpit && VenueOverview.IsEmpty();` と cpp:2479 `bUseDirector && Director && !Director->IsManual() && !bInspect && !bCockpit && VenueOverview.IsEmpty() &&`、cpp:5005-5006 も同じ形。
- 確度: 確実（コード）
- 直し方の提案: まず「放送の生映像を映しているか」を 1 つの関数（例 `IsLiveBroadcastView()`）にまとめる。その後、ガレージ／試乗、表示設定、計測レポートを別クラスへ段階的に切り出す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルドと画面確認）
- 修正の可否: 設計判断が要る（関数 1 つへのまとめは小さいが、切り出しは設計判断。いずれも UE ビルドは KJPC）

### [LOW] 車 id と配列添字の取り違え（方針「id == index を仮定しない」と矛盾）（ID: A5-5ab-04）
- 場所: RaceSpectatorGameMode.cpp:4528-4531, :4578（ScanIncidents）, :294-295（方針コメント）, :3690-3734（ApplyPlayback）
- 該当箇所:
  - cpp:294 `// Array index of a car's status entry (the arrays are spawn-ordered; never assume id == index).`
  - cpp:4530 `const SimCarStatus& S = F.Status[C];` / :4531 `const uint32 Car = S.car;`
  - cpp:4578 `const SimPose& P = F.Body[Car];`
- 何が問題か: 同じループ内で Status は添字 C、Body は車 id `Car` で引いている。id と添字がずれると、スピン判定（:4582 の Yaw）が別の車の姿勢で行われ、実況（IncidentNotes）とディレクターの事故が別の車に付く。ApplyPlayback も `CarActors[C]`（タグ SimCar_NN = id）と `A.Body[C]`（添字）を同一視している。
- 根拠: FindStatus/FindCarIndex（:248-306）は id と添字が違う場合を想定しているのに、上の箇所はそうしていない。現行のシムが id 順に返すかどうかは UE 側からは保証されていない。
- 確度: 要確認（現行のシムでは id == 添字の可能性が高く、その場合は表に出ない）
- 直し方の提案: ScanIncidents は `F.Body[C]` に揃える。ApplyPlayback は FindCarIndex で添字を引くか、「id == 添字」を RecordFrame で検査して破れたら Fail する。
- ビット一致への影響: 変わらない（表示・実況のみ）
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルド）
- 修正の可否: KJPC確認が要る（`F.Body[Car]`→`F.Body[C]` は id==添字なら無変化の機械的修正だが UE ビルドが要る）

### [LOW] Tick 内の小さな確保と文字列処理（ID: A5-5ab-05）
- 場所: RaceSpectatorGameMode.cpp:4558-4560（ScanIncidents）, :4738-4740（AccumulateAir）, :2928-3011（UpdateHud）
- 該当箇所:
  - cpp:4558 `TArray<double> Sorted = RB.Samples;` / :4559 `Sorted.Sort();`
  - cpp:4738 `TArray<double> Ahead, Behind;` / :4739 `Ahead.Init(NAN, SimMaxCars);`
  - cpp:2931 `R.Pos = FString::Printf(TEXT("%u"), I + 1);`（24 行 × 約 8 個の FString を毎フレーム作り直す）
- 何が問題か: いずれも 1 回は小さいが毎フレーム（ScanIncidents は 10 m ビンを越えるたび・車ごと）ヒープ確保する。UpdateHud は値が変わらなくても毎フレーム約 200 個の FString を作る。
- 根拠: 呼び出し元は Tick（:2343-2347, :2384→:4862, :2485）。
- 確度: 可能性高（コードを読んで。実測はしていない）
- 直し方の提案: Sorted は関数 static でない固定長配列（64）＋ nth_element、Ahead/Behind は `double[SimMaxCars]`、HUD は数値が変わった行だけ文字列化する。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルド、-SimAppTimingReport での前後比較）
- 修正の可否: KJPC確認が要る

### [LOW] ワーカーが毎 tick、レース開始からの追い抜き全件を FFI から読み直す（ID: A5-5ab-06）
- 場所: ue/Source/RaceSpectator/SimWorker.cpp:218-240, :99
- 該当箇所: `const int32 Rc = sim_race_passes(Race, PassScratch.GetData(), static_cast<uint32>(PassScratch.Num()), &Written);`
- 何が問題か: `sim_race_passes` は「完了した追い抜きを古い順に全部書く」契約（crates/sim-ffi/include/sim_ffi.h:853-854）なので、RecordFrame のたびに全件コピーしてから新しい分だけ Passes に足している。レース後半ほど 1 tick あたりのコピー量が増える（数百件×毎 tick）。
- 根拠: RecordFrame（:99）が毎 tick ReadPasses を呼ぶ。
- 確度: 確実（コードと FFI ヘッダの契約）
- 直し方の提案: 件数だけを先に問い合わせる API（または開始添字つき API）を FFI に足すか、UE 側で N tick に 1 回だけ読む。FFI 追加は sim-ffi 側の変更。
- ビット一致への影響: 変わらない（読むだけ）
- 凍結クレート: 触れない（sim-ffi は凍結外）
- KJPC での確認: 要る（UE ビルド）
- 修正の可否: 設計判断が要る（FFI に API を足すか、読む間隔を変えるか）

### [LOW] RecordFrame が一部の FFI 呼び出しだけ書き込み件数を検査していない（ID: A5-5ab-07）
- 場所: ue/Source/RaceSpectator/SimWorker.cpp:77-85
- 該当箇所:
  - :77 `Rc = sim_race_wheel_poses(Race, F->Wheel, SimMaxCars * 4, &Written);` / :78 `if (Rc != SIM_OK) {`
  - :79 `Rc = sim_race_car_status(Race, F->Status, SimMaxCars, &Written);` / :80 `if (Rc != SIM_OK) {`
  - :82 `if (Rc != SIM_OK || Written != F->CarCount)`（pedals はこちら）
- 何が問題か: pedals/rpm/gears は `Written != F->CarCount` で失敗にするのに、wheel_poses（4 倍であるべき）と car_status は件数を見ない。件数が少なければ、残りはチャンク確保時のゼロ（car=0）のまま公開され、FindStatus が別の車として拾う。
- 根拠: チャンクは Memzero で確保（SimRecording.cpp:131-132）、FindStatus は `F.Status[I].car == Car` で探す（GameMode.cpp:248-259）。
- 確度: 要確認（現行シムでは件数が一致する可能性が高い）
- 直し方の提案: car_status は `Written != F->CarCount`、wheel_poses は `Written != F->CarCount * 4` を同じ形で検査する。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルド）
- 修正の可否: KJPC確認が要る（2 行の機械的修正だが UE ビルドが要る）

### [INFO] FFI バッファの寿命とスレッド境界は筋が通っている（ID: A5-5ab-08）
- 場所: SimRecording.h:66-101, SimRecording.cpp:122-147, SimWorker.cpp:60-100, :258-352, RaceSpectatorGameMode.cpp:4204-4206
- 該当箇所: GameMode.cpp:4205 `Worker.Reset();` / :4206 `Recording.Reset(); // after the join: nothing reads or writes it any more`
- 何が問題か: 問題なし。FFI の出力は毎 tick FSimFrame に値コピーされ、FFI 側のポインタは保持されない。チャンク表は構築時に固定、公開は release/acquire。SimRace ハンドルはワーカースレッドだけが触る。UObject はワーカーから触っていない（UE_LOG のみ）。
- 根拠: 上記の行。GetError は bFailed の acquire 後にのみ読む（GameMode.cpp:2183-2185）。
- 確度: 可能性高（コードを読んで）
- 直し方の提案: なし。`FSimRecording::Get` の範囲検査は `check`（Shipping で消える）なので、呼び出し側のクランプが前提であることをコメントに残すとよい。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 対象外（問題なし）

### [INFO] 絶対パスの決め打ちなし、表示側からシムへの書き込みは試乗の操作入力だけ（ID: A5-5ab-09）
- 場所: RaceSpectatorGameMode.cpp:310-329（SimAssetsDir/SimOutDir）, :1588-1589（sim_ffi.dll）, :1157（試乗入力）, :1487-1493（シード）
- 該当箇所: cpp:1157 `Worker->SetPlayerInput(DriveInput);` / cpp:1491 `Seed = static_cast<uint64>(FDateTime::UtcNow().GetTicks()) ^ (FPlatformTime::Cycles64() * 0x9E3779B97F4A7C15ull);`
- 何が問題か: 問題なし（記録）。`C:\AI\...` などの絶対パスは UE ソースに 0 件（grep）。パスは ProjectDir 基準。シムへ流れるのは試乗時のプレイヤー操作（steer/throttle/brake とシフト回数）だけで、不変条件 4 に反しない。-SimAppSeed がないときのシードは時刻由来だが、これはどのレースを選ぶかであってシム内部の乱数ではない（ユーザー決定 2026-12-09 とコメント h:316-317）。SimOutDir の既定 `../target/app1` はリポジトリ配置前提だがスクリプト専用。
- 根拠: `grep -n 'C:\\\\\|C:/' ue/Source -r` 0 件。
- 確度: 確実（grep とコード）
- 直し方の提案: なし
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 対象外（問題なし）

## 5b: 音声と実況（RaceAudio.* ほか）

### [MEDIUM] 実況キュー番号が enum の並び順そのもので、資産ファイル名・146 行の手書き表・範囲比較に直結している（ID: A5-5ab-10）
- 場所: ue/Source/RaceSpectator/RaceAudio.h:131-167（ECall）, :307（IsHot）, :363-364（IsPassClass）／RaceAudio.cpp:1297-1329（CueTable）, :1364, :1552, :2248-2253, :1666-1693（NamesCar/IsUrgentClass）, :2205-2215（IsPairCue）, :2015-2032（ReplyChance）, :1371-1383（CombinesLines）
- 該当箇所:
  - cpp:1364 `static_assert(UE_ARRAY_COUNT(CueTable)==CallCount);`
  - cpp:1552 `FString Relative=FString::Printf(TEXT("Audio/voice-%d"),C);`
  - cpp:2248 `const bool bNoCut=bPassClass || (bCast && Kind>=ECall::CastSpin && Kind<ECall::LeadChangeHot) ||`
  - h:307 `static bool IsHot(ECall Kind) { return Kind==ECall::CastSpin || (Kind>=ECall::LeadChangeHot && Kind<=ECall::CastFinalLapHot); }`
- 何が問題か: キューの整数値が音声ファイル名（voice-N.wav）と render_race_speech.py の並びを兼ね、役割・無線か・代替キューは 146 行の位置合わせの表（コメントの番号だけが目印）、性質は 6 つ以上の別々の switch と「enum の範囲」比較で決まる。途中に 1 つ足す・並べ替えるだけで、ファイルの対応と割り込み可否が黙ってずれる。検査は表の件数（:1364）だけ。
- 根拠: 表の各行は `{3,true,-1}` のような無名の値で、どのキューの行かはコメント `// 0-6` 等でしか分からない。範囲比較は :2248, :2253, h:307 の 3 か所。
- 確度: 確実（コード）
- 直し方の提案: キュー名・番号・役割・無線・代替・性質フラグを 1 つの表（UE 側と Python 側で共有する JSON か生成ヘッダ）にまとめ、各行に `static_assert(CueTable[int32(ECall::X)].Id==...)` 相当の検査を付ける。範囲比較はフラグに置き換える。
- ビット一致への影響: 変わらない（音声のみ）
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルド、音声バンク再生成と試聴）
- 修正の可否: 設計判断が要る（Python の音声生成側と同時に変える必要がある）

### [LOW] 同じ表・同じ関数の重複（国コード 3 か所、女性ドライバー 2 か所、順位スロット 2 つ）（ID: A5-5ab-11）
- 場所: RaceAudio.cpp:1397-1398, DriverBios.h:13-15, RaceRoster.h:60-88（国）／RaceAudio.cpp:1496, RaceRoster.h:200-203（女性ドライバー）／RaceAudio.cpp:1340, RaceAudio.h:261（順位スロット）
- 該当箇所:
  - cpp:1496 `constexpr int32 WomenDrivers[]={3,8,13,19,23};` と RaceRoster.h:202 `return Car == 2 || Car == 7 || Car == 12 || Car == 18 || Car == 22;`
  - cpp:1340 `int32 PositionSlot(uint32 Position) { return Position>=1 && Position<=24 ? int32(Position)-1 : INDEX_NONE; }` と h:261 `static int32 CastPositionSlot(uint32 Position) { ... 同一 ... }`
  - cpp:1397 `const TCHAR* const CastNationCodes[]={TEXT("JPN"),TEXT("USA"),...` と DriverBios.h:13 `inline const TCHAR* const NationOrder[] = {` （同じ 16 か国・同じ順）
- 何が問題か: 片方だけ直すと、無線の声の性別と表示名の性別、実況の国名スロットと経歴の国順がずれる。コメント（RaceRoster.h:198-199）で「合わせてある」と書いているだけで検査がない。
- 根拠: 上記の行。
- 確度: 確実（コード）
- 直し方の提案: 女性ドライバーは RaceRoster::DriverVoiceFemale を RaceAudio からも呼ぶ。国コードは DriverBios::NationOrder を RaceAudio でも使う。PositionSlot は CastPositionSlot に統一する。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルド）
- 修正の可否: KJPC確認が要る（中身は機械的な置き換えだが UE ビルドが要る）

### [LOW] RaceAudio 内の起動オプションの二重解析と検証フック（ID: A5-5ab-12）
- 場所: RaceAudio.cpp:206-211, :246-247, :253, :314-315, :323, :337-342／RaceSpectatorGameMode.cpp:504 と RaceAudio.cpp:245（LoadSettings 2 回）
- 該当箇所:
  - cpp:211 `FParse::Value(FCommandLine::Get(),TEXT("SimAppVoiceCastReport="),VoiceReportPath);` と cpp:246 に同じ行
  - cpp:337 `if(FParse::Param(FCommandLine::Get(),TEXT("SimAppAudioSilentDeviceCheck")))` → :339 `FApp::SetUnfocusedVolumeMultiplier(1.f);`
- 何が問題か: 同じオプションを Init の中で 2 回読み、設定（GConfig）も BeginPlay と Init で 2 回読む。検証用の `-SimAppAudioSilentDeviceCheck` はアプリ全体の音量倍率（FApp のグローバル）を書き換えるフックで、製品コードに常駐している（A5-5ab-01/02 と同じ型）。
- 根拠: 上記の行。RaceAudio.cpp の `grep -c SimApp` は 11。
- 確度: 確実（コード）
- 直し方の提案: Init 冒頭で 1 回だけ読み、:246 の重複行と GameMode.cpp:504 の LoadSettings を消す（Init が呼ぶため）。検証フックは A5-5ab-02 の方針に合わせて分離する。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルド。BeginPlay の LoadSettings を消す場合は、設定パネルを開いてから StartRace 前に音量が読まれている必要がないかを確認）
- 修正の可否: KJPC確認が要る

### [LOW] 初期化子のない配列メンバー（UObject のゼロ埋めに依存）（ID: A5-5ab-13）
- 場所: RaceAudio.h:460, :494／RaceAudio.cpp:633-645, :1995, :2140
- 該当箇所:
  - h:460 `int64 IncidentSpokenAt[MaxCars], BackAt[MaxCars], LastIncidentAt=-3600, LastMinorAt=-36000,`
  - h:494 `int64 BroadcastLastName[MaxCars];`
  - cpp:638 `for(int32 C=0;C<MaxCars;++C) { KeepSpoken[C]=IncidentSpokenAt[C]; KeepBack[C]=BackAt[C]; }`
- 何が問題か: 他のメンバーは `={}` や既定値つきなのに、この 3 つだけ初期化子がない。ResetSpeech（:1995）/ResetBroadcastHistory（:2140）が入れる前に、最初の話者モード切替がリプレイの境目と重なると :638 で未設定値を退避し、:645 で書き戻す。FRaceAudio は UObject（GameMode）の中にあるので実際は 0 で埋まるが、その場合「フレーム 0 に事故を話した」扱いになり、既定の -36000 と食い違う。
- 根拠: Update（:623-647）は最初の呼び出しで Speech==Off→Mode の切替時に初めて ResetSpeech を呼び、その同じ分岐で bReplayEdge なら退避する。
- 確度: 可能性高（コードを読んで。影響はごく小さい）
- 直し方の提案: `int64 IncidentSpokenAt[MaxCars]={}` ではなく、既定値と同じ -36000（BroadcastLastName は -600*SimFrameHz）で初期化するか、コンストラクタで ResetSpeech/ResetBroadcastHistory を呼ぶ。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルド）
- 修正の可否: KJPC確認が要る（機械的だが UE ビルドが要る）

### [LOW] 毎 Tick の呼び出し順に依存する生ポインタ・配列ビュー（ID: A5-5ab-14）
- 場所: RaceAudio.h:58-59, :219, :381, :346-347, :443／RaceAudio.cpp:1769-1779, :2830, :3501／RaceSpectatorGameMode.cpp:2346, :2445-2450
- 該当箇所:
  - h:59 `{ Ring=Shown; NewestShot=Newest; Notes=InNotes; OnAir=ShotAt(Newest); }`
  - cpp:1779 `check(Out);`
  - GameMode.cpp:2346 `ScanIncidents();`（IncidentNotes に Add＝再確保しうる）→ :2445 `RaceAudio.SetBroadcastContext(...,IncidentNotes);` → :2448 `RaceAudio.Update(...)`
- 何が問題か: `Notes`（GameMode の TArray へのビュー）と `Recording`（生ポインタ）はメンバーとしてフレームをまたいで残る。今は使う箇所（TakeIncidentNotes :2830、DispatchWrapUp :3501、GatherPassEvidence）がすべて Update の中で、Update の直前に毎回 SetBroadcastContext が呼ばれるので安全だが、Update の外（キー操作の Discontinuity/ToggleCommentary や DirectorAsks）から Notes を読む変更を入れると、ScanIncidents の再確保後の解放済みメモリを読む。Compose の `check(Out)` も「3 つの合成バッファのうち 3 つ全部が使用中にはならない」（Tail は無線だけ、Queued は放送だけ）という暗黙の前提に依存し、Shipping では check が消えるのでヌル参照になる。
- 根拠: grep で Notes を使うのは :2830 と :3501 だけ、どちらも DispatchSpeech（Update :651 からのみ）経由。TailVoice の代入は :2334（`Speech==ESpeech::Radio` の中）、QueuedVoice は :2500（`bCast` の中）だけ。
- 確度: 可能性高（今は問題が起きない、という判断も含めてコードを読んで）
- 直し方の提案: Notes は Update の引数で渡しメンバーに残さない。Compose は Out がなければ `return nullptr` にして PlaySpeech で失敗扱いにする。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルド）
- 修正の可否: KJPC確認が要る

### [LOW] 10 秒を超える音声ファイルは警告なしに「無い」扱いになる（ID: A5-5ab-15）
- 場所: ue/Source/RaceSpectator/RaceAudio.cpp:440-450, :1511-1526, :1559
- 該当箇所: cpp:443 `if(!FFileHelper::LoadFileToArray(Bytes,*File) || Bytes.Num()>Rate*10*2+4096) return;`
- 何が問題か: 48 kHz・16 bit・モノラルで 10 秒（約 0.96 MB）を超えるファイルは黙って読み飛ばされ、そのキューは「クリップなし」（PlaySpeech の drop reason 1）になる。必須の基本キュー（:1559 で bOptional=false のもの）でもログが出ない。サンプルレート違い・ステレオも同様に無言で落ちる。
- 根拠: LoadMono は失敗時に何も出力せず戻る。LoadExtraSpeech の集計（:1662）は件数だけ。
- 確度: 確実（コード）。実際に 10 秒を超えるファイルがあるかは要確認（音声バンクはリポジトリに入っておらず KJPC で生成）。
- 直し方の提案: 読めなかった必須ファイルは UE_LOG Warning で名前と理由を出す。上限を定数にして render_race_speech.py 側の最大長と合わせる。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（生成済みバンクの最長ファイルの長さ、UE ビルド）
- 修正の可否: KJPC確認が要る

### [LOW] エンジン音の合成がゲームスレッドの Tick 内で行われ、出力バッファは 60 ms 分だけ（ID: A5-5ab-16）
- 場所: RaceAudio.h:124／RaceAudio.cpp:908-919, :942-1289／RaceSpectatorGameMode.cpp:2448
- 該当箇所: h:124 `static constexpr int32 TargetFrames=2880;` / cpp:909 `Frames=FMath::Clamp(TargetFrames-W->GetAvailableAudioByteCount()/OutputFrameBytes(),0,TargetFrames);`
- 何が問題か: 48 kHz の 1 サンプルごとに最大 6〜8 台分の合成（フィルター・波形表・反射）をゲームスレッドで回している。キューは 2880 フレーム＝60 ms なので、レベル読み込みやヒッチでゲームスレッドが 60 ms 以上止まると音切れする。
- 根拠: Update→Generate はゲームスレッドの Tick から呼ばれる（GameMode.cpp:2448）。URaceOutputWave は出来上がった PCM を渡すだけ（RaceOutputWave.h:21-25）。
- 確度: 要確認（実測が要る。-SimAppTimingReport の audio_ms 列で測れる）
- 直し方の提案: まず audio_ms の分布を測る。重ければ合成を GeneratePCMData（ミキサースレッド）側へ移すか、キューを 100 ms 程度に増やす（字幕・映像との遅れとの兼ね合い）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（-SimAppTimingReport での audio_ms と音切れの有無）
- 修正の可否: 設計判断が要る

### [LOW] 字幕ウィジェットが描画のたびに字幕文字列を何度も複製する（ID: A5-5ab-17）
- 場所: ue/Source/RaceSpectator/RaceSubtitleWidget.h:21-43, RaceHud.cpp:383-385（5cde と重複可）, RaceAudio.cpp:1910-1929, RaceSpectatorGameMode.cpp:2850, :1382
- 該当箇所:
  - RaceSubtitleWidget.h:21 `const auto EnglishVisible=[this]{ return TextState.Get().English.IsEmpty() ? EVisibility::Collapsed : EVisibility::HitTestInvisible; };`
  - RaceHud.cpp:384 `return M->bShowRaceHud ? M->Subtitle : FRaceSubtitleText{};`（値で返す）
  - GameMode.cpp:1382 `!RaceAudio.CurrentSubtitle().English.IsEmpty() || !RaceAudio.CurrentSubtitle().Japanese.IsEmpty()),`
- 何が問題か: 可視判定 3 つ・文字 2 つ・フォント 1 つの属性がそれぞれ TextState.Get() を呼び、毎回 FString 2 本を複製する（1 描画で約 6 回）。CurrentSubtitle も呼ぶたびに連結した FString を作る（GameMode は毎 Tick 1 回、:1382 は 1 行で 2 回）。
- 根拠: 上記の行。
- 確度: 可能性高（影響は小さい）
- 直し方の提案: HudModel に字幕の FText を 1 回だけ作って置き、ウィジェットはそれを参照する。:1382 は 1 回だけ取得して使う。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルド、字幕表示の確認）
- 修正の可否: KJPC確認が要る

### [INFO] 音声・実況はシミュレーションに書き込まず、乱数はシードとフレーム由来で再現できる（ID: A5-5ab-18）
- 場所: RaceAudio.cpp:496-500（Noise）, :1331-1337（SpeechHash）, :1473-1507（LoadVoiceCast）, CornerTable.h:24-90, RaceRoster.h:205-264, DriverBios.h:57-65
- 該当箇所: cpp:1333 `uint64 X=uint64(Frame)*0x9e3779b97f4a7c15ull ^ (uint64(Salt+1)<<32) ^ Seed;`
- 何が問題か: 問題なし（記録）。実況の言い回し・声の配役・名前の割り当ては SplitMix64 系のハッシュ（レースシード＋フレーム）で決まり、グローバル乱数や時刻を使わない。Noise() は FRaceAudio 内部の xorshift で、シミュレーションの乱数とは独立。SimRecording は const 参照で読むだけで、不変条件 4 に反する書き込みはない。CornerTable は曲率からの純関数。字幕の時刻はフレーム数が一致しない限り適用しない（:1892）。
- 根拠: 上記の行。RaceAudio から FSimWorker・SimRace への呼び出しは 0 件（grep）。
- 確度: 確実（コードと grep）
- 直し方の提案: なし
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 対象外（問題なし）

## 担当 5ab のまとめ（INFO）
- 読了 20 ファイル・13,631 行（RaceSpectatorGameMode.cpp/.h 7,284 行、RaceAudio.cpp/.h 4,786 行、ほか）。参照のみ 4 ファイル。未読・部分なし。一覧は reads-5ab.csv。
- 重大度別: CRITICAL 0、HIGH 0、MEDIUM 4（A5-5ab-01, 02, 03, 10）、LOW 11（04-07, 11-17）、INFO 3（08, 09, 18）。
- UE はビルドしていないので、すべての修正は KJPC での UE ビルド確認が前提。クラウドで検証できる意味での「安全に直せる」は 0 件。機械的に直せるもの（KJPC でビルド確認だけ要るもの）: A5-5ab-01 の毎フレーム解析 4 か所、04, 07, 11, 12, 13, 14, 15, 17。
