# Racing コード全体監査と修正の報告（2026-12-21）

監査プロンプト `docs/audit/AUDIT-PROMPT.md`（PR #77）を、KJ の指示どおり段階 0〜9 を止まらずに実行し、続けて「修正可能なものは全て修正（つぎはぎも）」の指示で直した結果です。実行はクラウド（Linux、4 コア）で、KJPC ではありません。

## 1. 結論

- 対象は GitHub の master `abd3c6a0`（2026-12-21 22:46 JST）。追跡ファイル 1,067 本のうち、コードは全部読み、文書は参照だけを照合した（§2）。
- 指摘は計 260 件（CRITICAL 1、HIGH 18、MEDIUM 81、LOW 143、INFO 17）。重複をまとめると HIGH は 14 件。
- そのうち 96 件をブランチ `audit-fixes-2026-12-21` で直した（CRITICAL 1、HIGH 9、MEDIUM 26、LOW 59、INFO 1。HIGH のうち 2 件は CI 側・文書側だけの部分的な対処）。凍結クレート `sim-vehicle` / `sim-driver` は 1 行も変えていない。
- **シミュレーションの結果は変わっていない**: 製品プリセット 7 種（GT 混走 5 周、GT3 拡張 5 周・8 周・雨、市販車 晴・雨、旧基準）の 300 tick ごとの状態とパス記録のハッシュが、修正前後で全部一致した（`digests-before.txt` / `digests-after.txt`。GT3 5 周は 2 回走らせて同じ値）。
- 残る重大なものは、どれも「結果が変わる」「凍結クレート」「方針」のどれかで、KJ の判断が要る（§6）。

## 2. 読了率（`manifest.csv`）

| 段階 | 本数 | 行数 | 状態 |
|---|---|---|---|
| 1 土台のクレート | 76 | 25,374 | 読了 75・構造のみ 1（Cargo.lock） |
| 2 sim-driver（凍結） | 55 | 48,306 | 全部読了 |
| 3 sim-core / sim-session | 131 | 53,522 | 全部読了 |
| 4 sim-ffi / sim-wasm | 24 | 8,875 | 全部読了 |
| 5 UE C++ | 141 | 49,348 | 読了 109・構造のみ 32（Road*Art 系の形状ヘッダ、数値表） |
| 6 ツール | 175 | 25,448 | 読了 156・部分 13（Blender の幾何生成 7 本など、数式本体は未精読）・構造のみ 6 |
| 7 CI | 2 | 261 | 読了 |
| 8 文書・資産 | 463 | 93,603 | 読了 16（ルート md 等）・参照のみ確認 255（docs の md）・構造のみ 31・対象外 129（画像・音声・csv）・部分 2・未読 30（docs/evidence の証拠スクリプト・diff・json） |

コード（段階 1〜7）は 604 本のうち 591 本を全部、13 本を部分的に読んだ。未読は docs 配下の証拠ファイル 30 本だけ。

## 3. 重大度の高い指摘（重複をまとめた 15 件）と対処

