# 段階 8 担当8: 文書とコードの食い違い / .gitignore・大きな追跡ファイル・生成物

対象コミット: master abd3c6a0（= origin/master）。秘密情報とブランチは親が担当（ここでは扱わない）。
確かめ方: ルートの md 9 本と assets の README 2 本は全文を読み、書かれたパス・関数名・起動オプション・コマンドを `git ls-files` / `git grep` で照合。docs/ 413 本は /tmp/a8/docrefs.py・bare.py（python3 -I）でパス・`--example`・`--test`・`-SimApp*` 参照を機械抽出（パス付き 728 件＋素のファイル名 495 件）して存在しないものだけを拾った。

---

### [MEDIUM] HANDOFF の配布・統合・push 状態が同じ件で互いに矛盾している（前回監査の指摘2の再発）（ID: A8-8-01）
- 場所: HANDOFF.md:1-5, 14, 182, 205, 219（ショートカット先） / HANDOFF.md:41, 42, 47, 51（`fix/broadcast-improvements-d3`） / HANDOFF.md:149, 360-367（`t3/isolate-spectator-render-load`） / HANDOFF.md:14, 100, 151, 212（push 未実施） / HANDOFF.md:192, 358（push の方針） / HANDOFF.md:20, 28（フォトリアル配布）
- 該当箇所:
  - 2行: 「Desktop shortcut points to `.../dist/RaceSpectator-f4e954eb/RaceSpectator.exe` ... deployed source `f4e954eb...`」（ファイル先頭、表題 `# HANDOFF.md — 現在状態` より前）
  - 14行: 「デスクトップのショートカットを `dist/RaceSpectator`（引数 `-SimAppVenueWalls` 維持）へ切替済み。旧ショートカット先 `RaceSpectator-1f8dbdfd` はそのまま残置。GitHub push は未実施（ローカル master `9a3bfd92` まで）。」
  - 182行: 「現行ショートカットは `dist/RaceSpectator`（正規ビルド、master `57a6010a`…）」
  - 41行: 「`dist/RaceSpectator` = `3c048e1f`、master 統合・push 済み。内容: 放送改善 1〜7（`fix/broadcast-improvements-d3`）」／42行: 「項目1〜7は…コミット済み…master 統合と配布版への反映は未実施。」／47・51行: 「（…ブランチ `fix/broadcast-improvements-d3`、未コミット）」「未コミットの変更: `RaceDirector.h/.cpp`…」
  - 149行: 「`t3/isolate-spectator-render-load` を master へ統合（`aa45073a`）」／360行: 「観客専用描画経路（2026-12-16、受け入れ済み・master 未統合）」、367行: 「次: master への統合（ユーザー指示待ち）。」
  - 192行: 「For every verified change, commit and push to GitHub master」／358行: 「作業ブランチ `claude/app1-g0`…push しない。」
  - 20行: 「`b3ccc6d6`（第1弾）、続いて `7cca7eeb`（第2弾＋master）を…`dist/RaceSpectator` へ反映済み」／28行: 「全車種が対象。完成画像を共有するまで配布版に反映しない。」
