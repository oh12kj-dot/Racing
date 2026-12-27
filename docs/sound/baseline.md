# 合成音の変更前の基準

2026-12-25、KJPC。開始時の作業ツリーは `oh12kj-dot/improve-vehicle-synth-audio`、未コミット変更なし、HEAD は `b661df4bdf3dd89a965596b27efa5f3e3bd563c1`。同じコミットを `origin/master` から取り、`sound-real-20261225` を作成した。ADD4 はこの基準に含まれないので Road Sport は13車種。NumPy 2.5.5 の import を確認した。

## 容量チェック

初回は共有作業ツリーの整理候補16件で FAIL。主チェックアウトの統合済み `build/road8-1225/src` はローカル専用ファイルがないことを確認して通常の `git worktree remove` で整理した。KJ の承認後、Supra の `target/` 直下12件を主チェックアウト内の `build/retention-manifests/supra-production-desktop-target-20261225` に保全し、統合済み `build/supra-production-desktop` を整理した。対象ブランチの参照は残した。作業ツリーでの再実行は `0 FAIL, 1 WARN`（候補13件）。

## Cargo release

`cargo test --release --no-fail-fast` は 1,193 成功、1 失敗、156 スキップ（終了コード101）。失敗は `paired_handover_keeps_a_real_shoulder_open` のみ。メッセージは `hard contact while releasing car 6 at 1245` で、[TODO.md の既知の失敗](../../TODO.md#既知の失敗テスト) と一致した。ログは `target/sound/baseline/cargo-test-release.log`。

## 製品プリセットのダイジェスト

依頼文の `audit_digest.rs` を一時的に配置した。基準 HEAD の API に合わせた修正は不要だった。

7条件の基準値は以下のとおり。gt3_5 は再実行でも digest と passes が一致した。キャプチャ計測の追加後に7件を再計算し、全件が基準値と一致した。ログは `target/sound/baseline/capture-digest-*.log`。再計算後も一時ファイル `crates/sim-session/examples/audit_digest.rs` を削除した。

| ケース | ticks | digest | passes | ログ |
|---|---:|---|---:|---|
| legacy | 9000 | `de2849f867ef4b10` | 0 | `digest-legacy.log` |
| app5 | 30000 | `89e419731923fcdd` | 10 | `digest-app5.log` |
| gt3_5 | 30000 | `b53256d20202919d` | 4 | `digest-gt3_5.log` |
| gt3_5_rain | 30000 | `7bdb1f8eb8eaffc9` | 8 | `digest-gt3_5_rain.log` |
| gt3_8 | 48000 | `f297119fbaec28a0` | 5 | `parallel-gt3_8.log` |
| road | 30000 | `b5692693ebe67989` | 10 | `parallel-road.log` |
| road_rain | 30000 | `24ab736f38d8c310` | 1 | `parallel-road_rain.log` |
| gt3_5（再実行） | 30000 | `b53256d20202919d` | 4 | `parallel-gt3_5_repeat.log` |

## 音声・性能

キャプチャ限定の 10 ms の記録、3本のステムと Generate 時間を追加した。通常経路は `Generate<false>` を使う。独立レビューで通常経路のサンプル計算順序、ソロ・5.1・音量処理、変更範囲を確認した。

Development と Shipping のビルドと配布用アーカイブのチェックが成功した。音声ライブラリには既存の実況・場内放送を使った。テスト用アーカイブとログは `target/app1/`、音声キャプチャと再実行用スクリプトは `target/sound/baseline/`。実行環境は UE 5.8、MSVC 14.44.35227。

固定60 Hz の動作確認は録画の事前生成を待ってから等速再生した。Mustang GT 車内15秒（1始まりのスロット5、style 2）ではステム有無の主 WAV が SHA-256 `4661d06bd8dd39f00ef191c7d416ecaeac457c9bfaf8325cffdc8e7639b4d5b5` で一致した。両方とも engine_tap は1,500行で間隔は10 ms。3本のステムの和と主 WAV は全サンプル一致した。証拠は `target/sound/baseline/smoke-precomputed/road/road_mustang/`。この測定は動作確認で、24台の性能比較には使わない。

車外は既存の `venueview:screenstand`。ホームストレートのコース座標3,978 m、横 -38 m、高さ4 mに固定される。Mustang GT では395秒の収録中に最接近距離36.87〜36.92 mの通過を3回記録した。車内90秒と車外の次数・音程・ピークは [Mustang GT の測定ノート](cars/road_mustang/notes.md) を参照。ソロ録音中の Generate p50/p95 は車内0.2832/0.4092 ms、車外0.1893/0.4877 ms。24台の描画込み性能はこの値で代用しない。

Shipping は録音なしで12秒の再生を完了し、実況の選択ログだけを記録した。キャプチャ有効の別の操作試験では、M キーによる消音2.302秒、一時停止とシークを含む無音4.357秒、4倍速での無音3.001秒を主 WAV で確認した。無線の出力サンプルと場内放送の開始ログも確認した。証拠は `target/sound/baseline/shipping-smoke/`。録音なしの経路のサンプル一致はコードレビューで確認し、機器出力の波形比較は未実施。操作試験は通しのレースや声の8 dBの判定を兼ねていない。

## ローカルブランチの確認

指定の `commentary-variety-2-20261223`、`venue-pa-speakers-20261225`、`venue-liveliness-2-20261221`、`road-add4-20261225`、`perf-apply-20261224` を作業ブランチに取り込んでいない。これらには基準 `origin/master` にない `RaceAudio.cpp/.h` のパス変更を確認できなかった。

`git rev-list --branches --not origin/master -- ue/Source/RaceSpectator/RaceAudio.cpp ue/Source/RaceSpectator/RaceAudio.h` で求めた15コミットを保持するローカルブランチは以下の26件。すべて取り込み対象外とした。この一覧は未統合コミットの履歴を含むブランチで、ブランチ先端で同じ差分が残っているかどうかとは別に記録した。

- `archive/racing-20261213/immersion3-root`、`archive/racing-20261213/race-speech-context-work`、`archive/racing-20261213/team-radio-work-20261212`、`archive/racing-20261213/wet-audio-work`
- `fix/broadcast-comparison`、`impl/voice-openings-1215`、`impl/voice-semantic-1214`、`kjpc-check-audit-on-master-20261223`、`test/menu-voice-1215`
- `test/pit-exit-gt3-only-1215`、`test/pit-exit-v2-1215`、`test/pit-exit-v3-1215`
- `test/pit-formula-v4-1215`、`test/pit-formula-v5-1215`、`test/pit-formula-v6-1215`、`test/pit-formula-v7-1215`、`test/pit-formula-v8-1215`、`test/pit-formula-v9-1215`
- `test/road-cabin-join-1215`、`test/road-cabin-rear-1215`、`test/road-finish-1215`、`test/road-front-optics-1215`、`test/road-glass-qa-1215`、`test/road-mirror-qa-1215`、`test/road-outline-only-1215`、`test/road-tail-optics-1215`

## 全車の基準録音と回転数帯

Road Sport 13車種、GT3 5車種、Formula AX-26 5種の車内90秒と車外の主 WAV・3ステム・テレメトリーを取得した。各車の車外の原本は395秒。固定カメラで完了した通過の最初の3回を、10〜60 mの範囲で確認した。次数と重心の全表は `target/sound/baseline/roster-bands.csv`、各車の回転数・負荷・次数データは同階層のクラスと車両別フォルダーにある。

各欄はリミッターの35/60/85%の順。1組の数字は加速・戻しの0.25秒窓の件数。0件は、その条件を満たす区間がなかったことを示す。特に低回転と車外の全開が少なく、比較には適切な追加区間の採取が必要。

| クラス | 車両 | 車内35/60/85% 加速/戻し | 車外35/60/85% 加速/戻し | 通過 |
|---|---|---|---|---:|
| road | `road_718` | 0,0 / 17,109 / 137,30 | 0,0 / 0,27 / 0,13 | 3 |
| road | `road_camaro_zl1` | 0,1 / 3,137 / 30,72 | 0,0 / 0,0 / 0,0 | 3 |
| road | `road_db11` | 0,0 / 0,112 / 37,72 | 0,0 / 0,0 / 0,0 | 3 |
| road | `road_fl5` | 0,0 / 0,92 / 179,11 | 0,0 / 0,0 / 0,43 | 3 |
| road | `road_gr86` | 0,0 / 8,106 / 297,48 | 0,0 / 0,0 / 0,43 | 3 |
| road | `road_gtr` | 0,34 / 15,148 / 91,67 | 0,0 / 0,0 / 1,0 | 3 |
| road | `road_m2` | 0,0 / 0,87 / 155,91 | 0,0 / 0,25 / 0,0 | 3 |
| road | `road_mc20` | 0,0 / 0,222 / 0,44 | 0,0 / 0,9 / 0,0 | 3 |
| road | `road_mustang` | 0,0 / 0,181 / 103,49 | 0,0 / 0,0 / 0,18 | 3 |
| road | `road_r8` | 0,0 / 5,210 / 84,44 | 0,0 / 0,5 / 0,8 | 3 |
| road | `road_supra` | 0,0 / 1,153 / 167,69 | 0,0 / 0,2 / 0,0 | 3 |
| road | `road_z` | 0,0 / 0,97 / 214,38 | 0,0 / 0,1 / 11,8 | 3 |
| road | `road_zr1` | 0,0 / 0,211 / 6,95 | 0,0 / 0,0 / 0,6 | 3 |
| gt3 | `gt3_crest` | 0,0 / 0,142 / 453,14 | 0,0 / 0,0 / 0,0 | 3 |
| gt3 | `gt3_flare` | 5,0 / 4,145 / 447,49 | 0,0 / 0,0 / 0,0 | 3 |
| gt3 | `gt3_ion` | 0,0 / 0,141 / 418,35 | 0,0 / 0,0 / 93,0 | 3 |
| gt3 | `gt3_mesa` | 0,11 / 5,92 / 365,9 | 0,0 / 0,0 / 13,0 | 3 |
| gt3 | `gt3_ridge` | 0,14 / 0,108 / 355,15 | 0,0 / 0,0 / 74,0 | 3 |
| formula | `ax26_style_0` | 0,0 / 4,92 / 167,10 | 0,0 / 0,0 / 32,0 | 3 |
| formula | `ax26_style_1` | 0,15 / 0,119 / 222,17 | 0,0 / 0,0 / 42,0 | 3 |
| formula | `ax26_style_2` | 0,11 / 4,89 / 158,15 | 0,0 / 0,0 / 27,0 | 3 |
| formula | `ax26_style_3` | 0,1 / 8,99 / 206,17 | 0,0 / 0,0 / 34,0 | 3 |
| formula | `ax26_style_4` | 0,7 / 0,124 / 121,18 | 0,0 / 0,0 / 28,0 | 3 |

Mustang GT は同条件で車内・外を1回ずつ再録した。車内の主 WAV と3ステムはすべて元の録音と同じ SHA-256。車外の基準／再録で、6,375 rpmの戻し帯の重心差は1.62 Hz、次数別の最大差は0.26 dB（10.5次）、不等間隔の比の差は0.01 dB、主 WAV の true peak の差は0.08 dBだった。車内外の証拠は `target/sound/baseline/repeat/road/road_mustang/`。

24台・1080pの性能測定は、Mustang の較正が止まっている状況で基準測定を優先しすぎたため、中断した。条件を満たす反復測定および調整後との比較は未実施。
## ADD4 統合後の測定

全車作業に使う基準は、ADD4 を含む `0497603c` を作業ブランチへ統合した `efc17e63`。旧表の基準からシミュレーションと車種構成が更新されているため、この基準のダイジェスト、録音、性能を比較に使う。旧表の値は以前の Mustang 作業の記録として残す。

Development のビルドは成功。測定は `target/sound/baseline/roster27/` に保存。固定時間刻みの初回車内90秒の録音は26種類で成功し、Revuelto は270秒でタイムアウトした。Revuelto は同じ固定時間刻み・シード・車内・ステムで制限時間を延ばし、`retry-fixed/road/road_revuelto/` に90.000秒の再録が完了。合計27種類。初回の測定時には別作業による CPU とメモリの負荷があり、性能結果には使わない。

既存の27種類の車内エンジンステムを現在の解析コードで処理した。全162条件のうち、加速は39/81条件、アクセルオフは59/81条件に測定窓がある。各次数の中央値は録音に対応する `cabin.bands.csv`、重心・不等間隔成分・上位次数の一覧は `roster27/cabin-bands.csv` に保存した。以下は limiter の35%／60%／85%（各±4ポイント）の窓数。0はその録音に判定可能な窓がなかった条件。

| ID | 加速 ≥0.8 | アクセルオフ ≤0.1 |
|---|---|---|
| `road_supra` | 0 / 1 / 170 | 0 / 178 / 66 |
| `road_z` | 0 / 2 / 212 | 0 / 99 / 36 |
| `road_mustang` | 0 / 0 / 104 | 0 / 175 / 55 |
| `road_m2` | 0 / 0 / 99 | 0 / 154 / 66 |
| `road_718` | 0 / 16 / 79 | 0 / 114 / 54 |
| `road_r8` | 0 / 4 / 90 | 9 / 132 / 63 |
| `road_gtr` | 0 / 12 / 95 | 4 / 156 / 73 |
| `road_fl5` | 0 / 0 / 172 | 0 / 89 / 12 |
| `road_gr86` | 0 / 8 / 296 | 0 / 106 / 48 |
| `road_zr1` | 0 / 0 / 10 | 0 / 143 / 87 |
| `road_camaro_zl1` | 0 / 0 / 52 | 0 / 102 / 58 |
| `road_db11` | 0 / 3 / 64 | 0 / 147 / 79 |
| `road_mc20` | 0 / 0 / 0 | 0 / 170 / 47 |
| `road_296gtb` | 0 / 0 / 0 | 0 / 106 / 107 |
| `road_765lt` | 0 / 0 / 24 | 0 / 174 / 21 |
| `road_revuelto` | 0 / 0 / 44 | 0 / 138 / 78 |
| `road_charger70` | 0 / 0 / 0 | 0 / 76 / 129 |
| `gt3_crest` | 0 / 0 / 457 | 0 / 140 / 14 |
| `gt3_flare` | 5 / 4 / 428 | 10 / 129 / 41 |
| `gt3_ridge` | 0 / 1 / 326 | 0 / 126 / 20 |
| `gt3_mesa` | 0 / 6 / 346 | 4 / 126 / 2 |
| `gt3_ion` | 0 / 0 / 420 | 0 / 150 / 28 |
| `ax26_style_0` | 0 / 4 / 171 | 0 / 92 / 10 |
| `ax26_style_1` | 0 / 0 / 233 | 15 / 134 / 28 |
| `ax26_style_2` | 0 / 8 / 189 | 0 / 101 / 22 |
| `ax26_style_3` | 0 / 10 / 213 | 0 / 97 / 19 |
| `ax26_style_4` | 0 / 8 / 143 | 0 / 122 / 20 |

車内の加速35%帯は Flare のみ。既存の車外録音と他の走行区間のテレメトリーを先に確認し、新規録音は実車の比較区間が取れてアプリ側に窓が不足する条件に絞る。

先に読み込めた24種類の基準車内録音の最初の5秒を測定したところ、23種類が −1 dBTP を超えた。範囲は −3.18〜−0.13 dBTP。正式な全区間結果は別途測る。調整車だけで生じた差ではないことを確認するための基準値として `cabin-start-peaks.csv` に記録した。

`cargo test --release` は既知の `formula_narrow_outward_wall_can_recover_when_clear` で中断。そこまでに1,035件合格、1件失敗、153件無視。後続のテストは未確認。ログは `roster27/cargo-test-release.log`。音の変更は `efc17e63` から crates、仕様データ、FFI に差分がない。

| プリセット | ticks | 基準 digest |
|---|---:|---|
| legacy | 9000 | `de2849f867ef4b10` |
| app5 | 30000 | `89e419731923fcdd` |
| gt3_5 | 30000 | `ba68f18d7591ea8b` |
| gt3_5_rain | 30000 | `59296da2ac3085b8` |
| gt3_8 | 48000 | `96f3d22bae90d867` |
| road | 30000 | `c4ce7b4b2b12b5e7` |
| road_rain | 30000 | `d12127783ee421b4` |

`gt3_5` は2回一致。仮の `audit_digest.rs` は削除済み。結果は `roster27/digest-results.txt`。
