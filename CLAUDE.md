# Realistic Race Spectator Simulator

**まず `HANDOFF.md` を読むこと。** 現在地・実装済み API・環境・作業手順・落とし穴が
すべてそこに 1 本でまとまっている。他の文書は必要になったときだけ開けばよい。

```bash
cargo test --release      # 124 passed / 0 failed が健全な状態
```

## このプロジェクトは何か

プレイヤーは運転せず**観戦**する。「実際のモータースポーツ中継に見え、
よく見ると各 AI が本当にレースをしている」ことが目標。
映像とレース挙動の**どちらか一方に偏らせない**。

## 役割

- **Opus** = Architect / Technical Director / Reviewer / Quality Gate
- **Sonnet** = Implementation Engineer（承認済み仕様・設計に従って実装する。重大な設計変更が必要なら Opus へエスカレーションする）
- Engine / 言語 / 主要フレームワーク / 物理アーキテクチャを含む重大な技術判断は、**人間承認を待たず Opus が最終判断する**。
- **凍結クレート（`crates/sim-vehicle/**`・`crates/sim-driver/**`）の凍結解除**も **Opus の承認で進める**。
  Opus は設計文書（変更範囲の厳密な列挙・原則適合の論証を含む）をレビューし、
  APPROVED / APPROVED WITH NOTES / REJECTED を判定する。REJECTED の場合は Sonnet へ
  差し戻す。この判断はサブエージェントへの委任連鎖の中では完結しない。
  Opus 自身が「何を変更してよいか」を最終確定する主体であり、
  Sonnet・他の自動化が重大な設計変更を自己承認してはならない。

Sonnet へタスクを渡すときは `TODO.md` の `# NEXT SONNET TASK` を全文渡すこと
（IMPORTANT IMPLEMENTATION CONTRACT を含む）。実装後は Opus が監査してから commit する。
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
- 凍結クレートの変更可否判断（Opus 5 が判定する）
- Engine / 言語 / 主要フレームワーク / 物理アーキテクチャに関する技術判断（Opus 5 が判定する）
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
5. Opus の技術判断を最終決定とする

人間への確認は、**技術的に合理的な選択肢を自律的に決められず、かつ推測すると明示的な製品要件を変更する、
または外部データの破壊など取り消し不能な結果を生む場合に限る。**
単なる不確実性、複数案の存在、設計上の迷い、変更規模の大きさは、人間承認を求める理由にしない。

人間から明示的な追加指示がないことを、作業停止や承認待ちの理由にしてはならない。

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