- 何が問題か: 同じブランチ・同じ配布について「未コミット／コミット済み未統合／統合・push 済み」、「未統合（次は統合）／統合済み」、「push しない／必ず push」が並び、ファイル冒頭の英語節は後から書かれた 14 行目の内容（ショートカット切替）より古い状態を「現在」として示している。新しいセッションは冒頭から読むため、誤ったショートカット先・統合状態を前提に作業しうる。
- 根拠: `git merge-base --is-ancestor` で `9a3bfd92`・`c12fe7d2`・`7836f9c9`・`3c048e1f`・`aa45073a`・`57a6010a`・`f4e954eb` はすべて origin/master（abd3c6a0）に含まれる＝「push 未実施」の記述（14/100/151行）は現在は事実でない。origin の `t3/isolate-spectator-render-load`・`fix/broadcast-improvements-d3`・`claude/cleanup-20261213`・`claude/app1-g0` も master に取り込み済み。1-5行は 29556d6c（2026-12-20 17:35）で、14行は 678e2a45（同 22:04）で書かれた（`git log -L`）。`reflect_to_desktop.ps1:45` は `git push . HEAD:master`（ローカル）だけで GitHub へは push しないため、192行の方針と手順書（26行）も食い違う。
- 確度: 確実（git で照合）
- 直し方の提案: 冒頭に日付つきの「現在状態」1 節（ショートカット先・dist の SOURCE_COMMIT・master と GitHub の差・既知の失敗）だけを置き、各作業節の「未コミット/未統合/push 未実施」を取り消し線＋訂正日で直す。1-5 行の英語節は該当作業節へ移す。358 行の Git 節は削除か現行方針に置換。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（実際のショートカット先と `dist/RaceSpectator/SOURCE_COMMIT.txt` の値）
- 修正の可否: 安全に直せる（文書のみ。ただし「現在のショートカット先」の値は KJPC で確かめてから書く）

### [MEDIUM] 既知の失敗テストが「all tests must pass」と矛盾したまま、TODO に載っていない（ID: A8-8-02）
- 場所: CLAUDE.md:10、HANDOFF.md:12-13, 41, 60、TODO.md（記載なし）、crates/sim-session/tests/launch_shoulder.rs:7-12
- 該当箇所: CLAUDE.md:10「`cargo test --release      # all tests must pass`」／HANDOFF.md:13「既知の失敗: `paired_handover_keeps_a_real_shoulder_open`（変更前同一HEADで再現確認済みの既存失敗）。」／HANDOFF.md:93, 113, 121, 149「`cargo test --release` 全合格」（12/16〜12/18）
- 何が問題か: 12/19 以降の 3 件の作業で同じ release テストの失敗を「既存」として受け入れているが、CLAUDE.md の合格条件・CLAUDE.md §4「緩めた基準は…明記」と TODO のどちらにも課題として登録されていない。HANDOFF には「全合格」と「この1件だけ失敗」が日付順でなく混在し、今どちらなのか読めない。
- 根拠: テストは `#[cfg_attr(debug_assertions, ignore = ...)]` で release でのみ走る（launch_shoulder.rs:7-12、2026-12-16 追加 61e1e63c/1dcc7db8）。TODO.md は 2026-12-13 更新のままで `paired_handover` の語が無い（grep 0 件）。CI は `tools/test-fast.py` と個別テストのみで、このテストを含むか未確認。
- 確度: 可能性高（失敗そのものはクラウドでは cargo を回さないため未再現）
- 直し方の提案: TODO に「既知の失敗」節を作り、テスト名・失敗メッセージ（`hard contact while releasing car 6 at 1245`）・初出コミット・扱い（修正 or 期待値見直し）を書く。HANDOFF の冒頭「現在状態」に 1 行で集約。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（`cargo test --release -p sim-session --test launch_shoulder` の現状）
- 修正の可否: 安全に直せる（文書のみ。テスト自体の修正は設計判断が要る）

