# 段階 5c・5d・5e 指摘（担当 5cde）

対象: ue/ 配下のうち 5ab 担当（RaceSpectatorGameMode.*、RaceAudio.*、CornerTable.h、DriverBios.h）以外の 135 ファイル。UE はビルドしていないため、コンパイル可否は断定しない。

## 5c カメラ・ディレクター・HUD・メニュー・設定

### [MEDIUM] KelvinToColor が単位を取り違え、時間帯プリセットの太陽色が常に純黄 (1,1,0) になる（ID: A5-5cde-01）
- 場所: ue/Source/RaceSpectator/ClearSkyAppearance.h:37-56, 108
- 該当箇所: `const float Temp = FMath::Clamp(TempK / 100.0f, 1000.0f, 25000.0f);` / `if (Temp <= 6600.0f) R = 1.0f;` / `else if (Temp <= 1900.0f) B = 0.0f;`
- 何が問題か: 温度を 100 で割った値（ヘクトケルビン）を 1000〜25000 に挟み、閾値はケルビン（6600・1900）のまま比べている。5200/5500/5800 K の全プリセットで Temp=1000 に張り付き、R=1、G=1（0.39×1000^0.279≈2.7 を 1 に丸め）、B=0 になる。
- 根拠: 同じ式を python3 で再現し、5200・5500・5800 K すべて (1,1,0) を確認。ApplySunPreset（:108）がこの色を太陽光に設定する。経路は `-SimAppSunPath=<preset>` 指定時のみ（docs/spectator-photoreal-grade.md:184 に記載の機能）。
- 確度: 確実（式を再現して計算）
- 直し方の提案: Tanner Helland 式どおり Temp=K/100 を 10〜400 に挟み、閾値を 66・19、オフセットを 60・10 とし、係数も 0〜255 系を 255 で割った値に揃える。または UE の `FLinearColor::MakeFromColorTemperature` を使う。
- ビット一致への影響: 変わらない（表示のみ）
- 凍結クレート: 触れない
- KJPC での確認: 要る（-SimAppSunPath=noon などで太陽色の目視）
- 修正の可否: KJPC確認が要る（UE のビルドと画面確認が要るため。修正自体は局所的）

### [MEDIUM] 「E1: 観客・物体の呼び出し」が半分だけ実装され、ObjectId / LockedObject が常に INDEX_NONE のまま（ID: A5-5cde-02）
- 場所: ue/Source/RaceSpectator/RaceDirector.h:44-68, 119; ue/Source/RaceSpectator/RaceDirectorV1.h:103-109; ue/Source/RaceSpectator/RaceDirectorV1.cpp:51-61, 431-442, 676-680
- 該当箇所: `int32 LockedA = INDEX_NONE, LockedB = INDEX_NONE, LockedObject = INDEX_NONE;`（代入は LockedA/LockedB のみ :678-679）、`C.ObjectId = In.Request.ObjectId; // E1`
- 何が問題か: FDirectorCall/FDirectorLock/FShot に ObjectId を足し、Cut や Keeps に LockedObject の分岐を書いたが、LockedObject に値を入れる箇所がなく、要求側（RaceAudio.cpp:2087 `{Top->Car,Top->Car2,INDEX_NONE,...}`、:2102 `OutLock={...,INDEX_NONE,...}`）も常に INDEX_NONE を渡す。FShot::ObjectId も Cut で設定されない。使われない分岐とフィールドが判断ロジックに混ざっている（つぎはぎ）。
- 根拠: `grep -n LockedObject` で代入なし。`grep ObjectId` で設定元は上記の INDEX_NONE だけ。
- 確度: 可能性高
- 直し方の提案: E1 を実装する予定がなければ ObjectId・LockedObject と関連分岐を消す。残すなら、設定元と自己テストを同時に入れる。
- ビット一致への影響: 変わらない（表示側のディレクター）
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルドと -SimAppDirectorTest）
- 修正の可否: 設計判断が要る（E1 を続けるか捨てるかの判断。RaceAudio 側＝5ab 担当にも触れる）

### [LOW] ディレクター v1 が毎フレーム候補を作り直し、候補ごとに FString::Printf を 2 回ずつ行う（ID: A5-5cde-03）
- 場所: ue/Source/RaceSpectator/RaceDirectorV1.cpp:26-327（例 :90, :101, :159-163, :212, :219, :238, :267, :288）、:642（`UpdateWith(In, BuildCandidates(In))`）; ue/Source/RaceSpectator/RaceDirector.cpp:86, 100, 115
- 該当箇所: `C.Story = FString::Printf(TEXT("pass:%d"), I);` … `C.Reason = FString::Printf(TEXT("pass car=%d opp=%d"), P.Car, P.Opp);`
- 何が問題か: 毎フレーム TArray<FCandidate> と TSet を確保し、候補（パス・バトル・ピット等）ごとに Story と Reason の文字列を整形する。Story は TMap<FString,double> のキー検索にも使われる（Scored/Allowed）。24 台で数十個の文字列確保が毎フレーム起きる。v0 の Desire も同様（:86）。
- 根拠: Update は GameMode の Tick から毎フレーム呼ばれ（RaceSpectatorGameMode.cpp:4824 付近で Director を更新）、BuildCandidates は無条件に全候補を作る。
- 確度: 可能性高（負荷の大きさは実測していない）
- 直し方の提案: Story を (種類, 車 A, 車 B) の整数キーにし、Reason はカットした候補だけ整形する。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（-SimAppTimingReport でフレーム時間を比較）
- 修正の可否: KJPC確認が要る（UE ビルドとカット結果の自己テスト再実行が要る）

