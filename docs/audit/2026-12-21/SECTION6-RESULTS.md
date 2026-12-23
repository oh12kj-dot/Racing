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
| 1 | 停止リタイア 120 s（A3-3ab-01） | `e8136bdc` `fcd56db1` `371d6197` | 製品とテストが同じ定数 `PRODUCT_RETIRE_STALL_TICKS` を使う | 56/56 一致。リタイアした車は 0 台で、規則が働く場面はなかった（仕組みは試験 `t_race_state_09` が試す） |
| 2 | 環境変数 → `Pb2Config`（A3-3ab-02） | `b5b823ab` `47c9e267` | sim-session は環境変数を読まない。既定は変数なしの時と同じ | 56/56 一致（#4b と一緒に測定） |
| 3 | sim-driver（凍結）の 4 件（A2-2ab-01/27、A2-2cd-18） | まだ入れていない | 1 件ずつ測って決める | 未 |
| 4a | S/F の跨ぎ判定と周回の数え方（A1-1-25、A3-3ab-14） | `36663cd7` | World・LapTimer・青旗が 1 つの規則を使う | 56/56 一致。後ろ向きの通過 0、周回数の食い違い 0 |
| 4b | `start_finish_s ≠ 0` の順位（A1-1-26） | `9755ed8c` | S/F からの前進距離で比べる。S/F = 0 では計算が同じ | 56/56 一致（#2 と一緒に測定） |
| 5 | 太陽の色（A5-5cde-01） | `e0ca2327` | `MakeFromColorTemperature` を使う | 対象外。前後の画像は §4b |
| 6 | 会場ありを既定に（A5-5cde-23） | `1a9c0e03` | 会場なしは `-SimAppNoVenueWalls` | 対象外。UE の確認は §4b |
| 7 | 起動オプションの整理（A5-5ab-01 ほか） | `7370e10d` `dc1fca5e` `f154df67` `a204018b` | 表 `docs/simapp-options.md`。GameMode の分割は PR #76 の後 | 対象外。UE の確認は §4b |
| 8 | `cargo fmt` | `c052fa11` | 凍結以外の 8 クレートを整形し、CI で検査する。自動生成の `baked_lines.rs`・`baked_dive_limits.rs` は焼き込みツールが文字として読み返すので整形から外した | DLL の姿勢ダイジェストは変更前と一致。56 レースは最終状態で測る |
| 9 | スクリプトとブランチ（A6-67-22/23） | `1500fb1c` | 4 本を削除、GitHub のブランチ 1 本を削除 | 対象外 |

9 件の外: `eca2a14d`（未使用の Android File Server SecurityToken を ini から削除）、`4723b776`（既知の失敗テストの診断を TODO に追記）。

## 3. S/F の測定（直す前）

基準の 56 レースを 2 巡とも観測し、S/F を後ろ向きに越えた車 0、World と LapTimer の周回数の食い違い 0。直してよい条件を満たした。
直す前の数え方では、線の上を 1 往復するたびに 1 周増え、線を後ろ向きに越えて戻った車にも 1 周が付いた。新しい試験 2 本は旧い数え方で失敗し、直した後に通る。

## 4. テスト

- sim-track・sim-race・sim-session: 既知の失敗 `paired_handover_keeps_a_real_shoulder_open`（`hard contact while releasing car 6 at 1245`）だけ。
- 全体テスト（`tools/test-fast.py`、`c052fa11`）: 1188 合格 / 1 失敗（上の既知の失敗）/ 156 ignore。
- `pb2_session_equivalence`（`#[ignore]`）: 合格。試験の組み立てと製品の組み立てのダイジェストが同じ `0x68252388fee01d32`（114120 tick）。
- CI が回す Python の検査 6 本とツールの単体試験 42 本: 合格。
- FFI: `ref_digest.py --mode frames --setup app --preset 2 --mixed 2` は変更前の DLL と同じ `0x0a38db406eb8b89e`。`app_race_check.py --seed 1812594824` は変更前の DLL と出力がすべて同じ（完走、追い抜き 9、リタイア 0、NaN 0）。

## 4b. UE の確認

「変更前」は配布版（`2f278404`）の複製、「変更後」はこのブランチの Shipping。

