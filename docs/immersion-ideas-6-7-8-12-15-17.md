# 没入感の案 6・7・8・12・15・17（2026-12-13）

「Racing 没入感を上げる案」のうち 6 件を、表示と音だけの変更として入れた。どれも記録済みのフレームから決めるので、レース結果・ラップタイム・決定性には触れない（Rust のシミュレーションは変更なし）。シークやリプレイでも同じ絵と音になる。

| 案 | 中身 | 主なファイル | 切るスイッチ |
| --- | --- | --- | --- |
| 6 ドライバーの名前・チーム・国旗 | 24 台に名前・チーム・国旗。タワーの国旗と姓、グリッド紹介、パス・振り返り・ピット比較の表示、無線の字幕、ヘルメットを塗装色に。名前は各国の一般的な姓・名（53 姓のプール）からレースごとにシードで抽選し、チームは車番固定（2026-12-16 変更、それまでは架空名で固定） | `RaceRoster.h`, `RaceHud.cpp`, `GT3Cockpit.cpp`, `RaceSpectatorGameMode.cpp` | `-SimAppNoRoster` |
| 7 車番入りの実況と言い回し | 1 台についての実況の前に「Car fourteen, Smith.」を入れる。よく出る 10 場面に別の言い回し、静かな時間帯の解説（場面 30）。声のファイルがなければ字幕に車番を付ける。車番片と姓片を別クリップで合成する（姓はレースごとに変わるため）。古い 1200 本バンクでは旧コールアウトを読み飛ばし字幕タグ表示にフォールバック | `render_race_speech.py`, `RaceAudio.cpp`, `package_app.ps1`, `README-speech.md` | 古い 78 本の音声バンクならそのまま元の動き |
| 8 黄旗（表示だけ） | 止まった車の手前のマーシャルポストで黄旗を振り、タワーに `YELLOW POST n` を出す。フルコースイエローなし | `RaceYellowFlags.*` | `-SimAppNoYellowFlags` |
| 12 ブレーキ発光・火花・破片 | 強いブレーキのあとディスクが赤〜橙に光る。縁石の強い踏み・底打ち・接触で火花、接触で破片 | `RaceImpactFx.*` | `-SimAppNoImpactFx`, `-SimAppNoBrakeGlow`, `-SimAppNoSparks` |
| 15 バトル中の小窓 | 接近戦の間、右上の小窓に後ろの車のルーフカメラ。ピット作業中（本画面が別の車のとき）は作業映像 | `RaceBattlePip.*` | 設定「バトル小窓」, `-SimAppNoPip` |
| 17 5.1ch サラウンド | 6 ch（FL FR FC LFE SL SR）で出す。後ろの車はリア、実況・無線はセンター、場内の音と反響は一部リア、LFE は 120 Hz の低域 | `RaceAudio.*` | 設定「5.1ch サラウンド」, `-SimAppSurround51` / `-SimAppNoSurround51` |

設定画面には「映像と音の演出」の行を足した（バトル小窓、5.1ch サラウンド）。どちらも次回起動時に引き継ぐ。5.1 が OFF のときのステレオ出力は以前と同じ計算で、録音（`-SimAppAudioCapture`）は 5.1 でもステレオのまま。

## 確認用レポート

`-SimAppImmersionReport=<path>` で、終了時に次を書く。

- `roster_enabled`、黄旗の全レース集計（30 フレームおき）と表示中の集計（`yellow_*`）
- 火花・破片のきっかけの全レース集計（`census_*`）と描いた本数の最大（`impact_line_peak`）
- 小窓の表示回数とキャプチャ回数（`pip_*`）
- 5.1 の状態（`surround51`, `output_channels`, `surround_blocks`）

## KJPC で確かめること

ここ（クラウド）では UE をビルドできないので、C++ はコンパイルしていない。

1. UE ビルドが通ること（新しいファイル: `RaceRoster.h`, `RaceYellowFlags.*`, `RaceImpactFx.*`, `RaceBattlePip.*`）。
2. 音声バンクの作り直し: 新しい空のフォルダに `render_race_speech.py` で 166 本を出し、`RACE_SPEECH_ASSETS` で指定して梱包。古いフォルダのままだと 78 本の旧バンクが入る。
3. 小窓のフレーム時間: `-SimAppTimingReport` で小窓 ON / `-SimAppNoPip` を比べる。キャプチャは 480×270、最大 20 回／秒。重ければ `MinCaptureGap` を広げる。
4. 5.1 を実機で: 設定で ON にして、後ろから来る車がリアに回ること、実況がセンターから出ること、LFE が出過ぎないこと。チャンネルの並びは UE のミキサーの 5.1 順（FL FR FC LFE SL SR）を前提にしている。ステレオ機器ではダウンミックスされる。
5. 見た目: 黄旗の位置（マーシャルの手元）と振り、ディスクの光り方（`M_GT3TailLens` の `LampColor` と `LampEmission` で色と明るさを変えている）、火花の量と太さ、破片、小窓の位置（右上、タワーや雨表示と重ならないか）とルーフカメラの高さ。
6. 名前・国旗の表示と、ヘルメットの色。

## 調整の目安

- ブレーキ発光: `RaceImpactFx.cpp` の `GlowFrom` / `GlowSpan`（ブレーキ量 × 速度 × 秒、2.5 秒で冷める）。
- 火花: `KerbSpeed`, `KerbLoad`, `BottomSpeed`, `BottomAccel`。底打ちは車体の上下加速度から推定しているので、`census_bottoming_frames` が 0 や多すぎる場合はここを調整する。
- 黄旗: `RaceYellowFlags.cpp` の `StoppedMps`（2.5 m/s 未満）、`StoppedFrames`（0.75 秒）。