| 重大度 | 内容 | 場所 | 対処 |
|---|---|---|---|
| CRITICAL | 周回の折り返し計算が `wrap_s` / `signed_delta_s` を通らず各所で手書き（不変条件 6） | sim-track `pit.rs`・`venue.rs`、sim-race `blue_flag.rs`・`pit.rs`、sim-line `lib.rs` | **直した**（A1-1-24）。`sim_math::wrap_periodic` / `signed_delta_periodic` に一本化し、`Track::wrap_s` もそれを呼ぶ。旧式とのビット一致テスト付き。ただし「進んだか」の判定（`state.rs:280,313`、`pit.rs:535`）は直すと結果が変わりうるので残した |
| HIGH | `Corridor::widened` / `Trajectory::derived` がステーション数を数え直し、刻みによっては範囲外で panic | sim-line `corridor.rs:135`、`trajectory.rs:128` | **直した**（A1-1-18、回帰テスト付き） |
| HIGH | `sim_race_*` の読み出し 14 関数が `catch_unwind` なし（panic で UE ごと落ちる） | sim-ffi `lib.rs:975` ほか | **直した**（A4-4-01、14 関数とも panic を捕まえるテスト付き） |
| HIGH | `clean_workspaces.py` の prune が、作ったばかりのワークツリーやブランチの無いコミットを消しうる | `tools/clean_workspaces.py` | **直した**（A6-67-08/09/10、一時 git リポジトリのテスト 8 件） |
| HIGH | `reflect_to_desktop.ps1` がワークツリー作成の失敗を見ず、本体チェックアウトで merge/push しうる。robocopy が無期限に再試行 | `tools/ue_build/reflect_to_desktop.ps1`、`package_app.ps1` | **直した（KJPC 未確認）**（A6-67-01/02/03）。クラウドに PowerShell が無く、構文チェックも実行もしていない |
| HIGH | `#[ignore]` 149 件のうち 146 件が CI で一度も回らない | `.github/workflows/ci.yml` | **一部直した**（A7-67-01）。「必ず実行」とある 2 本を週次に追加 |
| HIGH | sim-driver の超越関数の直接呼び出しが既知 3 件から 18 件に増え、CI が見ていない | sim-driver `driver.rs:2092`、`engagement.rs:1561`、`decision/hazard/eye.rs:480` ほか | **CI 側だけ**（A2-2ab-01/A2-2cd-18）。18 件を超えたら落ちる検査を追加。本体の置き換えは凍結解除とダイジェストの取り直しが要る |
| HIGH | 製品の結果が環境変数 `RACING_EXPERIMENTAL_GREEN_PREP` / `RACING_BRISK_PIT` / `RACING_TEAM_PITS` で変わり、同じ変数を sim-session と sim-driver が逆の既定で読む | sim-session `lib.rs:1369,1389,1414`、sim-driver `green_preparation.rs:51-58` | **文書化だけ**（`docs/environment-switches.md`）。設定構造体に移すには FFI と UE の受け渡しを決める必要がある |
| HIGH | 製品セッションの停止リタイアが 60 s（3600 tick）のまま。テスト側は 11/21 に 120 s へ直している | sim-session `lib.rs:234`、`pb2_scratch/runner.rs:111` | **直さない**（結果が変わる。KJ の判断） |
| HIGH | 製品配線とテスト配線の一致を見る試験が `#[ignore]` 1 本で、製品プリセットを通らない。長時間ゲートも製品構成を通らない | `pb2_acceptance.rs:1795`、`grid_spawn.rs`、`perf_budget.rs` | **一部**: 製品の GT3 設定で FFI とセッションのビット一致を見る既定テストを追加（A7-67-03） |
| HIGH | S/F の跨ぎ判定が 3 通りあり規則が違う。周回数が 2 系統（World と LapTimer） | sim-track `lap.rs:27`、sim-race `lap_timer.rs:261`、`blue_flag.rs:525` | **直さない**（設計判断。結果が変わりうる） |
| HIGH | `start_finish_s ≠ 0` のトラックで順位と積算距離が壊れる（今の青山は 0 なので表に出ない） | sim-race `classification.rs:185,222`、sim-core `world.rs:2189` | **直さない**（設計判断） |
| HIGH | 側方クリアランスで自車だけ走行線基準・他車は接線基準（市販車以外） | sim-driver `driver.rs:1503-1512` | **直さない**（凍結クレート、GT3/Formula の結果が変わる） |
| HIGH | sim-driver が環境変数を OnceLock でプロセス全体に固定 | sim-driver `green_preparation.rs:51-63` | **直さない**（凍結クレート） |

ほかに、ビルドを止める既存の問題: `cargo clippy --workspace` が凍結クレートの `ownership.rs:541`（`steps != steps`、常に偽）で止まる（A2-2ab-27）。

## 4. 修正の中身（ブランチ `audit-fixes-2026-12-21`、master からの差分）

- **Rust 土台（sim-math / sim-track / sim-line / sim-race）**: 折り返しの一本化、panic の芽、`PitLaneDef::is_valid` の検査、5 秒停止の浮動小数の完全一致比較、tick の引き算、二重定義の余裕 150 s、固定点ループの複製の統合、凍結クレートの `effective_mu` との比較テスト、古い文書。壁時計で合否を決めるテスト 7 本は既定の並列実行から外し、基準は変えずに週次の単独実行へ移した。
- **sim-core / sim-session**: NaN でソートが壊れない比較（有限値の並びはビット単位で同じ）、製品ライブラリが `SIM_POOL_SPIN` を読まないように、プールと直列の一致を見る短いテスト、テスト用フックを製品ビルドから外す、呼ばれない Stage C ランナー（1,014 行）とハッシュ照合の削除、毎 tick の環境変数読み出しをループ外へ、黙って合格する試験を失敗に、理由の無い ignore に理由、名前どおりでない試験の改名、archive の README 統合。
- **FFI / WASM**: 14 関数の `catch_unwind`、エラー文字列の更新漏れ、`&'static str` の寿命の嘘、ヘッダの古い説明（ヘッダは再生成しヘッダ一致テストを通した）、Linux の共有ライブラリで `sim_race_*` を一往復するスモーク、製品の GT3 設定の一致テスト、README。
- **ツール・CI**: prune の安全性、配布テストの音声バンク fixture、許容件数の一本化、digest-check がダイジェストの無いレースを「一致」と言わないように、決め打ちパスの上書き（既定は同じ）、UTF-8 指定、`test-fast.py` の時間切れと同名ターゲットの上書き。CI に、sim-core/sim-session/sim-ffi/sim-wasm の禁止メソッド検査（`--lib`）、sim-driver の件数検査、Python の単体テスト、リポジトリ内で完結するずれ検出 6 本と C++ 単体テスト 2 本、週次の追加ゲートと壁時計予算テストを足した。
- **文書**: HANDOFF の矛盾する行に git で確かめた事実か「要確認」を注記（元の文は削っていない）、既知の失敗テストを TODO に登録、ARCHITECTURE.md / PROJECT.md を実装に合わせた、消えたタグの代わりの取り出し方、存在しないパス・オプションの記述、`.gitignore`、重複 CSV 5 本の削除、結果を変える環境変数の一覧 `docs/environment-switches.md`。
- **UE C++（ビルド未確認）**: 毎フレーム起動オプションを読む 4 か所を BeginPlay で一度だけ読む形に、車 id と配列添字の取り違え、FFI の書き込み数の検査、範囲検査、初期化子、重複した表の一本化、読み飛ばした音声ファイルの Warning ログ、ini のコメント行（設定値は不変）。17 ファイル、15 コミット。