### [LOW] In.Traffic[In.Order[Pos]] を添字確認なしで読む（他の箇所は IsValidIndex で守っている）（ID: A5-5cde-04）
- 場所: ue/Source/RaceSpectator/RaceDirectorV1.cpp:112-113, 130-131, 252; ue/Source/RaceSpectator/RaceDirectorV1.cpp:817（`In.CarS[Current.Car]`）
- 該当箇所: `const auto& A = In.Traffic[In.Order[Pos]];`
- 何が問題か: Traffic と CarS は SimMaxCars(24) 要素で作られるが（RaceSpectatorGameMode.cpp:4423-4424）、Order は Classification の車 ID をそのまま入れる（:4451-4453、範囲確認なし）。同じ関数内の :259, :277, :291 では IsValidIndex を使っており、守り方が揃っていない。分類 ID が 24 以上になることは現状ないが、Shipping では範囲外読みになる。
- 根拠: BuildDirectorInput のステータス側は `if (S.car >= SimMaxCars) continue;`（:4430）で除外するが、Classification 側は除外しない。
- 確度: 要確認（現在の sim は 24 台上限で、範囲外が起きる経路は見つけていない）
- 直し方の提案: BuildDirectorInput で Classification の ID も SimMaxCars 未満に絞るか、ディレクター側で IsValidIndex を揃える。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルド）
- 修正の可否: KJPC確認が要る（UE ビルドが要るため）

### [LOW] 操作説明の Esc 表記が実際の動作と食い違い、I キーが 2 行で別の説明になっている（ID: A5-5cde-05）
- 場所: ue/Source/RaceSpectator/RaceHud.cpp:833, 851, 856, 920; tools/ue_build/package_readme.txt:6, 38
- 該当箇所: `{TEXT("Esc"), TEXT("助手席視点ではカーソル解放 / 視点を抜ける．通常時は終了")}` と同じパネル内の `TEXT("Esc: Menu    F8: Settings ...")`
- 何が問題か: 通常時の Esc は HandleEscape（RaceSpectatorGameMode.cpp:6160-6175）で「スタートメニューに戻るか」の確認を出すだけで終了しない。同じ説明パネルに「終了」と「Menu」が並ぶ。I は :833「コクピット視点」と :851「助手席視点」の 2 行がある。README（package_readme.txt）も「Esc 終了」のまま。
- 根拠: HandleEscape の最後は `OpenStartMenuPrompt();`。
- 確度: 確実（コードで確認）
- 直し方の提案: 「通常時はメニューへ戻る確認」に直し、I の行を 1 つにまとめる。README も合わせる。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルド）
- 修正の可否: KJPC確認が要る（文字列だけの変更だが UE のビルドで確かめる必要がある。README 側だけならクラウドで直せる）

### [LOW] 設定パネルの ON/OFF ボタン生成が 4 回コピーされている（つぎはぎ）（ID: A5-5cde-06）
- 場所: ue/Source/RaceSpectator/RaceSettings.cpp:67-73, 109-115, 123-129, 134-140
- 該当箇所: `SAssignNew(Switch[I],SButton).ClickMethod(EButtonClickMethod::MouseDown).ContentPadding(FMargin(10,7)).ButtonColorAndOpacity_Lambda(...Actions.Enabled(I)...)`
- 何が問題か: 同じ SButton の組み立て（色・クリック・「名前 + ON/OFF」文字）が添字と名前の表だけ変えて 4 か所に写されている。Switch[7] だけ別ループで、コメント「Switch 5 battle window, 6 5.1 surround, 7 playback bar auto-hide」と Extras 表の添字 `Extras[I-5]`/`Extras[2]` が離れていて、項目を足すと食い違いやすい。
- 根拠: 4 ブロックの差分は添字範囲と名前配列だけ。
- 確度: 確実
- 直し方の提案: `MakeSwitch(int32 Index, const TCHAR* Name)` の 1 関数にまとめる。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルドと -SimAppSettingsTest=write）
- 修正の可否: KJPC確認が要る（UE ビルドが要るため）

### [LOW] 「音量を初期値に戻す」が 5 本目のスライダー（同乗視点の揺れ）を戻さない（ID: A5-5cde-07）
- 場所: ue/Source/RaceSpectator/RaceSettings.cpp:143, 200
- 該当箇所: `Button(TEXT("音量を初期値に戻す"),[this](){for(int32 I=0;I<4;++I) Actions.SetVolume(I,1.f); Actions.Flush();})`
- 何が問題か: スライダーは 5 本（:50 Buses に「同乗視点の揺れ」）だが、初期化は 4 本だけ。揺れは音量ではないので意図的かもしれないが、画面上は同じ並びにあり利用者には区別がつかない。
- 根拠: :143 のループは I<5、:200 は I<4。
- 確度: 要確認（意図かどうか不明）
- 直し方の提案: 意図なら揺れを別見出しに移す。意図でなければ 5 本目も既定値に戻す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルド）
- 修正の可否: 設計判断が要る（揺れを「音量」に含めるかの判断）

### [LOW] RaceBattlePip::Update が毎フレームコマンドラインを検索する（ID: A5-5cde-08）
- 場所: ue/Source/RaceSpectator/RaceBattlePip.cpp:124（ファイル先頭からの行。`void FRaceBattlePip::Update` の 1 行目）
- 該当箇所: `if (!bDisabledByCommandLine && FParse::Param(FCommandLine::Get(), TEXT("SimAppNoPip"))) { bDisabledByCommandLine = true; }`
- 何が問題か: フラグが無い通常起動では bDisabledByCommandLine が false のままなので、毎フレームコマンドライン文字列を走査する。
- 根拠: Update はゲームモードの Tick から毎フレーム呼ばれる。結果をキャッシュする分岐がない。
- 確度: 確実
- 直し方の提案: コンストラクタか Create で一度だけ読む（他ファイルの `static const bool` と同じ形）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルド）
- 修正の可否: KJPC確認が要る（UE ビルドが要るため）

### [LOW] 設定・メニューの自己テスト関数が製品ウィジェットにあり、`write` 試験は利用者の保存済み設定を書き換える（ID: A5-5cde-09）
- 場所: ue/Source/RaceSpectator/RaceSettings.cpp:225-254（RunWriteCheck）; ue/Source/RaceSpectator/RaceStartMenu.cpp:396-432（RunInputCheck）; 呼び出し RaceSpectatorGameMode.cpp:790
- 該当箇所: `bOK=Click(Resolution[1].ToSharedRef(),.5f) && ...; for(int32 I=0;I<4;++I) bOK=Click(Slider[I]...)...; Actions.Flush();`
- 何が問題か: `-SimAppSettingsTest=write` で起動すると、解像度 WQHD・ウィンドウ・音声 3 種 OFF・音量 45〜90% に変えて Flush で保存する。テスト用スクリプトは -UserDir を分けている（tools/ue_build/test_start_menu_layout.ps1:28）が、引数だけで本番の設定ファイルを上書きできる。前回監査の指摘 7（計測・テスト用フックの製品経路残り）に当たる。
- 根拠: RunWriteCheck の最後で `Actions.Flush()`。呼び出し側に UserDir の確認はない（:775-800）。
- 確度: 可能性高
- 直し方の提案: write 試験は -UserDir 指定時だけ許すか、試験の前後で設定を退避・復元する。将来的には試験フックを WITH_DEV_AUTOMATION_TESTS か別モジュールへ移す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルドと試験スクリプト）
- 修正の可否: 設計判断が要る（試験フックを製品バイナリに残すかの方針）


