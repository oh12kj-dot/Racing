# 接触とペナルティ — 第6段 重点最終確認（2026-12-28）

KJ 23:12:18「推奨：重点確認で最終段へ」承認。Stage5 master/origin/remote 8e0d8e90 同期済（tree e08ca783）、製品の既定OFFと既存desktopは変更しない。KJが承認した重点方式は全seed・指定長走群の省略であり、不実施を合格扱いしない。第6段の作業専用枝。

## 証拠の再利用

- Stage2: 43件fixture、3クラス120秒のON/OFF計6走行、補助物理checksumは各完全一致（F5C 7b5d43aba7b73dd5, G5C 9b2b97c7845df6a3, R5C 1073cf6429bfed70）。代表全周Road seed42 ON 24/24、DNF0、37500tick、接触・車両・順序待機0。記録40件、時系列107、真接触16件・1361substep・734車tick。旧近接推測誤相手/見落とし28車tick。独立CSV再構成とwrench bit同値PASS。
- Stage3: 純粋裁定・順位等12、FFI境界1、snapshot fail-closed1。24確定接触の個別裁定KJ承認（警告4、無処分20、加算0）。GT3再裁定、実行直接、同条件Stage2 CSVのrulings/penalties SHA完全一致。長走を繰り返さない。
- Stage4/5: 独立再監査APPROVED WITH NOTES、ABI7/8/9のsuffix/容量/seek/正常seal/表示時刻、実CSV80views/3警告/8完了、発話制限、終端待ち/重複なし、音声checkerの正負fixture PASS。UE既存PCH読取のみ構文合格、製品UE実機確認とは別。
- 新Kokoro 30素材6,804,284B、48k/mono/PCM16/日英字幕一致。既存Chatterbox bank-3500-mx manifestを読み取り、全3500＋30参照が存在し重複名・cue衝突なし。物理WAVコピーなしの論理結合manifest 1,284,227B。Chatterbox重みキャッシュなしで新音声再発声はしていない。完全bank配布・実機音声は未確認。

## 最新公式固定7 product digest

元 tools/check/product_digest に --stewards オプションを追加した診断のみ。既定設定/seed/300tick間隔car_statusと末尾passesのハッシュは元通り。ONでは毎300tickのcontact_observation_status成功・実進行tick一致を追加確認し、CSV無しでI/Oを抑制。過去OFF7は同じ期待値7/7（Stage1、別source）およびsnapshot全7の証拠を再利用する。現在新OFF7走行はしない。ON7は全件独立検証（max4並列、10分batch、初回不一致で停止）。結果 **7/7 PASS、batch 429.86秒（7分10秒）、build48.01秒、全件exit 0。** 独立の7固定公式値完全一致。ログ/summaryは target/penalty-20261228/stage6-digests。4並列実行時間は性能判定には使わない。

| Case | tick | digest | 秒 | events | views | rulings | sanctions | pending contact/vehicle/ordered |
|---|---:|---|---:|---:|---:|---:|---:|---|
| app5 | 30000 | 5f5cc0c2b0dd4b36 | 205.35 | 26 | 56 | 2 | 1 | 0/0/0 |
| road_rain | 30000 | 38708450a70f5cc7 | 226.21 | 35 | 78 | 6 | 1 | 0/0/0 |
| road | 30000 | 83f69e2f3cd1e5c3 | 243.06 | 41 | 110 | 14 | 2 | 0/0/0 |
| legacy | 9000 | de2849f867ef4b10 | 40.48 | 52 | 104 | 0 | 0 | 0/0/0 |
| gt3_8 | 48000 | 130f260a9f708cb8 | 288.56 | 54 | 115 | 4 | 1 | 0/0/0 |
| gt3_5_rain | 30000 | 2d7ef968ea1da21b | 203.39 | 35 | 85 | 9 | 2 | 0/0/0 |
| gt3_5 | 30000 | 4a4eba39f26b7bcc | 203.18 | 30 | 67 | 4 | 0 | 0/0/0 |

合計 events 273、views 615、rulings 39、sanctions 7、未決定は全7件0。sanctionsは警告と加算の合計で、今回のログは規則別内訳・秒数を別に出していない。件数平均の契約を判定しない。

## 実機・性能・その他の未確認