## 5. 確かめたこと

- `cargo build --release --workspace` と `python3 -I tools/test-fast.py`（ワークスペースの全テスト）を、修正前と修正後で回した（結果は PR の本文と `00-baseline.md`）。修正前は 1,167 合格・1 失敗（既知の `paired_handover_keeps_a_real_shoulder_open`）。
- 製品プリセット 7 種のダイジェストが修正前後で一致（§1）。
- Python の単体テスト（tools 37 件、tools/ue_build 5 件）、ヘッダ一致テスト、`--check-timed`、配布の preflight、ci.yml の YAML 構文。
- **確かめられなかったこと**: UE のビルドと実行（クラウドに UE が無い）、PowerShell スクリプトの実行（pwsh が無い）、Windows の DLL、wasm32 のビルド、GitHub Actions 上の CI の初回実行、`#[ignore]` の長時間テストの大半、KJPC のローカル master と GitHub の差。

## 6. KJ に決めてほしいこと（直す順の提案つき）

効果が大きく壊す心配が小さい順です。

1. **停止リタイア 60 s → 120 s**（A3-3ab-01）。テスト側の理由（砂利で絡んだ車が記録なしで止まる）を製品にも入れるか。変わるのは停止した車が出たレースだけ。凍結クレートに触れない。KJPC での画面確認は不要（クラウドで比べられる）。
2. **環境変数を設定構造体へ**（A3-3ab-02）。sim-session 側は凍結外。sim-driver の OnceLock を外すには凍結解除が要る。既定どおりならダイジェストは変わらない。
3. **sim-driver の超越関数 18 件を DetMath へ**、`ownership.rs:541` の常に偽の条件の削除（A2-2ab-01/27、A2-2cd-18）。凍結解除とダイジェストの取り直しが要る。WASM との一致が確かになる。
4. **S/F 跨ぎ判定の統一と周回数の一本化**（A1-1-25）、**`start_finish_s ≠ 0` の順位**（A1-1-26）。後退跨ぎがあったレースでは周回数が変わる。
5. **太陽の色が全プリセットで純黄 (1,1,0)**（A5-5cde-01、`ClearSkyAppearance.h:37-56` の単位の取り違え）。直すと見た目が変わるので KJPC で見比べが要る。
6. **`-SimAppVenueWalls` の扱い**（A5-5cde-23）。ショートカット以外から起動すると壁も会場も開始メニューも無い別物になる。既定にするか。
7. **起動オプション 152 種の整理、自己テスト・QA フックの Shipping ガード、GameMode（.cpp 6,694 行）の分割**（A5-5ab-01/02/03）。UE のビルドと画面確認が要る。
8. **`cargo fmt` の全体適用**（差分 129 ファイル、うち凍結クレート 611 か所）と CI での確認。
9. 参照の無いスクリプト 12 本・動かない診断 4 本の削除（A6-67-22/23）、master に取り込み済みのリモートブランチ 119 本の削除（`branches.csv`）。

## 7. 前回の監査（2026-12-13）の残り 5〜9

- 5 スイッチ配線の散らばりと環境変数: **残る**。setter 52 個、Driver への呼び出し 77 か所（A3-3ab-04）、UE の起動オプション 152 種・26 ファイル（A5-5ab-01、A5-5cde-24）。環境変数は文書化した。
- 6 テストと本体の配線の二重化: **残り、ずれが出ていた**（停止リタイア 3600/7200、A3-3ab-01。手写しの配線 A3-3ab-07）。製品 GT3 設定の一致テストを足した。
- 7 GameMode の肥大: **悪化**（.cpp 4,344 → 6,694 行）。
- 8 FFI と WASM の二重の出口: **残る**（A4-4-03）。
- 9 CI lint の対象外: **一部解消**。sim-core 等 4 クレートのライブラリを禁止メソッド検査に入れ、sim-driver は件数の上限で増加だけを止めた。

## 8. ファイル

- `findings-<担当>.md`（指摘の本文。修正の可否つき）、`reads-<担当>.csv`（担当ごとの読了記録）、`manifest.csv`（全 1,067 本の台帳）、`branches.csv`（リモートブランチ 639 本。消していない）、`00-baseline.md`（段階 0 の測定）、`digests-before.txt` / `digests-after.txt`、`audit_digest.rs.txt`（ダイジェストを取った一時プログラム。cargo の example としては置いていない）。
- 秘密情報: 追跡ファイルと履歴に API キー・トークン・秘密鍵は見つからなかった。`ue/Config/DefaultEngine.ini` に UE が生成する Android File Server の SecurityToken が 1 つある（値はどこにも書き写していない。公開リポジトリなので、使っていなければ消すかどうかは KJ の判断）。