## 5d 車・コクピット・ピット・車まわりの効果

### [LOW] GT3 コクピットの姿勢計算を、見えていない車も含め全車で毎フレーム行い、視線計算は 8 フレーム分を毎回やり直す（ID: A5-5cde-10）
- 場所: ue/Source/RaceSpectator/GT3Cockpit.cpp:2159-2290（Apply）, 2112-2157（DriverGaze）, 2223-2230; ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp:3733
- 該当箇所: `for(int32 K=0;K<(bAdvance?8:7);++K) { ... Cue[K]=DriverGaze(Recording,Id,Car,WheelDegrees,bCheck); }` / GameMode の車ループ内 `GT3Cockpit.Apply(C,*Recording,F0,F1,Alpha);`
- 何が問題か: Apply は全車（最大 24 台）に毎フレーム呼ばれ、1 台ごとに DriverGaze を 7〜8 回呼ぶ。DriverGaze は毎回全車を走査し（:2133-2141）、該当車があれば過去 13 フレームを読み直す（:2145-2155）。さらに 1 台あたり約 20 個の部品に SetRelativeTransform を行う。車内視点で映るのは 1 台だが、残りの車も同じ計算をしている。前フレームの視線値を使い回さず、毎フレーム 8 フレーム分を再計算している。
- 根拠: 上記の行。Apply の早期終了は同じフレーム・同じ Alpha のときだけ（:2163）。
- 確度: 確実（コード上の計算量）。実際の負荷の大きさは要確認
- 直し方の提案: 視線の Cue をフレーム番号で循環バッファにキャッシュして 1 フレーム 1 回にする。カメラから遠い車・車内が映らない車は姿勢更新を間引く。
- ビット一致への影響: 変わらない（表示のみ）
- 凍結クレート: 触れない
- KJPC での確認: 要る（Unreal Insights でゲームスレッド時間を比較）
- 修正の可否: KJPC確認が要る（UE ビルドと計測が要る）

### [LOW] ピットクルーの FRig が UObject を生ポインタで持ち、Stop() 後も消さない（ID: A5-5cde-11）
- 場所: ue/Source/RaceSpectator/PitCrewMesh.h:40-43; ue/Source/RaceSpectator/PitCrewMesh.cpp:287, 335, 407; ue/Source/RaceSpectator/PitCrewPlayback.cpp:2298-2303
- 該当箇所: `UProceduralMeshComponent* Parts[16] = {};` / `UMaterialInstanceDynamic* SuitMaterial = nullptr;` / Build の `if (!Owner || !Master || Parts[Torso]) { return; }` / Stop の `if(auto* A=Owner.Get()) A->Destroy(); Owner.Reset();`
- 何が問題か: FRig は UObject でないクラスで、部品とマテリアルを生ポインタで持つ（GC から見えない）。生存は「所有アクターの部品だから」という間接的な関係に頼っている。Stop() はアクターを壊すが、Slot[].Rig[].Parts と bBuilt を消さない。Stop 後に Build/Apply が呼ばれると、Build は古いポインタを見て作り直さず、Pose/SetVisible が破棄済み部品を触る。
- 根拠: 現在 Stop は EndPlay（RaceSpectatorGameMode.cpp:4183）からだけ呼ばれ、その後 GameMode ごと消えるため、今は表に出ない。同じ GameMode でレースをやり直す変更を入れると踏む。
- 確度: 要確認（現状の呼び順では発生しない）
- 直し方の提案: Parts とマテリアルを TWeakObjectPtr にし、Pose/SetVisible で IsValid を確かめる。Stop() で全 Slot の Rig.Destroy() と bBuilt=false、Car=INDEX_NONE を行う。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルドとピット映像の確認）
- 修正の可否: KJPC確認が要る（UE ビルドが要る）

### [LOW] ピットクルー再生に試験・計測用のコードが製品の毎フレーム経路で混ざっている（ID: A5-5cde-12）
- 場所: ue/Source/RaceSpectator/PitCrewPlayback.h:68-133; ue/Source/RaceSpectator/PitCrewPlayback.cpp:719-739（RememberProbe）, 1683-1713（AuditFormulaWithdraw）, 1087, 1459, 2119, 2170（RecordChassis）, 1106-1108, 1528-1529, 1878-1879（PoseHash）, 2229-2296（WriteReport）
- 該当箇所: `const auto AuditFormulaWithdraw=[&](...){ const double G=H.PoseGap(P); if(G<MinWithdrawGap) { ... WorstWithdrawPart[2]=... } RecordWithdraw(...); };`
- 何が問題か: 報告ファイルのためだけの最小値・最悪値・ハッシュ・部位別のすき間を、報告を出さない通常再生でも毎フレーム計算している。AuditFormulaWithdraw は PoseGap に加えて部位ごとの Gap を再計算する。ヘッダの約 70 行が計測用の変数で、製品の状態と混ざっている。
- 根拠: 上記の行。これらの値は WriteReport 以外で使われない（PoseHash、WorstWithdrawPart、MinWithdrawalWorkerGap などを grep で確認）。
- 確度: 確実
- 直し方の提案: 計測を報告パス指定時だけ真になるフラグで包むか、計測用の構造体に分ける。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（ピット試験スクリプトの報告値が変わらないこと）
- 修正の可否: KJPC確認が要る（UE ビルドと既存のピット試験の再実行が要る）