| 確認 | 結果 |
|---|---|
| Editor・Shipping のビルド | 成功、C 系の警告 0 件 |
| 新しい既定 = `-SimAppVenueWalls` = 変更前の `-SimAppVenueWalls` | 3 つとも `0x43367e62013c46e6`（Mixed 3、3600 tick） |
| `-SimAppNoVenueWalls` = 変更前のフラグ無し | どちらも `0x34fed580e5452086` |
| 自己テスト 4 本（Director・Facility・RoadDetail・VenueSight） | 変更前・変更後とも exit 0 |
| `run_m4.ps1 -Seed 1812594824` | ダイジェストは基準と同じ `0x29b3dce8377214db`。カット 87 回の順番・車も同じ。A2 確定窓 7/8 は不合格（以前からの既知）。A3 交代窓は 1 回目 6/8、PC が空いた 2 回目 7/8（87.5%、合格）。1 回目はコマ落ち（p95 264 ms）で切り替えが 0.2 s 遅れた。2 回目は記録が 44543 tick で終わりダイジェストは `0xad63c8a46e4434d1`、変更前の DLL を同じ長さで計算した値と同じ |
| 起動オプション（KJPC-CHECK の 5 つ） | `-SimAppGarageMenuTest`・`-SimAppDriveInput`・`-SimAppNoRearView`・`-SimAppNoPip`・`-SimAppVoiceCastReport` とも動く |
| フラグ無しの起動 | メニューが出る（変更前の `-SimAppVenueWalls` と 1 画素も違わない）。レースには会場が出る |
| ショートカットと同じ引数の画像 | 平均差 0.7/255。変更前どうしを 2 回撮った差 0.7/255 と同じ |
| 会場なしの画像 | 平均差 0.7/255（同上） |
| `-SimAppSunPath` 朝・昼・夕 | 変更前は 3 つとも青が 6/255 まで落ちて黄緑一色。変更後は自然な色。指定なしは変わらない |

- 画像は `target/audit-section6-20261223/` の `sun-1.png`・`sun-2.png`・`sun-nts.png`・`menu-pair.png`（git の外）。
- 前後の画像は `-NoTextureStreaming` で比べた。付けないと、PC が混んでいるときに路面と芝のテクスチャの読み込みが遅れて差になる。
- **素材の注意**: 本体リポジトリ `C:\AI\App_Dev\Racing\ue\Content`（git の外）は、GT3 車体など 839 個が配布版の元 `build\release-trunk` より古い。本体の素材でパッケージを作ると、車体が古い見た目に戻る。このブランチの確認は `release-trunk` と同じ素材で行った。
- UE のパッケージ作成は、消した `SecurityToken` を `DefaultEngine.ini` に毎回書き足す。コミットしないこと。

## 5. 独立レビューの判断台帳

別の Opus が `36663cd7` までを読むだけで確認（ビルドと実行はなし）。

| 指摘 | 採否 | 理由 |
|---|---|---|
| 文書 3 か所が停止リタイアを 60 s と書いたまま | 採用 | `371d6197` で直した |
| オプション表の説明 4 件が誤り、2 件が不十分 | 採用 | `a204018b` で直した |
| 線を後ろ向きに越えた車が、線の手前にいる間ほぼ 1 周先の順位になる | 却下（報告のみ） | 変更前からの動き。56 レースで 0 回。直すには不変条件 7（順位は `(laps_completed, s)` のみ）を変える必要がある |
| `1500fb1c` の「`compare-candidate.py` は一度もコミットされていない」は誤り | 採用（ここで訂正） | `616f9767` で追加され、`596c0cd7` で `compare.py` と重複として削除された。4 本はその時に動かなくなった。`compare.py` に付け替えれば動く可能性がある |

2 回目（別の Opus、読むだけ）: sim-driver の 4 件（まだ入れる前）と `c052fa11`。

| 指摘 | 採否 | 理由 |
|---|---|---|
| `b0f5e108` の文書は、このブランチでは項目名と sim-session の説明が誤りになる | 採用 | 取り込まず、このブランチの文に合わせて書き直す。`HANDOFF.md` の 1 文も直す |
| sim-driver の clippy は `--lib` ではなく `--all-targets` の段に足すほうがよい | 採用 | 既存の説明と食い違わず、試験も見られる |
| sim-driver に環境変数の読み取りが 2 つ残る（`RACING_PREP_TRACE`、`F1_PASSING_RELEASE_DIAG`） | 却下（報告のみ） | 診断の印字だけで結果は変わらない。承認された 4 件の外 |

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