- 元計画の性能中央値+1%/HUD p95+0.1msは未確認。Stage2短い単回はONが10.59〜16.38%短かったが中央値性能の合格とは扱わない。第6段公式digestは並列なので性能ベンチではない。
- UEの実Content/Intermediate/BinariesとDLLは専用枝に存在せず、canonical ContentはReparsePoint。標準Build/UATは既定LocalAppData UnrealBuildTool/DDCを使用することが既存worktree文書にも明記。-UserDir/-abslog runtime指定だけではEditor/UBT/UAT/DDCのプロジェクト外書込みを全て防止できない。外部書込み例外の許可もないため実行しない。巨大アセット複製・旧desktop差し替えも行わない。実機英日画像、音声と字幕、終端発話、公式順位/シリーズ得点、HUD・実機負荷は未確認。
- Stage6全3クラス5周各8 seeds、GT3/Road8周各4、雨各2、走行v2双方の全比較、GT3/Road実実況5周各2、native/WASM新同値は重点方式で未実施。接触平均、警告平均・規則別件数の全母数合格は未確認。現在seed/設定の判定を変えたり作為的な処分を発生させない。
- ペナルティONでの途中再開は契約§8の必須事項だが、別担当のowner codec実装まで現行fail-closed（ON restore拒否）。この枝は保存状態を無断変更しない。
- CLAUDE.md §5.7の正式順位の一文は存在（110行）。ユーザーが承認するまで製品既定ON・配布・desktop更新なし。Stage6の段末で報告停止。


Independent review: official ON 7/7 approved, local report/diagnostic commit permitted. Stage4 CI at 593cb21b full and UE structure success confirmed by coordinating agent; Stage5 8e0d8e90 CI is separately tracked.

Cleanup: removed only generated product_digest executable, PDB and .d (3,724,996 bytes logical file lengths; shared hardlinked build caches may retain disk allocation). No external paths, prior evidence, or dependency caches deleted. Retained logs and batch recipe, source, all CSV/audio and verification manifests.

## 追記：第6段の実機確認（2026-12-28 23:34〜23:54）

KJが今回のみUE標準ログ・キャッシュのプロジェクト外書込みを許可。別担当snapshotのsource/重点gate独立監査承認済み local d9ef273c を専用penalty枝にmerge 0de68d15/tree351cf16c（strict ON owner checkpointは別報告06-incident-snapshot-proof.md）。master/origin 8e0d8e90未変更。

### 実際のパッケージ

1回目: 日本語worktreeでsim-ffi release offline 31.58秒成功、preflight/content合格、UE package45.88秒のMSVC C1083で停止。失敗2件のUBT PCH RSPはUTF8 BOM無し・日本語の/Fp、実際のディレクトリは存在するのに文字化けしたパスを作れなかった。ソースのコンパイルエラーとは異なる。KJ承認範囲の根因解消としてASCII専用worktreeで1回の別方式を実施。detached exact 0de68d15、両PCH /Fpが全ASCIIで実生成成功、C++ Shipping+Editor build/cook/stage/package成功、404.78秒。パッケージ1,119,742,723 bytes、3530全素材参照存在、sim_ffi SHA256 4b6f6e81625c8209d69d3760e4db0abc9a24ce0e28df88156f2d885422cd69d2 は既ビルドと独立Python照合一致。Windows PowerShellのGet-FileHashコマンド未認識警告があったが、独立SHAで補完。UEによるAndroidFileServer SecurityToken自動生成1行だけでSOURCE_COMMITは0de68d15-dirty（AndroidFileServer非Shipping）。値は保存報告/commitしない。clean製品配布とは扱わない。NoMirror。Racing/build/wt-penalty-validation-20261228/target/app1/package_Shipping_95f282463dea4e329caeaff29cfac429。共有Content 1234 filesは前後0差異。元bank manifest SHA ea2b0525f44aaa34dde7b28f80a53cd2890bfbe731c2fab40d5afb9d039c70f3 不変。旧デスクトップ・ショートカット未変更。

### 対象実機

初回起動は誤ってlegacy -SimAppLaps経路を使用し、33.38秒 exit0だが成果なし。ソースの明示ペナルティ条件にconfigured spectator race必須を確認し、承認された1回の引数補正で正規version1 JSON（GT3 auto 24台 5周 clear contact_damage true seed文字列42 series true）と -SimAppRaceSetup / -SimAppPenalties を指定。新規UserDir/abslog/音声/HUD/series/スクリーンショットは全て専用target/penalty-validation/runtime-setup。1回の本番Shipping実行205.30秒 exit0、5周結果、series.txt全24車の公式positionが1〜24の一意な並び・DNF欄全0（SeriesStore.hの符号化定義照合）、正常にシリーズ保存。