### [LOW] 初回のピット作業時に再生中のフレームでクルー最大 10 人分（約 160 部品）を生成し、姿勢探索も毎フレーム多数回まわる（ID: A5-5cde-13）
- 場所: ue/Source/RaceSpectator/PitCrewPlayback.cpp:863-887, 373-423（GuardCrew）; ue/Source/RaceSpectator/PitCrewHull.h:108-167（Protect）
- 該当箇所: `if(!Crew.bBuilt) { UMaterialInterface* Mat=LoadObject<...>(...); ... for (int32 R=0;R<10;++R) Crew.Rig[R].Build(...); for (int32 J=0;J<16;++J) Crew.Prop[J]=...BuildProp(...); }`
- 何が問題か: スロットの部品は Build 時でなく、最初にそのスロットが使われた再生フレームの Apply 内で作られる（Formula は 10 人×16 部品＋道具 16 個）。ピットに入る瞬間に止まりが出うる。また GuardCrew/Protect は、すき間が足りないとき最大で数百回の PoseGap（1 回で関節約 50 点×箱 9〜10 個）を回す。
- 根拠: 上記の行。プールは 8 スロット（PitCrewPlayback.h:49）。
- 確度: 要確認（止まりの有無と長さは実機で測る必要がある）
- 直し方の提案: Build() で 8 スロット分を先に作っておく（非表示）。GuardCrew の結果を同じフレーム内で再利用する。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（最初のピットインでのフレーム時間）
- 修正の可否: KJPC確認が要る（UE ビルドと計測が要る）

### [LOW] 「8 周のレース」だけピット比較とフォーミュラのピット作業を有効にする特例（ID: A5-5cde-14）
- 場所: ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp:2355, 4260（5ab 担当ファイル。呼び出し先の PitComparison・PitCrewPlayback が本担当）
- 該当箇所: `PitCompareView = TotalLaps==8 ? PitComparison.Update(*Recording,ShownFrame(),Track.Length) : FPitComparison::FView{};` / `if(!bRoadRace) PitCrew.Build(GetWorld(),Track,PitJson,bFormulaRace,TotalLaps == 8);`
- 何が問題か: 機能の有効・無効を周回数 8 という値で決めている（「義務ピットのあるレース」という意味が名前に出ていない）。ピットのある設定が他の周回数に増えたとき、黙って比較やフォーミュラのピット作業が出なくなる。PitCrewPlayback 側の引数名は bFormulaPitStops で、呼び出し側の式と意味が合っていない。
- 根拠: 上記の行（開き直して確認）。
- 確度: 確実（コード）。8 周以外にピット義務がないかは要確認
- 直し方の提案: シミュレーションの設定（義務ピットの有無）から真偽を取る関数を 1 つ作り、両方の呼び出しで使う。
- ビット一致への影響: 変わらない（表示側の判定のみ）
- 凍結クレート: 触れない
- KJPC での確認: 要る（8 周以外のレースでの表示）
- 修正の可否: 設計判断が要る（どの条件でピット表示を出すかの決定）

### [LOW] 砂煙の接地判定が全車種に GT3 のサス長とタイヤ半径を使う（ID: A5-5cde-15）
- 場所: ue/Source/RaceSpectator/RaceDust.cpp:292-296
- 該当箇所: `// All shipped GT3 and GT Proto specs use 55 mm bump + 70 mm droop;` / `constexpr double FreeLengthM = .055 + .070;` / `DustSurfaces.GravelContact(Hub, Wheel < 2 ? .345 : .355, ...)`
- 何が問題か: RaceDust は GT3・フォーミュラ・市販車のすべてで Bind/Update される（RaceSpectatorGameMode.cpp:1741, 2422）。市販車 FL5 は travel_up 0.071 + travel_down 0.083（assets/vehicles/road_fl5.spec.json）、Formula X は 0.037 + 0.051（formula_x.spec.json）で、コメントの前提（GT3 のみ）と合わない。
- 根拠: 上記の行と spec の値。影響は車体の傾き分（BodyUp−Up）に掛かるので小さい。
- 確度: 確実（定数の不一致）。見た目への影響は要確認
- 直し方の提案: 車種ごとの rest_length とタイヤ半径を受け取り、Build に渡す。
- ビット一致への影響: 変わらない（表示のみ）
- 凍結クレート: 触れない
- KJPC での確認: 要る（市販車・フォーミュラで砂利に出たときの砂煙）
- 修正の可否: KJPC確認が要る（UE ビルドと目視が要る）

### [LOW] 砂煙の路面格子がファイル全体の静的変数で、Track の住所だけで作り直しを判断する（ID: A5-5cde-16）
- 場所: ue/Source/RaceSpectator/RaceDust.cpp:25-54, 105-109, 168-170, 482-485
- 該当箇所: `FDustSurfaceGrid DustSurfaces;` / `if (Source == &Track) { return; }` / `TMap<FIntPoint, TArray<const FVenueSurfaceQuad*>> Cells;`
- 何が問題か: 格子は Track.VenueSurfaces 内の要素への生ポインタを持つ静的変数で、FRaceDust インスタンスと寿命が別。Bind が Source を消すので今は保たれるが、Track を作り直して Bind を呼ばない経路や、2 つのワールドが並ぶ場合に古いポインタを読む。自動テストもこの静的変数を直接書き換えている（:482-485, 513）。
- 根拠: 上記の行。
- 確度: 要確認（現在の製品経路では Bind→Update の順が守られている）
- 直し方の提案: 格子を FRaceDust のメンバーにし、テストはインスタンス経由で渡す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルドと自動テスト RaceSpectator.Dust.*）
- 修正の可否: KJPC確認が要る（UE ビルドが要る）

