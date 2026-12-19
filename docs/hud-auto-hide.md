# 操作バー自動非表示（項目7）

UI のみの変更。シミュレーション・Rust クレートには触れていない。

## 契約

- 画面下部の再生/操作バーだけを自動非表示にする。順位表・車両情報・小窓・マップ・字幕は対象外（手動の `B` / `Tab` 切替は従来どおり）。
- 最後の入力から **4.0 秒**で隠れる（フェードアウト 0.40 s）。入力で 0.12 s かけて復帰。
- 次の間は隠さない: 一時停止中、WAITING 中、Playing 以外のフェーズ、ヘルプ表示中、設定パネル / スタートメニュー表示中、左ボタン押下中、ポインタがバー上。
- 再表示のきっかけ: マウス移動（移動量が 0 でない・右ボタン押下中は除く）、左/中ボタン、ホイール（フリーカメラ中を除く）、キー押下（修飾キー単独・フリーカメラ中の WASD/QE を除く）。入力は消費しない（`IInputProcessor`、常に未処理で通す）。
- Tab で戻る / コックピットを抜けた直後は新しい 4 秒を数え直す。
- 設定: 設定パネルに「操作バー自動非表示 ON/OFF」（既定 ON）。`GameUserSettings.ini` の `[RaceSpectator.Immersion] ControlsAutoHide`。ヘルプ画面にも 1 行追加。
- スクリプト実行（`-SimAppScript`）は既存のスクリーンショット互換のため既定 OFF。

## 実装

- `ue/Source/RaceSpectator/RaceHudAutoHide.h`: 定数と純関数（`WantShown`, `StepOpacity`, `KeyCountsAsActivity`, `SelfTest`）。
- `RaceHud.*`: `FHudActivity` / `FHudActivityWatcher`（入力監視）、バーの不透明度ラムダ、`IsBarHovered()`、`BarReport()`。
- `RaceSettings.*`: 専用行 `BarRow`（3 ボタン目にするとラベルが欠けたため独立行）。
- `RaceSpectatorGameMode.*`: `TickControlsAutoHide()`, `ControlsShown()`, `NoteHudActivity()`, `SetControlsAutoHide()`。

検証用スイッチ: `-SimAppBarAutoHide` / `-SimAppNoBarAutoHide` / `-SimAppBarIdle=<秒>` / `-SimAppBarLog=<path>` / `-SimAppBarReport=<path>` / `-SimAppHudAutoHideTest`（自己テスト）/ スクリプト op `hudpoke`, `barstate:NAME`。

## 検証結果（Shipping パッケージ・実入力 `SendInput`）

ハーネス: `target/hud-autohide-1219/verify_bar.py`（22 項目: 隠れる/マウスで復帰/ホバー保持/実クリックの一時停止中保持/Space/矢印/H/Tab/フリーカメラ）。

| 解像度 | 結果 |
|---|---|
| 960x540, 1280x720, 1600x900, 1920x1080, 2560x1440, 3840x2160 | 各 22/22 合格（隠れるまで最終入力から約 4.4 s、マウス復帰約 0.12 s、キー復帰ほぼ 0 s） |

- 1280x720 / 1600x900 は一度、ハーネス修正後の最終パッケージで 5 / 2 項目失敗した（ボタン分割 0 個、フリーカメラ系）。ログ上のバー遷移は正常（4.4 s で非表示）。再実行は 720p 2/2、900p 2/3 が 22/22（1 回は検証スクリプトが Traceback で終了、原因未特定）。製品側の再現は確認できていないが、断続的なハーネス/環境要因と断定はできない。
- 追加（1920x1080）: `B` で順位表を隠してもバーは自動で隠れる / コックピット（I）→ Tab 復帰 / 設定パネル実クリックで OFF → バー常時表示 → 正常終了後の再起動でも OFF 維持 → ON に戻すと再び隠れる。
- 自己テスト `-SimAppHudAutoHideTest`: Editor・Shipping とも pass。`-SimAppDisplayPresetTest`, `-SimAppSettingsTest=write`, `test_start_menu_layout.ps1`（6 ケース）も pass。
- 注意: 設定の永続化は UE の正常終了（WM_CLOSE）が必要。強制終了では既存の音量設定と同様に失われる。

## 未確認

`cargo test`（Rust 未変更）、フレーム時間の測定（変更は毎フレーム O(1)）、複数シード・長時間レース、HDR/他ディスプレイ、コックピット視点でのマウスキャプチャ実用、設定の実クリックは 1080p のみ、ゲームパッド。