### [MEDIUM] ARCHITECTURE.md が実装と大きく乖離（存在しない境界型・誤った依存グラフ・「実装未着手」）（ID: A8-8-03）
- 場所: ARCHITECTURE.md:6, 39, 44-75, 375-406；PROJECT.md:3, 151；TESTING.md:154
- 該当箇所: ARCHITECTURE.md:6「Status: **設計確定 / 実装未着手**（Phase 0）」／39「Presentation は毎フレーム `WorldSnapshot`…を受け取り」／395「### WorldSnapshot（唯一の境界）」／74「`sim-ffi  -> sim-core          sim-wasm -> sim-core`」／PROJECT.md:151「検証: `determinism_test` が…」
- 何が問題か: 「唯一の境界」とされる `WorldSnapshot`・`RaceSnapshot`・`WeatherState`・`SimEvent`・`PerceivedWorld`・`TimingSystem`・`StrategyAI` はどこにも定義が無い。crate 一覧に `sim-session` が無く、ルート `tests/` は存在しない。依存グラフも実際と違う（sim-line は sim-vehicle に依存、sim-core は sim-race に非依存、sim-ffi/sim-wasm は sim-session を含む 6〜8 crate に依存）。PROJECT.md の `determinism_test`、`RaceSeed -> DriverSeed -> StreamSeed` も該当する名前が無い。TESTING.md §9 の完了条件「`ARCHITECTURE.md` が実装と一致している」を満たしていない。
- 根拠: `git grep -nE "(struct|enum|class|type) WorldSnapshot\b"` 0 件（他の型も同様、`CarSnapshot` は sim-race/src/state.rs:84 のみ）。`crates/*/Cargo.toml` の [dependencies] を照合。`git ls-files tests/` 0 件。ADR-0009 で `Engagement` 共有オブジェクトは `EngagementBelief` に置換済みだが §7 は旧記述のまま（ADR 側は注記あり）。
- 確度: 確実
- 直し方の提案: ARCHITECTURE.md の §2 crate 表・依存グラフを Cargo.toml から書き直し、§10 は実際の境界（sim-ffi の POD 群／`FSimRecording`）に改め、未実装の設計は「予定」と明記。Status と Last updated を更新。PROJECT.md §7 の検証名を実在のテスト名に。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（文書のみ）

### [MEDIUM] 「UE 側 C++ は薄く」「巨大 GameManager 禁止」が実態（約 4.9 万行、GameMode 6,694 行）と矛盾（ID: A8-8-04）
- 場所: DECISIONS.md:279-280（ADR-0004 決定 6）、ARCHITECTURE.md:465、ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp（6,694 行）＋ .h（590 行）
- 該当箇所: DECISIONS.md:271「Decision — UE5 Code-First 運用制約（違反はレビューで HIGH）」、279「6. **UE 側の C++ は薄く保つ。**…UE C++ は「Snapshot を受け取って描画状態に反映する」だけに限定する」／ARCHITECTURE.md:463-465「禁止アンチパターン（レビューで CRITICAL 判定）1. 巨大な `GameManager` / `RaceManager` / `MainController` への責務集中」
- 何が問題か: 実装は ue/Source の cpp/h/inl が計 48,980 行、GameMode 1 クラスにカメラ・ディレクター連携・ガレージ・HUD キー・露出等が集まっている（HANDOFF.md:37, 68, 92 の記述どおり）。文書上は HIGH/CRITICAL 扱いの状態が、ADR の更新も例外の記録もなく続いている。
- 根拠: `git ls-files ue/Source | grep -E "\.(cpp|h|inl)$" | xargs wc -l`、`wc -l RaceSpectatorGameMode.cpp`。ADR-0004 以降に方針を改めた ADR は無い（DECISIONS.md 全文を確認）。
- 確度: 確実（行数）。責務集中の中身の評価は段階 5 の担当。
- 直し方の提案: 方針を現状に合わせて ADR を改訂する（UE 側に演出ロジックを置くことを認め、上限や分割方針を決める）か、GameMode の分割計画を TODO に起票する。どちらにするかは設計判断。
- ビット一致への影響: 変わらない（文書）／分割するなら不明
- 凍結クレート: 触れない
- KJPC での確認: 分割する場合は要る（UE ビルドと画面確認）
- 修正の可否: 設計判断が要る（方針の選択）