### [LOW] マーシャルポストの配置規則が 3 か所に数値で写されている（つぎはぎ）（ID: A5-5cde-17）
- 場所: ue/Source/RaceSpectator/VenueRoadDetail.cpp:166-170, 296-299; ue/Source/RaceSpectator/RaceYellowFlags.h:46; ue/Source/RaceSpectator/RaceYellowFlags.cpp:125-128; ue/Source/RaceSpectator/PitCrewPlayback.cpp:539
- 該当箇所: `for (double S=330.0; S<Track.Length-120.0; S+=260.0)` / `if (S>=3190.0 || S<120.0) { continue; }`（VenueRoadDetail で 2 回）/ `static constexpr double FirstPostS = 330.0, PostSpacing = 260.0, PitComplexS = 3190.0;`（RaceYellowFlags）/ `for(double S:{3190.,3450.})`（PitCrewPlayback）
- 何が問題か: 旗の位置（RaceYellowFlags）と旗ポール・マーシャル（VenueRoadDetail）が同じ規則を別々に書いている。RaceYellowFlags は定数を公開しているのに VenueRoadDetail は数値をそのまま 2 回書く。片方だけ直すと、黄旗が誰もいない所で振られる。値は青山リング固有。
- 根拠: 上記の行（3 つのループが同じ値であることを確認）。
- 確度: 確実
- 直し方の提案: ポスト位置を列挙する関数を 1 つ置き、3 か所から使う。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルドと会場の目視）
- 修正の可否: KJPC確認が要る（UE ビルドが要る。値は変えない整理のみ）

### [LOW] ギア表示の 7 セグメント表が 9 回コピーされている（つぎはぎ）（ID: A5-5cde-18）
- 場所: ue/Source/RaceSpectator/RoadCivicGr86Art.h:1829, RoadDb11AmrBinnacle.h:74, RoadDb11Mc20Cabin.h:343, RoadGmArt.h:1079, RoadHeroCabin.h:680, RoadCarGrid.cpp:2579, FormulaGrid.cpp:241, FormulaGrid.cpp:434, VenueGlyphs.h:10
- 該当箇所: `{84,6,91,79,102,109,125,7,127,111}`（市販車まわり 6 か所）/ `{0x3f,6,0x5b,0x4f,0x66,0x6d,0x7d,7,0x7f,0x6f}`（FormulaGrid, VenueGlyphs）/ `{0x40,6,0x5b,...}`（FormulaGrid のギア）
- 何が問題か: 同じ数字の形を別々の配列で持ち、0 番目の扱い（"n" と "0" と "-"）だけが違う。1 つ直しても他は直らない。
- 根拠: grep で上記 9 か所を確認。
- 確度: 確実
- 直し方の提案: 共通ヘッダに数字形の表を 1 つ置き、0 番目（N・R・-）だけ呼び出し側で選ぶ。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルド）
- 修正の可否: KJPC確認が要る（UE ビルドが要る）

### [LOW] 車まわりの効果が毎フレーム配列を確保し、メッシュを丸ごと作り直す（ID: A5-5cde-19）
- 場所: ue/Source/RaceSpectator/RaceWetVisuals.cpp:191, 227-228, 311, 68; ue/Source/RaceSpectator/RaceImpactFx.cpp:286-396; ue/Source/RaceSpectator/RaceYellowFlags.cpp:244-245, 273-274; ue/Source/RaceSpectator/RaceDust.cpp:206-217; ue/Source/RaceSpectator/BrakeLockSmoke.cpp:39-72
- 該当箇所: `FCards Drops(AirLimit,Cam);`（毎フレーム 1040 頂点を Init）/ `for (int64 E = FMath::Max<int64>(1, Frame - DebrisWindow); E <= Frame ...)`（車ごとに 180 フレーム遡る）/ HudText と Update がそれぞれ Scan を呼ぶ / `Component->CreateMeshSection_LinearColor(0, Out.Positions, ...)`
- 何が問題か: 雨では毎フレーム最大 4 つの配列（数千要素）を確保して全頂点を送る。衝撃効果は 250 m 以内の各車について 3 秒分の記録を毎フレーム読み直し、報告用の TSet に毎回 Add する。黄旗は同じフレームで Scan を 2 回行う。砂煙・ロック煙は新しいフレームごとにメッシュ区画を作り直す。
- 根拠: 上記の行。
- 確度: 確実（コード）。体感できる負荷かは要確認
- 直し方の提案: 配列をメンバーにして再利用する。衝撃イベントは記録の発行時に一度だけ索引化する。黄旗の Scan 結果をフレーム番号で記憶する。メッシュは UpdateMeshSection を使う。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（雨・接触の多いレースでのフレーム時間）
- 修正の可否: KJPC確認が要る（UE ビルドと計測が要る）

### [LOW] 車番号の添字の上限を呼び出し側の約束に頼っている箇所がある（ID: A5-5cde-20）
- 場所: ue/Source/RaceSpectator/RaceImpactFx.cpp:258-264; ue/Source/RaceSpectator/GT3Cockpit.cpp:2116-2117, 2165-2170; ue/Source/RaceSpectator/FormulaGrid.cpp:526
- 該当箇所: `double CarHeat[SimMaxCars]; ... if (CarHeat[Disc.Car] < 0.0) { CarHeat[Disc.Car] = Heat(Rec, Frame, Disc.Car); }` / `const auto& Own=F.Status[Car];` / `const int32 Gear=Now.Gear[Car];`
- 何が問題か: Disc.Car は CarActors の添字で、SimMaxCars 未満であることを確かめていない（CarActors が 24 を超えると範囲外書き込み）。GT3Cockpit は Seats（CarActors 数）で添字を確かめるが、フレームの CarCount とは比べない。他のモジュール（GT3Effects::IsBrake、RaceSurfaceEffects::Apply など）は CarCount と比べており、書き方がそろっていない。
- 根拠: 上記の行。現状 CarActors は車数（24 以下）で作られるので表に出ない。
- 確度: 要確認
- 直し方の提案: Bind で `C < SimMaxCars` を条件にし、Apply 系の入口で `Car < int32(Frame.CarCount)` を確かめる。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルド）
- 修正の可否: KJPC確認が要る（UE ビルドが要る）

