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
