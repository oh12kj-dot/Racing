# 合成音の変更前の基準

2026-12-25、KJPC。開始時の作業ツリーは `oh12kj-dot/improve-vehicle-synth-audio`、未コミット変更なし、HEAD は `b661df4bdf3dd89a965596b27efa5f3e3bd563c1`。同じコミットを `origin/master` から取り、`sound-real-20261225` を作成した。ADD4 はこの基準に含まれないので Road Sport は13車種。NumPy 2.5.5 の import を確認した。

## 容量チェック

初回は共有作業ツリーの整理候補16件で FAIL。主チェックアウトの統合済み `build/road8-1225/src` はローカル専用ファイルがないことを確認して通常の `git worktree remove` で整理した。KJ の承認後、Supra の `target/` 直下12件を主チェックアウト内の `build/retention-manifests/supra-production-desktop-target-20261225` に保全し、統合済み `build/supra-production-desktop` を整理した。対象ブランチの参照は残した。作業ツリーでの再実行は `0 FAIL, 1 WARN`（候補13件）。

## Cargo release

`cargo test --release --no-fail-fast` は 1,193 成功、1 失敗、156 スキップ（終了コード101）。失敗は `paired_handover_keeps_a_real_shoulder_open` のみ。メッセージは `hard contact while releasing car 6 at 1245` で、[TODO.md の既知の失敗](../../TODO.md#既知の失敗テスト) と一致した。ログは `target/sound/baseline/cargo-test-release.log`。

## 製品プリセットのダイジェスト

依頼文の `audit_digest.rs` を一時的に配置した。基準 HEAD の API に合わせた修正は不要だった。

7条件の基準値は以下のとおり。gt3_5 は再実行でも digest と passes が一致した。変更後との比較は未実施。ログは 	arget/sound/baseline/。採取後、一時ファイル crates/sim-session/examples/audit_digest.rs を削除した。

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

参考録音の停止条件で中断した。キャプチャの計測追加、Development/Shipping のビルド、全車の録音、その再録ばらつき、24台の性能と音声バスの検証は未実施。実装変更は未着手。次回は [Design Contract](DESIGN-CONTRACT.md) に従って計測追加と変更前キャプチャから進める。

## ローカルブランチの確認

指定の `commentary-variety-2-20261223`、`venue-pa-speakers-20261225`、`venue-liveliness-2-20261221`、`road-add4-20261225`、`perf-apply-20261224` を作業ブランチに取り込んでいない。これらには基準 `origin/master` にない `RaceAudio.cpp/.h` のパス変更を確認できなかった。

`git rev-list --branches --not origin/master -- ue/Source/RaceSpectator/RaceAudio.cpp ue/Source/RaceSpectator/RaceAudio.h` で求めた15コミットを保持するローカルブランチは以下の26件。すべて取り込み対象外とした。この一覧は未統合コミットの履歴を含むブランチで、ブランチ先端で同じ差分が残っているかどうかとは別に記録した。

- `archive/racing-20261213/immersion3-root`、`archive/racing-20261213/race-speech-context-work`、`archive/racing-20261213/team-radio-work-20261212`、`archive/racing-20261213/wet-audio-work`
- `fix/broadcast-comparison`、`impl/voice-openings-1215`、`impl/voice-semantic-1214`、`kjpc-check-audit-on-master-20261223`、`test/menu-voice-1215`
- `test/pit-exit-gt3-only-1215`、`test/pit-exit-v2-1215`、`test/pit-exit-v3-1215`
- `test/pit-formula-v4-1215`、`test/pit-formula-v5-1215`、`test/pit-formula-v6-1215`、`test/pit-formula-v7-1215`、`test/pit-formula-v8-1215`、`test/pit-formula-v9-1215`
- `test/road-cabin-join-1215`、`test/road-cabin-rear-1215`、`test/road-finish-1215`、`test/road-front-optics-1215`、`test/road-glass-qa-1215`、`test/road-mirror-qa-1215`、`test/road-outline-only-1215`、`test/road-tail-optics-1215`