### [LOW] 記録の読み出しが Shipping では範囲確認なしになり、FFI の書き込み数も一部確かめていない（ID: A5-5cde-21）
- 場所: ue/Source/RaceSpectator/SimRecording.cpp:43-46; ue/Source/RaceSpectator/SimWorker.cpp:72-83, 335
- 該当箇所: `check(Index >= 0 && Index < NumPublished());`（Get の唯一の防御）/ `Rc = sim_race_car_status(Race, F->Status, SimMaxCars, &Written); if (Rc != SIM_OK) {...}`（Written を CarCount と比べない。pedals だけ比べる）/ `sim_race_set_player_input(Race, &In);`（戻り値を捨てる）
- 何が問題か: check は Shipping で消えるので、呼び出し側の計算違いが範囲外読み出しになる。車輪姿勢・車の状態・順位の Written を CarCount と比べないため、FFI 側の数が食い違うと古い値や 0 を読む。プレイヤー入力の失敗は気づけない。
- 根拠: 上記の行。pedals は `Written != F->CarCount` を確かめている（:80-81）ので書き方がそろっていない。
- 確度: 確実（コード）。実害は要確認（現在の FFI は全車分を返す）
- 直し方の提案: 呼び出し側に範囲確認付きの読み出しを用意する。各 Written を CarCount（車輪は 4 倍）と比べ、set_player_input の戻り値を SetError に回す。
- ビット一致への影響: 変わらない（シミュレーションの計算は変えない）
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルド）
- 修正の可否: KJPC確認が要る（UE ビルドが要る）

### [LOW] バックミラーを無効にしたとき、毎フレーム作成をやり直してコマンドラインを読む（ID: A5-5cde-22）
- 場所: ue/Source/RaceSpectator/GT3RearView.cpp:25-26, 91
- 該当箇所: `FParse::Param(FCommandLine::Get(),TEXT("nullrhi")) || FParse::Param(FCommandLine::Get(),TEXT("SimAppNoRearView"))) return false;` / `if(!Capture.IsValid() && !Create(World)) return;`
- 何が問題か: Create が false を返しても失敗を覚えないので、車内視点のあいだ毎フレーム Create を呼び、コマンドライン検索を 2 回行う。
- 根拠: 上記の行。
- 確度: 確実
- 直し方の提案: 無効判定を初回に 1 度だけ行い、メンバーに保存する。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルド）
- 修正の可否: KJPC確認が要る（UE ビルドが要る）

## 5e 会場・設定・ビルド構成

### [MEDIUM] 製品の姿を決める -SimAppVenueWalls が「試験フラグ」のまま、シミュレーション・会場・開始メニューをまとめて切り替える（ID: A5-5cde-23）
- 場所: ue/Source/RaceSpectator/TrackMesh.cpp:468; ue/Source/RaceSpectator/RaceDust.cpp:40; ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp:526, 637, 1661-1666, 1949, 4238; HANDOFF.md:2, 100, 182; docs/track-venue-fast-runoff.md:14
- 該当箇所: `const bool bVenueSurfaces = FParse::Param(FCommandLine::Get(), TEXT("SimAppVenueWalls"));` / `if (bCmdVenueWalls && !LoadUtf8(Assets / TEXT("tracks/aoyama_ring.venue.json"), Inputs.VenueJson)) { Fail(TEXT("Cannot read experimental venue wall data"), 2); ...}` / docs「試験フラグ: -SimAppVenueWalls」/ HANDOFF「デスクトップのショートカット…引数 -SimAppVenueWalls」
- 何が問題か: このフラグ 1 つで、シミュレーションに渡す会場の壁（VenueJson）、会場の景色、開始メニューを待つかどうか、ピットの白線、砂利の砂煙が同時に変わる。デスクトップのショートカットはこのフラグ付きで起動するが、exe を直接起動すると壁のないシミュレーション・会場なし・メニューなしの別物になる。名前と文書は「試験」「experimental」のまま。読み取りも 3 ファイルに分かれている。
- 根拠: 上記の行（開き直して確認）。tools/ue_build の多くの試験スクリプトもこのフラグを付けている。
- 確度: 確実
- 直し方の提案: 会場ありを既定にして、外す側を `-SimAppNoVenue` などにする。読み取りを GameMode の 1 か所にまとめ、TrackMesh・RaceDust へは引数で渡す。
- ビット一致への影響: 既定（フラグなし）の経路の結果が変わる（壁の有無でシミュレーション結果が変わるため）。フラグ付きの結果は変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（ショートカット起動とフラグなし起動の両方）
- 修正の可否: 設計判断が要る（既定の製品構成の決定と、既定経路の結果が変わることの了承）

### [MEDIUM] -SimApp 起動オプションの読み取りが 24 ファイル 53 か所に散らばり、報告ファイル出力などの試験フックが製品経路に残る（ID: A5-5cde-24）
- 場所: GameMode・RaceAudio 以外の ue/Source/RaceSpectator/ 24 ファイル（例: TrackMesh.cpp:359, 363, 452, 468, 470, 552, 634, 636, 641, 776, 800; VenueFacilities.cpp:752, 797, 840, 923; RoadCarGrid.cpp:2783, 2822, 2935; RaceDust.cpp:40, 243, 244; VenueLandscape.inl:213-214; VenueFlagPosts.inl:133; RoadEmblems.h:92; RoadR35Measured.h:42）。GameMode にも別に 116 か所
- 該当箇所: `FParse::Value(FCommandLine::Get(),TEXT("SimAppRoadEdgeReport="),...)`（TrackMesh.cpp:776）/ `if(FParse::Param(FCommandLine::Get(),TEXT("SimAppRoadBounds")))`（RoadCarGrid.cpp:2822、メッシュの範囲を調べて出力）/ `if(FParse::Param(FCommandLine::Get(),TEXT("SimAppEmblemProfile")))`（RoadEmblems.h:92、UE_LOG で断面を出力）/ `static const double QaScale=[]{ ... TEXT("SimAppR35CorrScale=") ...}();`（RoadR35Measured.h:42）
- 何が問題か: どのオプションがあり、何を変えるかを 1 か所で確かめられない。同じオプションを 2 ファイルで別々に読むもの（SimAppNoTracksideFurniture: VenueBarrierDress.inl:166 と VenueFacilities.cpp:752、SimAppNoRidges: VenueRoadDetail.cpp:101 と :422、SimAppFreezeCrowd: VenueCrowdAnimation.cpp:25 と VenuePaddockActivity.cpp:178）がある。報告・寸法調べ・QA 用の倍率など試験専用のフックが製品バイナリの通常経路に残る。
- 根拠: grep で `FParse::(Param|Value)` を数えた（GameMode・RaceAudio 除外で 53 か所 24 ファイル）。
- 確度: 確実
- 直し方の提案: 起動オプションを 1 つの構造体に起動時に読み込み、各モジュールへは値で渡す。試験専用のものは WITH_DEV_AUTOMATION_TESTS か開発ビルド限定で包む。
- ビット一致への影響: 変わらない（読み方の整理のみ）
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルドと既存の試験スクリプト一式）
- 修正の可否: 設計判断が要る（試験フックを製品から外す範囲の決定。変更範囲も広い）

