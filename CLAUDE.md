# Realistic Race Spectator Simulator

**まず `HANDOFF.md` を読むこと。** 現在地・実装済み API・環境・作業手順・落とし穴が
すべてそこに 1 本でまとまっている。他の文書は必要になったときだけ開けばよい。

```bash
cargo test --release      # 124 passed / 0 failed が健全な状態
```

このプロジェクト固有ルールは、グローバル `~/.claude/CLAUDE.md` を補強する。
モデル運用・使用量効率・handoff・delegation の共通原則はグローバル規則を維持し、
このファイルはレースシミュレーション固有の制約・承認ゲートを追加する。

## このプロジェクトは何か

プレイヤーは運転せず**観戦**する。「実際のモータースポーツ中継に見え、
よく見ると各 AI が本当にレースをしている」ことが目標。
映像とレース挙動の**どちらか一方に偏らせない**。

## モデル / 役割

モデル名は世代番号で固定しない。Claude Code が提供する同一ファミリーの推奨 alias を使う。

- **Opus (`opus`)** = Architect / Technical Director / Independent Reviewer / Quality Gate
- **Sonnet (`sonnet`)** = Primary Implementation Engineer / Default Working Model
- **Haiku (`haiku`)** = Lightweight discovery / mechanical work only when useful

`opus` / `sonnet` / `haiku` の alias が新しい推奨世代へ更新された場合は、その最新版を使う。
特定の旧バージョンへ固定しない。単に新しい・強いという理由だけで別ファミリーへ昇格しない。
`best`、Fable、その他の別ファミリーは、明示的な必要性またはユーザー指示なしに自動使用しない。

### 権限とエスカレーション

- Sonnet が通常の理解・計画・実装・テスト・デバッグ・修正を担当する。
- Engine / 言語 / 主要フレームワーク / 物理アーキテクチャを含む重大な技術判断は、**人間承認を待たず Opus が最終判断する**。
- **凍結クレート（`crates/sim-vehicle/**`・`crates/sim-driver/**`）の凍結解除**は **Opus の承認が必須**。
- Sonnet は重大な設計変更を自己承認しない。重大な設計変更が必要なら、対象・理由・影響範囲・候補案を絞って Opus にエスカレーションする。
- Haiku は architecture、complex debugging、consequential review、ambiguous implementation を担当しない。

凍結解除または重大設計判断では、Opus は設計文書（変更範囲の厳密な列挙・原則適合の論証を含む）をレビューし、
APPROVED / APPROVED WITH NOTES / REJECTED を判定する。REJECTED の場合は Sonnet へ差し戻す。
この判断はサブエージェントへの委任連鎖だけで完結させない。
Opus 自身が「何を変更してよいか」を最終確定する主体である。

## 実装 / レビュー / commit フロー

Sonnet へタスクを渡すときは `TODO.md` の `# NEXT SONNET TASK` を全文渡すこと
（IMPORTANT IMPLEMENTATION CONTRACT を含む）。

### 通常変更

通常の局所的変更・バグ修正・明確な実装は、原則として次で完了できる。

`Sonnet implement -> automated verification -> Sonnet self-review -> commit`

軽微または低リスクな変更のためだけに Opus を起動しない。

### Opus 監査が必須の変更

次の場合は、実装と自動検証の後に **1 回の bounded Opus audit** を行ってから commit する。

- Engine / 言語 / 主要フレームワーク / 物理アーキテクチャに影響する変更
- 凍結クレートの変更または凍結解除
- CRITICAL 原則に触れる変更
- 複数サブシステムにまたがる重大変更
- correctness / determinism / simulation integrity に重大な影響を持つ変更
- Sonnet の合理的なデバッグで解決できなかった難しい不具合
- 重要なリリースまたは明示的に独立監査が要求された変更

Opus へ渡す evidence package は必要最小限にする：

- relevant diff
- acceptance criteria / `# NEXT SONNET TASK`
- affected files
- test / build / lint 等の結果
- unresolved risks / specific review questions

Opus にリポジトリ全体の再探索や routine test 実行、routine fix をさせない。
Opus は findings / verdict / required corrections を簡潔に返して終了する。

問題が見つかった場合：

`Opus finding -> Sonnet fix -> automated verification`

**Opus recheck は、blocking finding、重大設計、凍結領域、CRITICAL 原則、または修正により監査対象の意味が変わった場合だけ行う。**
`pre-review -> review -> fix -> recheck -> final-review` のような自動連鎖を通常フローにしない。

**この実装・監査・commit の流れに人間承認は不要。**

## 自律実行 / 承認ポリシー

このプロジェクトでは、通常の開発作業について**人間の承認・確認を求めず、自律的に最後まで進める**。

以下は人間承認なしで実行する：

- 実装方針・内部設計・アルゴリズム・データ構造の選択
- 必要なソースコード、テスト、設定、ドキュメントの変更
- バグ修正、リファクタリング、統合、ビルド修正
- テスト、lint、typecheck、build、静的解析、対象を絞った実行確認
- 複数の妥当な技術案から最善案を選ぶ判断
- 既存要件を満たすために必要な関連修正
- 凍結クレートの変更可否判断（Opus が判定する）
- Engine / 言語 / 主要フレームワーク / 物理アーキテクチャに関する技術判断（Opus が判定する）
- 実装後の監査、修正サイクル、commit

