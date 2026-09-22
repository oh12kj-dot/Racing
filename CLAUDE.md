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

- **Opus 5** = Architect / Technical Director / Reviewer / Quality Gate
- **Sonnet 5** = Implementation Engineer（仕様どおりに実装する。設計変更は不可）
- Engine / 言語 / 主要フレームワーク / 物理アーキテクチャの変更は**人間の承認が必須**
- **凍結クレート（`crates/sim-vehicle/**`・`crates/sim-driver/**`）の凍結解除**は
  人間承認ではなく **Opus 5 の承認で足りる**（2026-09-22 ルール変更・人間の明示指示）。
  Opus は設計文書（変更範囲の厳密な列挙・原則適合の論証を含む）をレビューし
  APPROVED/APPROVED WITH NOTES/REJECTED を判定する。REJECTED の場合は Sonnet へ
  差し戻す。この解凍判断はサブエージェントへの委任連鎖の中では完結しない
  ——Opus 自身が「このクレートに何を変更してよいか」を最終確定する主体である
  必要があり、Opus 以外（Sonnet・他の自動化）が自己承認することはできない。

Sonnet へタスクを渡すときは `TODO.md` の `# NEXT SONNET TASK` を全文渡すこと
（IMPORTANT IMPLEMENTATION CONTRACT を含む）。実装後は Opus が監査してから commit する。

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