### [LOW] 「唯一の座標変換」SimCoords があるのに、sim→UE の軸入れ替えが各所で手書きされている（つぎはぎ）（ID: A5-5cde-25）
- 場所: ue/Source/RaceSpectator/SimCoords.h:6-10; TrackMesh.cpp:48-49; VenueScene.cpp:18; VenueRoadDetail.cpp:45; VenueFlagPosts.inl:30-31; VenueTracksideProps.inl:9; RaceSurfaceEffects.cpp:267; SimWorker.cpp:157, 183, 202
- 該当箇所: `* The single sim -> UE coordinate conversion (PLAN APP1 §1-6).` / `FVector UePos(const FVector3d& Sim) { return FVector(Sim.X, Sim.Z, Sim.Y) * 100.0; }` / `FVector ToUeCm(const FVector3d& V) { return 100.0 * FVector(V.X, V.Z, V.Y); }` / `const FVector Hit(S.contact_point[0]*100.,S.contact_point[2]*100.,S.contact_point[1]*100.);`
- 何が問題か: 同じ「x, z, y の入れ替えと ×100」を少なくとも 8 か所で別々に書いている。SimCoords.h の「唯一」という説明と食い違う。軸や単位を変える時に漏れが出る。
- 根拠: 上記の行（開き直して確認）。
- 確度: 確実
- 直し方の提案: SimCoords に FVector3d・float[3]・法線（×100 なし）用の関数を足し、各所をそれに置き換える。
- ビット一致への影響: 変わらない（表示のみ。同じ式の置き換え）
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルドと会場の目視）
- 修正の可否: KJPC確認が要る（UE ビルドが要る）

### [LOW] 青山リング専用の判定と配置表が会場コードの各所に写されている（つぎはぎ）（ID: A5-5cde-26）
- 場所: ue/Source/RaceSpectator/VenueFacilities.cpp:177, 203, 566, 751, 762, 922; VenueScene.cpp:358-361; VenueLandscape.inl:236-238; VenuePaddockActivity.cpp:145-158, 378; TrackMesh.cpp:74, 124
- 該当箇所: `FMath::Abs(Track.Length-4139.087)<1. && FMath::Abs(Track.StartFinishS)<.1`（7 か所）/ `const double Stations[]={1105.,2565.,3337.};`（VenueScene）/ `{1105.0,-35.0},{2565.0,-38.0}`（VenueLandscape）/ `constexpr FVignette Posts[] = {{1105.0,-35.0,Orange},{2565.0,-38.0,Trim},{3337.0,-34.0,Blue}};`（VenueFacilities）/ `// Mirrors the yard built in VenueFacilities.cpp` と `YardS0 = 3857.0, YardS1 = 3918.0`（VenuePaddockActivity）/ `TEXT("aoyama_ring.track.json")`, `TEXT("aoyama_ring.pit.json")`（TrackMesh）
- 何が問題か: 「青山リングかどうか」の判定が 7 回、同じ地点の表が 3 回写されている。パドックの置き場は VenueFacilities がピット JSON から作るのに、VenuePaddockActivity は数値で写しを持つ。どれか 1 つを変えると他とずれる。
- 根拠: 上記の行（grep と開き直しで確認）。
- 確度: 確実
- 直し方の提案: 会場固有の値を aoyama_ring.venue.json か 1 つのヘッダにまとめ、判定関数を 1 つにする。パドックの置き場は VenueFacilities の結果を渡す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルドと会場の目視）
- 修正の可否: KJPC確認が要る（UE ビルドが要る。値は変えない整理）

### [LOW] 同じ乱数ハッシュ関数と同じ箱生成ラムダがコピーされている（つぎはぎ）（ID: A5-5cde-27）
- 場所: ue/Source/RaceSpectator/VenueScene.cpp:24-31; VenueRoadDetail.cpp:66-70, 156-165, 240-249; VenueRoadEdge.inl:72-77; RaceDust.cpp:159-163; RaceSurfaceEffects.cpp:20-25
- 該当箇所: `N^=N>>16; N*=0x7feb352du; N^=N>>15; N*=0x846ca68bu; N^=N>>16;`（5 か所）/ `auto Box=[](FStrip& F,const FVector& C,const FVector& Along,const FVector& Across,double HL,double HW,double H0,double H1)`（VenueRoadDetail 内で 2 回、diff で同一を確認）
- 何が問題か: 同じハッシュを名前を変えて（Mix/Unit/Rand/Hash01/MarbleHash）5 回書いている。VenueRoadDetail.cpp では 10 行のラムダが一字一句同じで 2 回ある。
- 根拠: 上記の行。
- 確度: 確実
- 直し方の提案: 共通ヘッダに Mix・Unit01 を置く。Box は無名名前空間の関数にする。乱数列を変えないよう式はそのまま移す。
- ビット一致への影響: 変わらない（表示のみ。式は同じ）
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルド）
- 修正の可否: KJPC確認が要る（UE ビルドが要る）

### [LOW] 観客アニメーションが絵のフレームごとに全頂点・法線を複製し、GPU へ全量を送る（ID: A5-5cde-28）
- 場所: ue/Source/RaceSpectator/VenueCrowdAnimation.cpp:439-500; ue/Source/RaceSpectator/VenueCrowdMesh.cpp:293-298, 438-445
- 該当箇所: `auto NewPose = MakeShared<FVenueCrowdPose, ESPMode::ThreadSafe>(); ... NewPose->Add_GetRef({Section.Index, Section.Base, Section.Normals});` / `ENQUEUE_RENDER_COMMAND(UpdateVenueCrowdPose)(... Proxy->UpdatePose(Cmd, *Pose); });` / `void* Destination = Cmd.LockBuffer(Buffer, 0, Size, RLM_WriteOnly);`
- 何が問題か: 時刻が変わるたび（再生中は毎フレーム）全セクションの Base と Normals を新しい配列に複製し、動く部分を書き換え、全頂点をレンダースレッドでバッファへコピーする。動かない頂点も毎回確保・転送する。
- 根拠: 上記の行。費用試験（VenueCrowdAnimation.cpp:355-382）は 48720 頂点を想定。
- 確度: 要確認（実際の観客数での負荷は KJPC で測る必要がある）
- 直し方の提案: 姿勢配列を 2 本持ち回して再確保をやめる。動く範囲だけを送るか、頂点シェーダ側で揺らす。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（観客の多い視点でのフレーム時間）
- 修正の可否: KJPC確認が要る（UE ビルドと計測が要る）

