# Realistic Race Spectator Simulator

**まず `HANDOFF.md` を読むこと。**
現在地・実装済み API・環境・次作業・既知の落とし穴はそこから確認し、他の文書は必要なものだけ開く。

- AI のセッションは本体のフォルダでブランチを切り替えず、`tools/worktree/new_worktree.ps1` で作った作業フォルダで作業する（[docs/worktrees.md](docs/worktrees.md)）。
- セッション開始時に `py -I tools/clean_workspaces.py check` を実行し、FAIL があれば作業前に容量を是正する（保持規則の正本は [docs/retention.md](docs/retention.md)。素の `python` はWindowsAppsスタブを掴む場合があるため `py` を使う）。
- QA候補は `target/app1/package_Shipping_*` アーカイブに置く。`dist/` への名前付き手動ミラーは禁止（保持は現行ショートカット先＋ロールバック＋正規の3個まで）。クリーンな作業ツリーはセッション終了時に除去する（ブランチ参照は残る）。

```bash
cargo test --release      # all tests must pass
```

既知の失敗テストは [TODO.md の「既知の失敗テスト」](TODO.md#既知の失敗テスト) に登録する。登録されていても合格扱いにはしない（基準は「all tests must pass」のまま）。結果を報告するときは、失敗したテスト名と、それが登録済みの既知の失敗かどうかを明記する。

このファイルはグローバル `~/.claude/CLAUDE.md` を補強する。
モデル運用、reasoning effort、subagent、evidence-first debugging、review、handoff、usage efficiency、continuous execution の共通規則はグローバル規則に従う。
ここでは Racing 固有の設計境界・承認ゲート・不変条件・環境制約だけを定義する。

## 1. Project Objective

プレイヤーは運転せず**観戦**する。
目標は「実際のモータースポーツ中継に見え、よく見ると各 AI が本当にレースをしている」こと。
映像品質とレース挙動のどちらか一方だけを優先しない。

## 2. Project-Specific Design Authority

通常の実装・テスト・デバッグはグローバル規則どおり Sonnet が担当する。
非自明な behavior change や design boundary では、グローバル規則どおり Opus の Design Contract を先に確定する。

次は **Opus の明示的な設計判断 / 承認が必須**:
- Engine / 言語 / 主要フレームワークの変更
- 物理アーキテクチャの重大変更
- `crates/sim-vehicle/**` または `crates/sim-driver/**` の凍結解除・意味的変更
- CRITICAL 原則に触れる変更
- correctness / determinism / simulation integrity を左右する重大変更
- 複数サブシステムの契約を変える変更

Sonnet はこれらを自己承認しない。
Opus へ渡す内容は、対象、理由、影響範囲、現行契約、候補、検証計画、必要な evidence に絞る。
Opus の結論は `APPROVED / APPROVED WITH NOTES / REJECTED` のいずれかとする。
REJECTED なら Sonnet は勝手に代替設計へ進まず、承認済み境界内で再設計する。

この技術判断に通常の人間承認は不要。
人間への確認条件はグローバル規則に従う。

## 3. Implementation Contract

Sonnet へ実装タスクを渡すときは `TODO.md` の `# NEXT SONNET TASK` を全文渡す。
`IMPORTANT IMPLEMENTATION CONTRACT` がある場合は省略しない。

通常の局所変更は次で完了できる:
`Sonnet implement -> targeted verification -> Sonnet self-review -> commit`

次の場合は実装・自動検証後に **1回の bounded Opus audit** を必須とする:
- Section 2 の Opus 必須ゲートに該当
- 重要リリース
- ユーザーが独立監査を明示要求
- グローバル規則上、高リスク review が必要

Opus へ渡す evidence package:
- relevant diff
- acceptance criteria / `# NEXT SONNET TASK`
- affected files / contracts
- test / build / lint / runtime evidence
- unresolved risks / specific review question

Opus に repository 全体の再探索、routine tests、routine fixes をさせない。
通常の finding は `Opus finding -> Sonnet fix -> Sonnet verification` で完了する。
Opus recheck は blocking / CRITICAL / frozen-area / architecture-sensitive finding の修正確認が本当に必要な場合だけ行う。

## 4. Autonomous Execution

通常の技術判断・実装・テスト・修正・commit は人間承認を待たず進める。
milestone、test成功、commit、Opus audit完了、HANDOFF更新、TODO完了、phase boundary は停止条件ではない。

1タスク完了後は `TODO.md` / `HANDOFF.md` / current Design Contract を確認し、既に許可された範囲に次の明確な作業があれば自動継続する。

「進めてよいですか」「この方針でよいですか」「変更してよいですか」のような routine technical approval を求めない。
明示的なユーザー要件を変更する必要がある場合や、不可逆な外部操作など、グローバル規則が要求する場合だけ確認する。

### 不合格時の進め方（stop rule、ユーザー指示 2026-11-07）

事前登録した確認が不合格でも、**修正するかどうかをユーザーに聞かない**。何回目の不合格でも同じ。
- 不合格のたびに run を止め、原因の evidence を取り、Opus が次の修正を決めて事前登録してから再実行する。
- 同じ契約で2回不合格になったら、次のパッチの前に Opus が設計全体を見直す。
- 修正が凍結クレートや契約の範囲外に及ぶ場合も、Section 2 の Opus ゲートで判断し、ユーザーに戻さない。
- 結果は報告する。不合格、緩めた基準、未解決は報告と結果文書に明記する。

次はこの規則でも**ユーザーに確認する**:
- 合格基準を緩める、または不合格の行を残したまま受け入れる。
- 明示的なユーザー要件を変える。
- 次にどのフェーズ・機能へ進むかを決める（TODO / HANDOFF に決定済みの場合を除く）。

各契約の「failure 2 はユーザーへ戻す」という記述は、この規則で置き換える。

## 5. CRITICAL Simulation Invariants

以下への違反は CRITICAL:

1. AI は Transform / Position / Velocity を直接書き換えない。
   出力可能なのは `steering / throttle / brake / gear / clutch / drs` のみ。
2. Lap Time を乱数生成して順位を決めない。結果は Tick の積み重ねから創発させる。
3. 乱数は「結果」ではなく「原因」に作用させる。
4. Simulation Core は Rendering / UI / Camera を知らない。
5. 固定タイムステップのみ。グローバル乱数・時刻依存乱数は禁止。
6. トラック上の位置は Waypoint index ではなく連続量 `s`（弧長[m]）。
   ラップ処理は `wrap_s` / `signed_delta_s` / `detect_lap_crossing` に一本化する。
7. 順位は `(laps_completed, s)` の辞書順のみで決める。ここでの `s` は S/F ラインからの前進距離
   （`distance_from_start_finish`。S/F が 0 のコースでは弧長 `s` と同じ）。ワールド距離で並べない。
8. `VehicleState` を `Vehicle::step()` 以外から書き換えない。

これらに関わる bug fix でも、グローバルの evidence-first debugging を省略しない。
「原則違反らしい」という推測だけで修正せず、再現・観測・判別 evidence を得てから最小修正する。

## 6. Coordinate System — Do Not Change

右手系 / `+Y` 上 / SI単位 / 角度はラジアン。
車両ローカル: `+X` 前方 / `+Y` 上 / `+Z` 右。
`TrackCoord { s, t }` の `+t` は**左**。曲率は左カーブが正。

## 7. Current-State Sources

進行状況や一時的な実装状態をこのファイルへ固定しない。
- 現在地・継続状態: `HANDOFF.md`
- 次タスク / 実装契約: `TODO.md`
- 物理仕様等の詳細設計: `HANDOFF.md` / `TODO.md` から参照される該当文書

`HANDOFF.md` / plan / TODO の圧縮・prune-before-write はグローバル規則に従う。
この `CLAUDE.md` には長期間有効な Racing 固有ルールだけを置く。

## 8. Environment Traps

- Blender は Store版。`blender-launcher.exe` 経由でのみ起動でき、stdout が届かない。
  結果は JSON summary file で返す。
- Bash の長い heredoc は失敗することがある。長文は Write tool を使う。
- PowerShell は 5.1。`if` 式・`&&`・`||` は使えない。

## 9. 検証の進め方（ユーザー指示 2026-12-26、毎回守る）

時間も、AI を動かすお金も有限。レースは時間がかかるので、手戻りを最小限にする。

- **先に決める:** 走らせる前に、何をどの値で確かめるかを決める。決まる前にフルレースを回さない。
- **ログを詳しく残す:** 走らせるときは、後で要る値を CSV / ログに残す（`drive_review` の CSV、`collision_eval` の出力など）。一部分を確かめるためだけにフルレースを再実行せず、残したログを読む。
- **長いフルレース検証を避ける:** 不要なフルレースはしない。`drive_review` の秒数引数（既定 1200 秒）を確かめたい場面が入る長さまで縮めるか、スタート・追い抜き・ピット入口など短い場面のテストや fixture を使う。
- **途中から再開する:** シミュレーションは決定的なので、問題の周回の少し前の状態から再開できるならそうする。2026-12-26 時点で `RaceSession` に途中状態の保存・復元の仕組みは見当たらない。ない間は最短の場面で走らせ、再実行が要らないだけのログを残す。
- **早めに止める:** 測っている値が外れたら、その時点で打ち切る。残りは走らせない。
- **フルレースは段の最後に 1 回:** フルレースの一括検証は、段の終わりに master へ入れる前の 1 回だけ。
- **ゲートは緩めない:** 時間を節約するために、digest 一致（`race_digest` など）や見た目の確認を省いたり緩めたりしない。

## 10. 観戦アプリ（`ue/Source`）の作り方

部品の地図、毎フレームの順番、置き場所の決め方の正本は [docs/ue-architecture.md](docs/ue-architecture.md)。

- 新しい機能は GameMode に足さず、部品かその外のファイルに置く。状態を書くのは持ち主の部品だけ。
- 起動オプションは登録表（`SimAppOptionTable.inl`）に足す。ほかの場所でコマンドラインを読まない。
- 検証のためだけの処理は QA の部品に置く。
- 前の動きに戻すスイッチには、入れた日と消してよい条件を書く。
- 目安は 1 ファイル 1,200 行、1 関数 150 行。`py -I tools/check_ue_structure.py` を通す。検査は、理由を書けば外せる。
- 描画・読み込み・パッケージを変える作業は、master に入れる前に `tools/perf/check_budget.py` を通す。
- 確認は `py -X utf8 tools/check/run_checks.py` から回す: 変えるたびに `--level quick`、master の前に `merge`、配布の前に `release`。
- 素材（`ue/Content`）を変えるときは、先に印を取り（`tools/worktree/content_lock.py take`）、終わったら目録を書き直す。