**「進めてよいですか」「この方針でよいですか」「どちらにしますか」「変更してよいですか」など、
通常の技術判断について人間に承認を求める質問は禁止。**

複数の選択肢がある場合は、既存要件・リポジトリの事実・テスト・設計原則・保守性・性能・
エンジニアリング上のベストプラクティスから最善案を選び、その理由が重要なら記録してそのまま進める。

判断に迷う場合の優先順位：

1. 明示されたユーザー要件を守る
2. この `CLAUDE.md` の CRITICAL 原則を守る
3. `HANDOFF.md` / `TODO.md` / 設計文書の既存決定を守る
4. 既存動作を壊さない最小変更を選ぶ
5. 重大な技術判断では Opus の判断を最終決定とする

人間への確認は、**技術的に合理的な選択肢を自律的に決められず、かつ推測すると明示的な製品要件を変更する、
または外部データの破壊など取り消し不能な結果を生む場合に限る。**
単なる不確実性、複数案の存在、設計上の迷い、変更規模の大きさは、人間承認を求める理由にしない。

人間から明示的な追加指示がないことを、作業停止や承認待ちの理由にしてはならない。

## 継続実行 / コンテキスト / Handoff 効率

- **session 継続をデフォルト**とする。大きな context であることだけを理由に session を捨てない。cache が有効で、判断の整合性が保たれているなら同じ Sonnet session を継続する。
- milestone、test 成功、commit、Opus audit 完了、`HANDOFF.md` 更新、TODO 1件完了、phase boundary、進捗報告は **checkpoint であって停止条件ではない**。
- 1つのタスクが完了したら `TODO.md` / `HANDOFF.md` / approved plan を確認し、ユーザーが既に許可している範囲に次の明確な実行可能タスクがあれば、**「続けて」を待たず自動的に次へ進む**。
- `HANDOFF.md` は継続用 checkpoint であり stop signal ではない。更新後も実行可能タスクがあればそのまま続行する。
- fresh session / agent へ移るのは、古い履歴が現在の判断を明確に妨げる、重要前提が大きく変わった、compaction 後に重要情報が欠落した、runtime/tool/usage 制約で安全な継続が難しい、または担当モデル切替で fresh context が実質的に有利な場合だけとする。
- **重大マイルストーンを越えたこと自体は fresh session の理由にしない。** 必要なら `HANDOFF.md` を増分更新して同じ session で続行する。
- session を意図的に終了・置換する前に `HANDOFF.md` を最新化する。ただし fresh session への移行自体にユーザー承認は不要で、runtime が許すなら直ちに継続する。
- 同じ資料・大ファイルを複数エージェントに重複して読ませない。
- subagent には assignment に必要な context と `HANDOFF.md` / relevant files の参照だけを渡す。
- Sequential な仕事のためだけに複数 subagent を並列起動しない。

## 破ってはいけない原則（違反は CRITICAL）

1. AI は Transform / Position / Velocity を直接書き換えない。
   出せるのは `steering / throttle / brake / gear / clutch / drs` のみ
2. Lap Time を乱数生成して順位を決めない。結果は Tick の積み重ねから創発させる
3. 乱数は「結果」ではなく「原因」に作用させる
4. Simulation Core は Rendering / UI / Camera を知らない
5. 固定タイムステップのみ。グローバル乱数・時刻依存乱数は禁止
6. トラック上の位置は Waypoint index ではなく連続量 `s`（弧長 [m]）。
   ラップ処理は `wrap_s` / `signed_delta_s` / `detect_lap_crossing` に一本化する
7. 順位は `(laps_completed, s)` の辞書順のみで決まる。ワールド距離で並べない
8. `VehicleState` を `Vehicle::step()` 以外から書き換えない

## 座標系（変更禁止）

右手系 / `+Y` が上 / SI 単位 / 角度はラジアン。
車両ローカルは `+X` 前方・`+Y` 上・`+Z` 右。
`TrackCoord { s, t }` の `+t` は**左**。曲率は左カーブが正。

## 進行状況

**Phase 1A（Track Foundation）と TASK-1B-1（`sim-vehicle` 車両物理）は完了。**
`sim-math` / `sim-track` / `sim-vehicle` / トラックアセット /
Blender 車両生成パイプライン / `sim-wasm` + Engineering View。

次は **TASK-1B-2（`sim-core`）** — 車とトラックはまだ繋がっていない。
`sim-vehicle` は `GroundProbe` トレイトしか知らず、`sim-track` は車を知らない。
現在地は `HANDOFF.md`、タスク契約は `TODO.md`、物理の仕様は `docs/phase-1b-vehicle.md`。

## 環境で踏みやすい罠

- Blender は Store 版。`blender-launcher.exe` 経由でのみ起動でき、**stdout が届かない**
  （JSON サマリファイルで結果を返すこと）
- Bash の heredoc が長文で失敗することがある → Write ツールを使う
- PowerShell は 5.1。`if` 式・`&&`・`||` が使えない