### [LOW] 設定ファイルのコメントが実際の設定と食い違っている（ID: A5-5cde-29）
- 場所: ue/Config/DefaultEngine.ini:17-18; ue/Config/DefaultInput.ini:3-4
- 該当箇所: `; APP1 M5: the packaged exe opens the race directly (L_Spike + RaceSpectatorGameMode).` の直後が `GameDefaultMap=/Game/Spike/Maps/L_Expanded` / `; The spectator does not drive (PROJECT.md). Phase 0.5 has no interactive` `; input at all — the scene is scripted and captured headlessly.`
- 何が問題か: 既定マップは L_Expanded なのにコメントは L_Spike。アプリは Esc・I などのキー操作と開始メニューを持つ（RaceHud.cpp:833-920）のに、入力設定の冒頭は「入力はまったくない」と書いている。
- 根拠: 上記の行。
- 確度: 確実
- 直し方の提案: コメントだけを現状に合わせて書き直す（設定値は変えない）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない（コメントのみ）
- 修正の可否: 安全に直せる（ini のコメント行だけで、設定値と実行結果は変わらず、差分の目視で検証できる）

### [LOW] プロジェクト名・説明・パッケージ設定が「試作（Spike）・製品ではない・Development」のまま（ID: A5-5cde-30）
- 場所: ue/Config/DefaultGame.ini:10, 12, 21; ue/Config/DefaultEngine.ini:115-116
- 該当箇所: `ProjectName=Realistic Race Spectator Simulator (UE5 Spike)` / `Description=Phase 0.5 feasibility spike. ... Not a product build.` / `BuildConfiguration=PPBC_Development` / AndroidFileServer の SecurityToken 行（値はここに写さない。`bIncludeInShipping=False`）
- 何が問題か: 配布版は Shipping でビルドされている（docs/formula-sprint.md:75「Shippingで」）のに、プロジェクト設定の既定は Development で、説明は「製品ビルドではない」。エディタからのパッケージで既定値を使うと配布と違う構成になる。自動生成のトークンがコミットされている（Shipping には入らない設定）。
- 根拠: 上記の行。
- 確度: 確実（記載の食い違い）。配布手順が ini の既定を使うかは要確認（tools/ue_build の手順がコマンドで構成を指定している可能性がある）
- 直し方の提案: ProjectName・Description を現状に合わせ、BuildConfiguration を配布と同じにするか、配布手順が上書きすることをコメントで明記する。トークン行は削除してよい（エディタが再生成する）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（パッケージ手順とウィンドウ題名などの表示）
- 修正の可否: 設計判断が要る（製品名・既定のビルド構成の決定）

### [INFO] 形状データヘッダが単独で読めず、RoadCarGrid.cpp の途中で特定の順に取り込まれることを前提にしている（ID: A5-5cde-31）
- 場所: ue/Source/RaceSpectator/RoadCarGrid.cpp:20, 40, 405-406, 2475-2477, 2580, 2694-2697; RoadEmblemData.h:9-41; RoadEmblems.h:1-7; RoadCamaroLampPress.inl:1-5; RoadZr1Diffuser.inl:1-4; RoadDb11Mc20Cabin.h:2-15, 309
- 該当箇所: 無名名前空間の中での `#include "RoadGlassSeat.h"`（:40）など / RoadEmblemData.h の `static const FRun ToyotaRuns[]={...};`（内部結合の表、合計約 2 万要素をヘッダに置く）/ RoadEmblems.h と 2 つの .inl に `#pragma once` がない
- 何が問題か: 各ヘッダは FMesh・FShape・Sq などをインクルードせず、RoadCarGrid.cpp の取り込み位置にある定義に頼る。今は 1 つの翻訳単位からだけ取り込まれるので重複定義も二重定義も起きない（grep で確認）が、別の .cpp から取り込むとコンパイルできないか、表が複製される。
- 根拠: 構造のみ確認（数値は見ていない）。エンブレム表 13 種は、宣言の要素数・色数と実際の要素数・最大色番号・幅高さがすべて合うことを python で確認した（不整合はなし）。
- 確度: 確実（構造）。問題になるのは将来の変更時
- 直し方の提案: 先頭にこの前提（RoadCarGrid.cpp 専用）をコメントで明記し、`#pragma once` を揃える。表は `inline constexpr` にする。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE ビルド）
- 修正の可否: KJPC確認が要る（UE ビルドが要る）

## 確認したが指摘にしなかったもの（参考）
- 絶対パスの決め打ち（C:\AI\... など）: 担当 135 ファイルに grep で該当なし（HANDOFF.md など文書にはある）。
- 表示側がシミュレーション結果を書き換える箇所: 見つからなかった（汚れ・アフターファイアは SimWorker が出力だけから計算。各効果は記録を読むだけ）。
- 形状ヘッダの多重定義: Road*Art 系はすべて RoadCarGrid.cpp だけが取り込み、二重定義なし。RoadSportRoster.h は inline constexpr で複数取り込みでも問題なし。
- VenueTracksideSites.h のカメラ表は assets/tracks/aoyama_ring.cameras.json と 17 件すべて一致（python で照合）。
- RoadEmblems の Spots[13]/Brand[13] は FamilyCount=13 と一致。FormedScuttle・TopSample・ToeReturn など GT3Cockpit の格子添字は範囲内。
- ue/Config の DirectoriesToAlwaysCook は実行時 LoadObject の参照先を覆う（/Game/Spike/CabinSurfaces のみ未登録だが、M_GT3CabinStable が無いときの予備経路）。