- frame5281 (87.5s) で #6/#9/#7 の INV/審議が黄で表示。同一映像のframe4500 (75s) に戻すと該当印が無くなる。日時/映像と審議の時刻境界・未来漏洩無しを実画像で確認。
- 最初のチェッカー frame26134 (435.6s): RESULT PENDING / 結果確認中、23台走行継続、#4 +5s 印。最終frame28309 (471.8s): OFFICIAL RESULT / 正式結果、#4旗順P2→正式P3 (+5s)、#5旗順P3→正式P2。シリーズ表#5 18点/#4 15点、series.txtに実保存されたrace行の#4正式3/#5正式2一致。5秒加算の実例はこの実走の自然発生であり閾値変更はしていない。
- 実音声: 48kHz stereo PCM16 24.4897秒、非無音、通常英語実況4 call、日英字幕が実画面に表示。実voice_steward_config enabled1 hide0、事実29（例 ID26 threshold tick4617、warning decision_tick5216 available tick5217）。accepted steward calls 0、official winner voice 0。画面車は該当責任車でなかったためこの短区間では専用審議/処分発話の再生は確認できない。Said0を成功発話と扱わない。実trace validate_stewards PASS。音声用新Chatterbox再発声未実施。全素材同梱はPASS。容量異常/旧DLL実起動/NoPenalties OFF画像/HUD p95/正式負荷中央値は未確認。実機ON/OFF公式7の既存重点結果は別証拠。
- 画像: m3_warning.png, m3_rewind.png, m3_provisional.png, m3_final.png（UI目視確認）、m3_final_hold.png等は保存。mix.wav/voice.txt/hud.txt/series.txt、launch.json/JSON、元失敗ログ・成功ログは保持。正式結果写真等は個人Libraryへ送付済み。

追加実走や再ビルドはしない。製品既定ON・masterへの追加統合・clean配布/desktop更新は承認待ち。生成SecurityTokenは非公開・未コミット。


### 実機音声が該当Said0だった根拠（録画のtraceのみ）

発話窓4500..5640のon-air切替は #21 → #21/#19 → #12/#10 → #23/#20、ObjectIdなし。接触審議対象集合 #6/#7/#9/#14/#15/#16/#22/#24 とは交差0。警告公開 ID26 tick5217 #7、ID28 5514 #9、ID30 5587 #16 もすべてoffscreen。普通の実況4 clipsのbusy区間4515–4762, 4811–4964, 5251–5459, 5611–5775は一部重なるが、そもそも画面必要条件が成立していない。最終のframe26134では勝者#1が映るが未seal、frame28309ではsealとLIVE保持5秒を確認したが映像は#3で#1は映らず。eligibleな裁定・公式勝者発話は今回発生していない。契約の画面制限と一致し、無根拠の発話無し。実声の正例は未確認。手動selectはIsManualにより放送モードOFFなので検証代替にできない。今後自動directorの該当車選択場面またはDirectorAsksの画面要求改善が候補。追加実行は行っていない。

実機負荷の参考値：voice_vis の音声中update dt 584件、中央値10.325ms/p95 14.81ms（通常updateを含む値でHUD単体ではない）。audio_generate 2258件、中央値0.3936ms/p95 0.7007ms。OFF同条件対照なし、HUD p95 +0.1ms・tickrate +1%の正式合否は未確認。

## 追記：KJ承認の裁定実況カメラ連携（2026-12-28 23:57以降）

KJ「推奨：カメラと裁定実況を連携」承認。前回実機証拠の3docsは456cfb00に固定。表示対象と裁定対象の交差0という根本原因に、既存DirectorAsksに公開済み事件だけの非urgent自然cut要求を接続（40891b0b、独立監査APPROVED WITH NOTES）。同事件phase一度/最大8要求/12秒期限/元の45秒以内、通常の接触・追い抜き・旗・ピット優先と映像一致、通常裁定NoPenalties/seek/manual/replay抑制を維持。公式終端のみ正規seal・同frame・実mixer空きに限定した正しい勝者カメラを要求し、走行tickを進めない。pure CameraIntent/FinalOffer、実CSV80 views/3警告/8完了と公開前/表示外/素材なし/同事件再要求負例、voice checker、UE構文7件+監査修正2件、構造275 filesエラー0警告0（既存waiver1）PASS。

### 同一実機1本だけ（再buildもこの1回のみ）

ASCII warm worktreeは旧自動SecurityToken1行を復元してclean 40891b0b/tree eb101313から増分Shipping build/package 183.18秒成功。新package 1,119,749,379 bytes、3530全素材・Rust DLL既ビルドSHA4b6f6e81...d69d2一致。UE自動生成のtoken1行でpackage markerは-dirtyのため検証限定。既存canonical素材は1234 files/0差分、旧音声manifest SHA不変。元token値は非公開・commitせず実機終了後ASCII tracked sourceも復元clean。

同一GT3 seed42/24台/5周/penalties/contact damage ON/series、短1x 75〜110s＋同一録画の終端確認を1回のみ（204.36秒 exit0）。新しい全seed/長走反復なし。実voice traceで3 camera intents、ID30警告を実際に発話（cue203 tick6435 car16 air16, known5587/fact5586、呼出しcall:12）。当該cueの実画面visibility trace 248/248 #16表示1、真の声と日英字幕を実画面 m3_decision_108.png で目視。追加優先割り込みをしないため87.5sの既存追い抜き画面が保たれ、108sには責任車カメラと「A warning has now been recorded. / 警告が記録されました。」が実際に出た。実音声mixを31.70〜34.95秒の3.25秒のみ切り出したwarning-actual-excerpt.wavは実機音声であり合成単独素材ではない。実trace validate_stewards PASS。series保存は旧検証と同一公式順#4 2→3（5秒）、#5 3→2、全24順位一意/DNF0。画像・音声抜粋個人Libraryへ送付済み。

