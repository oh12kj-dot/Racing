# 段階 0: 準備と基準の測定（2026-12-21、クラウドで実行）

## 対象
- GitHub の master `abd3c6a0c91c343195d06c247b591c8247c35e89`（2026-12-21 22:46 JST「Merge remote-tracking branch 'origin/master'」）。
- KJPC ではなくクラウド（Linux, 4 コア）で、GitHub から新しく複製したチェックアウトを監査用の作業ツリーとして使った。KJPC のローカル master と GitHub の差は**確かめられていない**（クラウドから KJPC は見えない）。クローン直後の `git rev-list --left-right --count master...origin/master` は `0 0`。
- 監査プロンプトの `git worktree add build/audit-20261221` は、このクローン自体が他のセッションと共有されない新しい作業ツリーなので省略した。成果物は同じく `target/audit-20261221/` に置いた。
- 追跡ファイル 1,067 本。リモートブランチ 639 本（うち master に取り込み済み 119 本）。`git status` は空。

## コマンドの結果
| コマンド | 結果 | 時間 |
|---|---|---|
| `python3 -I tools/clean_workspaces.py check`（`py` は Linux に無いので `python3`） | 0 FAIL, 0 WARN（クラウドには dist も build も無いため、意味のある検査ではない） | 0.2 s |
| `cargo build --release --workspace` | 成功 | 23 s（依存のビルドの後） |
| `python3 -I tools/test-fast.py`（-j 2） | 84 バイナリ＋doc-test: **合格 1,167 / 失敗 1 / ignore 149**。失敗は既知の `sim-session` `launch_shoulder::paired_handover_keeps_a_real_shoulder_open`（`hard contact while releasing car 6 at 1245`）で、今も再現する | ビルド 553 s＋実行 299 s（計 14 分 13 秒） |
| `cargo clippy --workspace --all-targets --release -- -A clippy::all -D clippy::disallowed_methods` | 失敗。sim-driver に 18 件（driver.rs 2、engagement.rs 3、hot_wide.rs 1、decision/hazard/eye.rs 5、launch_line/merge_choice.rs 2、launch_line/passing_release.rs 5）。sim-driver で止まるので、警告扱い（`-W`）で全体を数え直すと、テスト・examples を含めて計 71 件（sim-core tests 31・examples 4、sim-session examples 13・tests 3、sim-driver src 18、ほか bake_lines 1 など）。製品のライブラリ（src）で違反があるのは sim-driver だけ | 約 2 分 |
| `cargo clippy --workspace --all-targets --release` | **失敗**。凍結クレート sim-driver の `ownership.rs:541`（`steps != steps`、`clippy::eq_op` は既定で deny）でコンパイルが止まり、依存側は lint されない。`-W clippy::eq_op` で続けると警告はおおよそ sim-core 135、sim-driver 80、sim-session 38、sim-vehicle 6、sim-track 5、sim-race 4、sim-line 3（さらに `sim-core` tests の `bake_lines.rs:421`・`blue_flag_stage_c/runner.rs:749` の「回らないループ」が deny で止まる） | 数分 |
| `cargo fmt --all -- --check` | 差分のあるファイル 129 本・1,334 か所（sim-driver 580、sim-core 444、sim-session 167、sim-ffi 45、sim-vehicle 31、sim-race 25、sim-line 20、sim-track 11、sim-math 6、sim-wasm 5） | 数秒 |
| `python3 -I tools/test-fast.py --check-timed` | `TIMED in sync: 11 targets` | 数秒 |
| `python3 -I tools/ue_build/distribution.py preflight` | `distribution preflight: OK` | 数秒 |
| `python3 -m compileall -q tools gf`（キャッシュは /tmp） | 成功。`tools/ue_build/test_distribution.py:83` に SyntaxWarning（`'\s'` の無効なエスケープ）1 件 | 数秒 |
| UE ビルド | **しない**（クラウドに UE が無い。GPU も無い） | - |
| `#[ignore]` の長時間テスト | 回さない。属性としての `#[ignore]` は 149 件（`git grep "#\[ignore"` は doc コメントを含めて 164 件）。一覧は findings-67.md の付録 | - |

## 製品プリセットのダイジェスト（監査の追加、修正前後の比較用）
- `crates/sim-session/examples/audit_digest.rs`（監査用の一時ファイル、コミットしない）で、`Pb2Config::app`（5 周）、`app_gt3`（5・8 周、雨）、`app_road`（晴・雨）、`Pb2Config::default`（旧基準）を種 `0x6C0A0051` で走らせ、300 tick ごとの `car_status` と追い抜きの記録をハッシュした。修正前の値は `digests-before.txt`、修正後は `digests-after.txt`（全一致）。