### [MEDIUM] エンジン・言語変更の承認者が CLAUDE.md と PROJECT.md で逆（ID: A8-8-05）
- 場所: CLAUDE.md:26-41、PROJECT.md:178, 185-193
- 該当箇所: CLAUDE.md:29「- Engine / 言語 / 主要フレームワークの変更」（Opus の承認が必須の一覧）、41「この技術判断に通常の人間承認は不要。」／PROJECT.md:178「Final approval on Engine / Language / Goal changes | **Human**」、187-190「以下は Opus 単独で実行してはならない。- Game Engine の選定 / 変更 - Programming Language の変更」
- 何が問題か: 同じ種類の変更について、一方は「Opus が承認、人間承認は不要」、他方は「人間の最終承認が必要、Opus 単独は不可」。CLAUDE.md §4 の自律実行規則と組み合わさると、エンジン変更のような不可逆な判断を人間に確認しないまま進める解釈が成り立つ。
- 根拠: 両ファイルの該当行。DECISIONS.md:90, 95（PLAN.md:95）では言語・エンジン選定は「人間承認を必須」とされ、PROJECT.md 側と一致する。
- 確度: 確実（文書どうし）
- 直し方の提案: どちらを正とするかを KJ が決め、もう一方を合わせる（ADR の記録では人間承認が前提）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 設計判断が要る（運用ルールの選択は KJ の判断）

### [MEDIUM] 実車名・メーカーのロゴを製品データに入れているが、ADR-0006 の IP 方針が更新されていない（ID: A8-8-06）
- 場所: DECISIONS.md:388-397, 422；assets/vehicles/road_db11.spec.json・road_mc20.spec.json・road_zr1.spec.json（`name`）；ue/Source/RaceSpectator/RoadEmblems.h:69, 71；tools/gen_emblems.py:1, 12-16；assets/vehicles/README.md:3-13
- 該当箇所: DECISIONS.md:393「**禁止**: 実在チーム名 / 実在ドライバー名 / スポンサーロゴ / 特定チームのリバリー配色 / 実在サーキットの名称 を、そのまま製品へ含めること」、422「- IP リスクがない」／RoadEmblems.h:69「// 4 Cayman: crest on the lid, PORSCHE across the tail strip」、71「// 6 GT-R: GT-R badge…」／gen_emblems.py:12「"Toyota":   ("refs/logos/Toyota_carlogo.png", ...」
- 何が問題か: ROAD クラスは `Road Aston Martin DB11 AMR`・`Road Maserati MC20`・`Road Corvette ZR1 ZTK` などの実名と、ロゴ画像から変換したエンブレムを製品に含める。ADR-0006（ACCEPTED）は「すべてオリジナル」「IP リスクがない」を前提にしたままで、方針を変えた ADR や記録が無い。assets/vehicles/README.md も 27 本中 4 本（gt_proto_a〜d、すべて架空）しか説明していない。リポジトリは公開されている。
- 根拠: 車両 spec の `name` を python3 -I で列挙。`git grep` で ADR-0017 以降・IP 方針の改訂は無し。docs/road-class.md に IP/商標の記述なし（grep）。
- 確度: 確実（文書と実データの食い違いとして）。法的な可否はこの監査の範囲外。
- 直し方の提案: KJ の方針（実名・実ロゴを使うか）を ADR として記録し、ADR-0006 の IP Policy と assets/vehicles/README.md を更新する。使わない方針なら名称・エンブレムを架空化する。
- ビット一致への影響: 変わらない（名称・見た目のみ。spec_hash は `VehicleParams` の Debug 由来なので name を変えると変わる可能性があり要確認）
- 凍結クレート: 触れない
- KJPC での確認: 架空化する場合は要る（見た目）
- 修正の可否: 設計判断が要る（KJ の方針決定）

