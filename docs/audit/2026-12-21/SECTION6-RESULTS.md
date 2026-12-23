# 監査 §6 の修正結果（2026-12-23〜）

ブランチ `audit-section6-fixes-20261223`（`d333dc26` = 開始時の master = origin/master から）。master・`dist/RaceSpectator`・デスクトップのショートカットは変えていない。
**作業中の文書。「未」の行はまだ確かめていない。**

## 1. 基準と測り方

- 基準は `d333dc26` を作業ツリーの外へ展開して建てたプログラム。56 レース = 7 ケース（app5、gt3_5、gt3_5_rain、gt3_8、legacy、road、road_rain）×8 種（0x6C0A0051、1812594824、1〜6）。製品と同じ設定で走らせ、300 tick ごとの全車の状態と追い抜き記録をハッシュした。
- 基準を 2 巡走らせ、ダイジェストと全車の最終状態が 56/56 一致（決定性あり）。
- 道具と生の結果は `target/audit-section6-20261223/`（git の外）。

## 2. 項目ごとの結果

| # | 項目（監査 ID） | コミット | 結果 | 56 レース |
|---|---|---|---|---|
| 1 | 停止リタイア 120 s（A3-3ab-01） | `e8136bdc` `fcd56db1` `371d6197` | 製品とテストが同じ定数 `PRODUCT_RETIRE_STALL_TICKS` を使う | 未 |
| 2 | 環境変数 → `Pb2Config`（A3-3ab-02） | `b5b823ab` `47c9e267` | sim-session は環境変数を読まない。既定は変数なしの時と同じ | 未（途中 22/22 一致。#4b と一緒に測定） |
| 3 | sim-driver（凍結）の 4 件（A2-2ab-01/27、A2-2cd-18） | まだ入れていない | 1 件ずつ測って決める | 未 |
| 4a | S/F の跨ぎ判定と周回の数え方（A1-1-25、A3-3ab-14） | `36663cd7` | World・LapTimer・青旗が 1 つの規則を使う | 未 |
| 4b | `start_finish_s ≠ 0` の順位（A1-1-26） | `9755ed8c` | S/F からの前進距離で比べる。S/F = 0 では計算が同じ | #2 と一緒に測定中 |
| 5 | 太陽の色（A5-5cde-01） | `e0ca2327` | `MakeFromColorTemperature` を使う | 対象外（画像は未） |
| 6 | 会場ありを既定に（A5-5cde-23） | `1a9c0e03` | 会場なしは `-SimAppNoVenueWalls` | 未（UE） |
| 7 | 起動オプションの整理（A5-5ab-01 ほか） | `7370e10d` `dc1fca5e` `f154df67` `a204018b` | 表 `docs/simapp-options.md`。GameMode の分割は PR #76 の後 | 対象外（UE は未） |
| 8 | `cargo fmt` | まだ | 最後に行う | 未 |
| 9 | スクリプトとブランチ（A6-67-22/23） | `1500fb1c` | 4 本を削除、GitHub のブランチ 1 本を削除 | 対象外 |

9 件の外: `eca2a14d`（未使用の Android File Server SecurityToken を ini から削除）、`4723b776`（既知の失敗テストの診断を TODO に追記）。

## 3. S/F の測定（直す前）

基準の 56 レースを 2 巡とも観測し、S/F を後ろ向きに越えた車 0、World と LapTimer の周回数の食い違い 0。直してよい条件を満たした。
直す前の数え方では、線の上を 1 往復するたびに 1 周増え、線を後ろ向きに越えて戻った車にも 1 周が付いた。新しい試験 2 本は旧い数え方で失敗し、直した後に通る。

## 4. テスト

- sim-track・sim-race・sim-session: 既知の失敗 `paired_handover_keeps_a_real_shoulder_open`（`hard contact while releasing car 6 at 1245`）だけ。
- 全体テスト（`tools/test-fast.py`）、FFI の 2 本、UE のビルドと自己テスト: 未。

## 5. 独立レビューの判断台帳

別の Opus が `36663cd7` までを読むだけで確認（ビルドと実行はなし）。

| 指摘 | 採否 | 理由 |
|---|---|---|
| 文書 3 か所が停止リタイアを 60 s と書いたまま | 採用 | `371d6197` で直した |
| オプション表の説明 4 件が誤り、2 件が不十分 | 採用 | `a204018b` で直した |
| 線を後ろ向きに越えた車が、線の手前にいる間ほぼ 1 周先の順位になる | 却下（報告のみ） | 変更前からの動き。56 レースで 0 回。直すには不変条件 7（順位は `(laps_completed, s)` のみ）を変える必要がある |
| `1500fb1c` の「`compare-candidate.py` は一度もコミットされていない」は誤り | 採用（ここで訂正） | `616f9767` で追加され、`596c0cd7` で `compare.py` と重複として削除された。4 本はその時に動かなくなった。`compare.py` に付け替えれば動く可能性がある |

## 6. 残したスクリプト

| スクリプト | 用途 | 今の状態 |
|---|---|---|
| `tools/overtaking_strategy.py` | 追い抜きの集計 | HANDOFF に記載あり |
| `tools/audit_start_columns.py` | `drive_review` の CSV から、スタート直後の隊列と並走を数える | 入力を作る `drive_review` がある |
| `tools/blender/expansion_presentation_specs.py` | Mesa・Ion の表示用 GLB の入力（ホイールベース 2.75 m に正規化）を作る | 出力先を渡せば動く作り |
| `tools/diagnostics/gt3-contact/compare.py` | 配布版の DLL で走らせ、車体の重なりを数える | 既定の配布版フォルダが無いので `RACING_APP_DIR` の指定が要る |
| `tools/diagnostics/gt3-contact/beach_trace.py`、`diagnose_pair.py` | 特定の車の動きを印字する（`compare.py` の前半を使う） | 同上。車番と時刻は固定 |
| `tools/diagnostics/gt3-contact/analyze_attribution.py` | 接触の CSV を集計する | CSV を作るのは削除した `contact_attribution.py` だけ |
| `gf/sum_rrow.py` | `overtaking_placed` の `RROW` 行を集計する | 入力の行は今も出る |

どれも読んで確かめただけで、実行はしていない。

## 7. 直さずに報告するもの

- 会場の太陽はもともと色温度の設定（`use_temperature`）が有効で、`-SimAppSunPath` を使うと色温度が二重にかかる可能性がある。
- `sim-session/src/lib.rs` の `to_line = track.length() - s` も S/F = 0 が前提。
- `race_start.rs`・`phase6b_fixtures.rs`・`phase6b_procedure.rs` は停止リタイア 3600 tick のまま（製品と同じとは書いていない試験）。