終端frame28309は#3から公式#1へ実cutされ、m3_official_voice.pngに#1実映像・正式結果・series点。だが公式勝者Said0、trace reason8 (voice_drop mode=2 kind=96 tick=28309 car=1): 画面外ではなく、通常PlaySpeechの過去24 simulation ticksのSettledが最終静止frameで進まないことが追加根因。封印済み終端CastWinnerのみ、既存FinalOfferの実表示0.4秒/実quiet1.2秒・同frame/ライブ/実R1画面を private FParts で内部SpeechOffAirへ明示し再確認する最小修正。未seal/画面外/他cue/通常履歴は従来拒否、最終Saidの一回制を維持。新しいビルド/実機再走はKJ指示により実施しない。pure negative/実CSV fixture PASS、修正対象SpeechPlay/SpeechRace /Zs PASS、構造275/0/0、最終独立監査APPROVED WITH NOTES。修正後公式勝者の実発話は未確認、次の製品配布用buildの確認項目。審議実声・5/10秒実声の正例も今回は未確認（警告のみ実Said1）。

### 短い独立負荷比較（別担当、同一ABI9 DLL）

GT3 60sim秒をON/OFF交互3ペア（6/6、約2分）、全24台走行状態完全一致。処理時間OFF中央値17.79秒、ON18.14秒（約+1.97%）；CPU時間17.77→18.06秒（約+1.63%）、最大メモリ66.8→85.7MB（+18.9MB）。契約+1%基準には届いていない短期結果。正式な多数試行やHUD描画/FPSは未測定で、ONの無負荷を主張しない。正式性能や資格検証の追加実行はせずユーザー判断へ。

整理：今回のstandalone exe/obj 1,090,695 bytes論理削除、元失敗と成功runの画像・音声/trace/series/manifest/log・パッケージ保全、>1GB中間cache/アーカイブは無断で消さない。ASCII worktree自動SecurityToken1行のみ復元（非公開、元source clean、既生成packageの-dirty provenanceは維持）。master/origin/既存desktop未変更、製品既定OFF。追加実行無し。

### Desktop shortcut: garage / test drive mode scope (KJ 2026-12-29 00:25 JST)
Desktop master 9c5119f0 had both feature switches requested on every launch; the garage uses the legacy path and was rejected as an unsupported spectator setup. Effective requests now derive per fresh race input from global switch && !garage && !playerDrive, for both steward and persona. Normal configured spectator races remain enabled, legacy direct spectator ON remains rejected, and incompatible ABI remains fail-closed. Garage and driving travel create a new GameMode; returning to menu uses absolute OpenLevel with only SpectatorMenuReturned=1, so mode flags do not persist. Settings/shortcut flags remain unchanged. Standalone C++ fixture covers spectator→garage→test-drive→spectator and legacy/partial ABI negative controls, 80 real GT3 views/3 warnings also PASS; RaceStartup MSVC /Zs PASS and structure 275/0 errors/0 warnings (one pre-existing waiver). Independent source review found no blocking issues. Actual package/menu validation recorded separately at release.

### Race start screen and feature preferences (KJ 2026-12-29 00:31–00:35 JST)
The two independent settings are optional boolean fields `driver_personality` and `penalties` within the existing v1 race setup. Missing fields use launch defaults (both ON in the Desktop shortcut); explicit false overrides those defaults. A click immediately saves just the changed feature, leaving other last/slot values intact. An old retained slot with a missing field carries over the current preference; explicit slot values are used. Explicit saved setups, worker ABI creation, persona seating/series roster and actual speech trace derive from the same effective choices; garage/test drive continue to have both disabled. Penalty toggle changes each race's rules, not the existing points from previous series rounds; roster-change restart rules for personality remain. LastRaceSetup records the actual effective features. All six persona type labels use the existing English names regardless of subtitle language. Start menu sections separate class/field size, distance/pits, weather/damage, simulation features and race mode before start/setup/garage. Settings groups retain all IDs, keys and operations, put surround under sound and passenger sway under camera. Existing v1 old settings and unknown keys are preserved. 13 changed UE translation units MSVC /Zs passed, final two revised units rechecked, structure 275 files/0 errors/0 warnings (one pre-existing waiver); independent source review approved. Native setup test includes four combinations, explicit OFF over ON launch defaults, saved/reloaded options, and real UI button click checks; actual package/runtime status is recorded in the release proof.