### [MEDIUM] 削除済み文書の復元先として書かれたタグ `pre-cleanup-2026-11-25` が GitHub に存在しない（ID: A8-8-07）
- 場所: DECISIONS.md:3、HANDOFF.md:215, 330；docs/ 内の削除済み参照（下記）
- 該当箇所: DECISIONS.md:3「本文やコードの注釈が指す文書で `docs/` に無いものは、タグ `pre-cleanup-2026-11-25` にある（`git show pre-cleanup-2026-11-25:docs/<名前>`）。」
- 何が問題か: `git ls-remote --tags origin` は 0 件で、クローンからはこの手順で復元できない。docs/ には存在しない参照が多数ある（例: docs/interaction-model.md〔DECISIONS.md:707〕、docs/phase-6b-results.md〔phase-6b-pit-procedure.md:3 ほか 4 か所〕、docs/phase-6a-fixtures-results-run2.md〔DECISIONS.md:750〕、docs/phase-4-blue-flag-body-results.md〔DECISIONS.md:651〕、docs/evidence/phase-6a・6b・6c・sim-speedup・overtaking-v2 の各ファイル約 50 件、tools/speedup/*.sh/py、tools/overtaking_step1.py 等）。
- 根拠: `git ls-remote --tags origin`（出力なし）。削除は `40150f77`（2026-11-25「cleanup: remove finished result documents…」）で、`git cat-file -e 40150f77^:docs/interaction-model.md` 等で親コミット `14aeedad` から取り出せることを確認。
- 確度: 確実（GitHub 側）。KJPC のローカルにタグがあるかは未確認。
- 直し方の提案: DECISIONS.md:3・HANDOFF.md:215, 330 に「タグが無い場合は `git show 40150f77^:<path>`」と併記する（またはタグを push。push は KJ の判断）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（`git tag -l pre-cleanup-2026-11-25` がローカルにあるか）
- 修正の可否: 安全に直せる（文書への併記のみ）

### [LOW] HANDOFF・docs の手順が存在しないパス・消えた仕組みを指している（ID: A8-8-08）
- 場所と該当箇所:
  - HANDOFF.md:231「計測の道具: `crates/sim-session/examples/battle_attr.rs`（`battle_attr from to [end_s]`…）」→ 実体は `crates/sim-session/examples/archive/battle_attr.rs`、archive/README.md:4-6「these files no longer build. Cargo does not compile files in this folder」。docs/attack-defence-contract.md:103 も同じ。
  - HANDOFF.md:220「`docs/evidence/gt3-contact/comparison-120s.json` と同ディレクトリの `compare.py`」→ 実体は `tools/diagnostics/gt3-contact/compare.py`（596c0cd7「dedup gt3-contact compare」で移動、HANDOFF は未更新）。
  - HANDOFF.md:238「評価は `run_m4.ps1 -Director v0|v1` で行い」・tools/ue_build/run_m4.ps1:11「`[string]$Director = "",   # v0 | v1`」→ 236行「旧版 v0 の切り替えは 2026-12-13 に削除」、ue/Source に `SimAppDirector=` の解析が無い（`git grep` 0 件、`SimAppDirectorTest` のみ）。渡しても無視される。
  - HANDOFF.md:212「作業ブランチ `claude/cleanup-20261213` から削除（未 push。master に入るまでは未確定）」→ origin の同ブランチは master に取り込み済み。
  - HANDOFF.md:76「（ブランチ `feat/driver-bios` の `34314a50`、未統合）」→ ClearSkyAppearance.h:3 は既に `#include "RaceSpectator.h"`。
  - DECISIONS.md:572「`ue/Source/RaceSpectatorRuntime/`」→ 実体は `ue/Source/RaceSpectator/`。
  - docs/race-spectator-frame-pacing.md:20「`-SimAppLegacyPartTransforms` is an A/B switch only.」→ ue/Source に無い。
  - docs/desktop-pit-formats.md:24「sim_race_pit_entry_laps is an additive exported query」→ HANDOFF.md:211 で削除済み、sim_ffi.h に 0 件。
  - TESTING.md:28, 115-117「`cargo bench`」→ ベンチ対象（`[[bench]]`/criterion）はリポジトリに無い。
  - assets/tracks/README.md:147「ファイルサイズ | 79.6 KB」→ 実測 76,850 B。同 README は frames/cameras/pit/venue の 4 ファイルを説明していない。
- 何が問題か: 手順どおりに実行すると失敗するか、効かない引数を渡す。
- 根拠: 各項目に記載（`git ls-files`・`git grep`・`wc -c`）。
- 確度: 確実
- 直し方の提案: 各行を現行のパス・状態に直す（battle_attr は「archive、ビルド不可、履歴から」と注記）。run_m4.ps1 の `-Director` は削除するか、v1 以外を拒否する。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: run_m4.ps1 を変える場合のみ要る（PowerShell 5.1 での実行）
- 修正の可否: 安全に直せる（文書の行）。run_m4.ps1 の変更は KJPC確認が要る

### [LOW] 素の `python` を使う記述が CLAUDE.md の「`py` を使う」と矛盾（ID: A8-8-09）
- 場所: .claude/launch.json:6、HANDOFF.md:334、assets/vehicles/README.md:19
- 該当箇所: launch.json:6「"runtimeExecutable": "python",」／HANDOFF.md:334「テスト: `python -I tools/test-fast.py`（約 3 分）」／CLAUDE.md:6「素の `python` はWindowsAppsスタブを掴む場合があるため `py` を使う」、HANDOFF.md:179「素の `python` がWindowsAppsスタブ（exit 9009）になった」
- 何が問題か: KJPC では `python` が exit 9009 のスタブになる環境と記録されているのに、プレビュー設定と手順書が `python` を呼ぶ。engineering-view の起動が失敗しうる。
- 根拠: 上記の各行。
- 確度: 可能性高（KJPC の PATH 次第）
- 直し方の提案: 文書は `py -I`（Windows）と書く。launch.json は `py` に変えるか、`python` が使える前提をコメントで明記。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（launch.json を `py` にした場合のプレビュー起動）
- 修正の可否: 文書は安全に直せる／launch.json は KJPC確認が要る

### [LOW] .gitignore の重複・不足と古い説明（ID: A8-8-10）
- 場所: .gitignore:4, 19-20, 27-29, 33
- 該当箇所: 4「dist/」と 33「/dist/」が重複。19-20「ue/ 以下はすべて Config/*.ini + *.uproject + tools/ue_python/*.py から再構築できる」
- 何が問題か: (1) `dist/` が二重。(2) 説明は ue/Source・ue/Shaders が追跡されている現状と合わない。(3) ルートの `refs/`（tools/gen_emblems.py:12-16 が読む実車ロゴ画像、HANDOFF.md:18 の写真置き場）・`gf/`（docs/overtaking-v3-realistic.md・TODO.md:52 が指す実行ログ置き場）・`.claude/settings.local.json` が無視されていない。公開リポジトリで `git add -A` すると第三者の写真・ロゴ画像やローカル設定が入る。(4) 27-29 行「ADR-0006『100% テキストから再生成可能』」に対し、ue/Config/DefaultGame.ini:35 が `/Game/FacilityPrototype/...` を常時クックし、VenueFacilities.cpp:842 が読むが、それを生成するスクリプトは tools/ に無い（`git grep FacilityPrototype` は ini と cpp のみ）。
- 根拠: .gitignore 全 33 行を読了、`git grep`。
- 確度: 確実（(3) の実害は KJPC の未追跡ファイル次第）
- 直し方の提案: 33 行の重複を削除、`/refs/`・`/gf/`・`.claude/settings.local.json` を追加、19-20 行の説明を更新。FacilityPrototype は生成スクリプトが無いことを HANDOFF に明記（または試作フラグとクック指定を外す）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（追加する無視パターンが KJPC で追跡中・必要なファイルを隠さないか `git status --ignored` で確認）
- 修正の可否: 安全に直せる（重複削除と無視パターンの追加。追跡済みファイルには影響しない）

### [MEDIUM] 生成物 aoyama_ring.frames.json（14.8 MB、追跡ファイル最大）の道路面と再生成結果の一致を見るテストが無い（ID: A8-8-11）
- 場所: assets/tracks/aoyama_ring.frames.json（14,770,805 B）、crates/sim-track/examples/track_frames.rs:1-5、crates/sim-track/tests/venue.rs:85-110
- 該当箇所: track_frames.rs:1-3「dumps the track's own geometry frames for the UE app's road mesh, so the drawn surface is exactly the surface the cars drive on (`ground_frame_at`…)」／venue.rs:94-104 は `venue_barriers` の件数・先頭の id/side/stations だけを比較
- 何が問題か: UE の路面メッシュ（TrackMesh.cpp、HANDOFF.md:281）はこのファイルから作られるが、`frames` 配列（s・位置・横・法線・幅・曲率）と `Track::ground_frame_at` の現行出力を突き合わせるテストが無い。sim-track の幾何を変えても古い frames.json のまま気づけず、描画面と走行面がずれうる。
- 根拠: `git grep '"frames"\]'` 等で frames 配列を読むテストは 0 件。frames.json の最終更新は fa11bfee（2026-12-12）、sim-track/src はその後 049dc1f2（2026-12-16、pit.rs のみ）で変更。
- 確度: 可能性高（現時点でずれているかは cargo を回していないため未確認）
- 直し方の提案: sim-track のテストに、frames.json の `length`・`start_finish_s` と数十点の `frames` 行を `ground_frame_at` と許容誤差 1e-6 で比べる検査を足す（読むだけのテスト）。
- ビット一致への影響: 変わらない（テスト追加のみ）
- 凍結クレート: 触れない
- KJPC での確認: 要らない（cargo test で確認可能）
- 修正の可否: 安全に直せる

### [LOW] docs/ と gf/ に同一内容の重複ファイル・場当たりの作業ファイルが残っている（ID: A8-8-12）
- 場所: docs/road-metrology/calibrated-views/{R35_held_pose,R35_held_obs,R35_held_tri,4s_ortho,4s_held_pose}.csv と docs/road-metrology/{r35-cameras,r35-observations,r35-points-cm,4s-points-cm,4s-cameras}.csv（5 組がバイト一致）；gf/sum_rrow.py；crates/sim-session/examples/archive/README.md と README.txt
- 該当箇所: archive/README.txt:1-3「Archived one-off diagnostic examples (zero references in HANDOFF/TODO/docs at archive time)… copy back to examples/ to reuse.」／archive/README.md:4-6「these files no longer build… Use git history (before the removal commit) to run them.」
- 何が問題か: 同じ CSV が 2 か所にあり片方だけ直すとずれる（参照は r35-rebuild.md と calibrated-views/README.md が別々の側を指す）。gf/ は 2026-12-12 の統合コミット 616f9767 で stdout ログ群と一緒に入り、2026-12-13 の前回監査対応 596c0cd7（「untrack gf stdout logs」）でログだけ外されて `sum_rrow.py` が取り残された。どこからも参照されない一回限りの集計スクリプト。archive の README 2 本は「コピーすれば使える」「もうビルドできない」と矛盾し、battle_attr は HANDOFF から参照されている。
- 根拠: `git ls-files -s` の blob ハッシュ重複、`git grep sum_rrow` 0 件、`git log -- gf`。
- 確度: 確実
- 直し方の提案: 重複 CSV は片方に寄せ参照を 1 本化、gf/sum_rrow.py は削除か tools/ へ移して用途を書く、archive の README は 1 本に統合。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（ただし CSV 片寄せは参照元の文書も直すこと）

### [LOW] 「ラップ処理は wrap_s に一本化」に対し wrap_s の実装が 2 系統ある（ID: A8-8-13）
- 場所: CLAUDE.md（§5 不変条件 6）、crates/sim-line/src/lib.rs:90-94、crates/sim-math/src/spline.rs:493-…、crates/sim-track/src/track.rs:475-477
- 該当箇所: sim-line/src/lib.rs:90「fn wrap_s(&self, s: f64) -> f64 {」93「sim_math::util::rem_euclid_fast(s, self.length)」／sim-math/src/spline.rs:493-496「pub fn wrap_s(&self, s: f64) -> f64 { if !s.is_finite() { return 0.0; }」
- 何が問題か: sim-track は sim-math に委譲しているが、sim-line は独自の私的 `wrap_s` を持ち、非有限値の扱い（sim-math は 0.0、sim-line は rem_euclid_fast の結果）や開いた曲線の扱いが異なる。文書の「一本化」と食い違う。
- 根拠: 3 ファイルの該当行。
- 確度: 確実（実装の差）。実害（NaN が来る経路）は段階 1 の担当で要確認。
- 直し方の提案: 段階 1 の指摘と統合して判断。sim-line の速度最適化（docs/sim-speedup.md O1）を残すなら CLAUDE.md に例外として書く。
- ビット一致への影響: 不明（統合すると変わる可能性）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 設計判断が要る（ビット一致を動かしうる）

### [INFO] 追跡ファイルの規模と大きなファイル（ID: A8-8-14）
- 場所: リポジトリ全体
- 内容: 追跡 1,067 本（git ls-files）・計 約 67.0 MB。1 MB 超は 13 本: assets/tracks/aoyama_ring.frames.json（14.8 MB、生成物だが UE が読むため意図的に追跡）と docs/evidence/trackside-furniture/images/*.png 12 本（各 1.05〜1.29 MB）。docs/evidence 全体で 41.8 MB（camera-sightline 19.7 MB、trackside-furniture 17.5 MB、car-livery 4.5 MB）＝リポジトリの約 6 割が画面証拠画像。ビルド出力（exe/dll/lib/pdb/obj/uasset/umap/glb/fbx/mp4/zip）・ログ（*.log/*.stdout）・キャッシュ（__pycache__/*.pyc）の追跡は 0 件。wav は assets/audio の 3 本（各 約130 KB、CC0 のクレジットあり）のみ。
- 根拠: `git ls-files -z | xargs -0 du -b`、拡張子での `git ls-files | grep`。
- 確度: 確実
- 直し方の提案: 証拠画像は今後増えるので、JPEG 化か Git LFS、あるいは古い証拠を削除する方針を決める（KJ の判断）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 設計判断が要る（保存方針）

### [INFO] docs/ の参照照合の結果（ID: A8-8-15）
- 場所: docs/ 413 本（md 227、csv 66、png 40、txt 30、jpg 20、py 12、json 7、diff 6、ps1 4、rs 1）
- 内容: md/txt 259 本からパス付き参照 728 件・`--example`/`--test`/`-SimApp*` を抽出し、存在しないもの 112 件（crate 相対の正しいパスを除く）。内訳: 2026-11-25 の整理（40150f77）で消した結果文書・evidence・ツールへの参照が大半（A8-8-07）、gf/*.stdout・gf/*_registered.txt（未追跡の作業ログ）23 件、2026-12-13 に消した D1/A2 の src/test（defence.rs、defence_cover.rs）、存在しない起動オプション 1 件（A8-8-08）。素のファイル名参照 495 件中 10 件が実在しない（atk.sh、c2.sh、hw.sh など一回限りの作業スクリプト）。ルート md の `-SimApp*` 24 種はすべて ue/Source に実在。
- 根拠: /tmp/a8/docrefs.py、/tmp/a8/bare.py（python3 -I）の出力。
- 確度: 確実
- 直し方の提案: A8-8-07 の併記で大半は辿れるようになる。gf/ のログは「未追跡・KJPC にのみ存在」と docs 側に注記。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（文書の注記）
