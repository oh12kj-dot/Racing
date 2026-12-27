# ブランチの一覧（2026-12-26、`git fetch` のあと）

何も消していない。`master` は除く。作り方: `git for-each-ref`、`git branch -a --merged origin/master`、`gh pr list --state all`、文書（*.md）の全文検索。

分け方: **残す** = 作業フォルダが使用中、PR が開いている、または 12/23 以降のコミット。**消してよさそう** = 中身が全部 `origin/master` にあり、上のどれでもない。**分からない** = `origin/master` に無いコミットがある（`rescue/`・`archive/` は救出した控えなので、消すと戻せない）。

| 分類 | 手元 | GitHub |
|---|---|---|
| 残す | 38 | 29 |
| 消してよさそう | 121 | 3 |
| 分からない | 414 | 494 |

## 残す

| ブランチ | 最後のコミット | master に | 作業フォルダ | PR | 文書に名前 |
|---|---|---|---|---|---|
| `origin/f1-car-references-2026-12-21` | 2026-12-26 | 未 |  | #71 open |  |
| `origin/optimize-prompt-2026-12-26` | 2026-12-26 | 未 |  | #88 open |  |
| `driving-v2-20261226` | 2026-12-26 | 未 | porpoise |  |  |
| `sound-real-20261225` | 2026-12-26 | 未 | shrimp |  | あり |
| `course-vfx-20261225` | 2026-12-26 | 済 | cookiecutter |  | あり |
| `oh12kj-dot/cowrie` | 2026-12-26 | 済 | cowrie |  |  |
| `optimize-20261226` | 2026-12-26 | 済 | wt-optimize-20261226 |  |  |
| `oh12kj-dot/porpoise` | 2026-12-26 | 済 |  |  |  |
| `origin/driving-prompt-2026-12-25` | 2026-12-25 | 未 |  | #87 closed |  |
| `oh12kj-dot/cookiecutter` | 2026-12-25 | 済 |  |  |  |
| `release/trunk` | 2026-12-25 | 済 | release-trunk |  |  |
| `road-add4-20261225` | 2026-12-25 | 済 |  |  | あり |
| `commentary-variety-2-20261223` | 2026-12-25 | 未 |  |  | あり |
| `gt3-rebuild` | 2026-12-25 | 済 |  |  | あり |
| `oh12kj-dot/add-road-sport-production` | 2026-12-25 | 済 |  |  |  |
| `oh12kj-dot/improve-vehicle-synth-audio` | 2026-12-25 | 済 |  |  |  |
| `venue-pa-speakers-20261225` | 2026-12-25 | 済 |  |  | あり |
| `oh12kj-dot/question-ci-purpose` | 2026-12-25 | 未 |  |  |  |
| `origin/course-vfx-prompt-2026-12-25` | 2026-12-24 | 未 |  | #86 closed | あり |
| `origin/sound-real-prompt-2026-12-25` | 2026-12-24 | 未 |  | #85 open |  |
| `art/road-cayman-r8-gtr` | 2026-12-25 | 済 | road-cayman-r8-gtr |  | あり |
| `origin/road-add4-prompt-2026-12-24` | 2026-12-24 | 未 |  | #84 closed | あり |
| `venue-pa-replay-20261224` | 2026-12-24 | 済 |  |  | あり |
| `perf-apply-20261224` | 2026-12-24 | 済 |  |  | あり |
| `venue-pa-loudness-20261224` | 2026-12-24 | 済 |  |  | あり |
| `origin/commentary-impl-2026-12-21` | 2026-12-24 | 未 |  | #76 open | あり |
| `ci-simapp-options-20261224` | 2026-12-24 | 済 |  |  |  |
| `audit-section6-fixes-20261223` | 2026-12-24 | 済 |  | #83 closed | あり |
| `audit-section6-pr-20261223` | 2026-12-24 | 未 |  |  | あり |
| `origin/audit-section6-fixes-20261223` | 2026-12-24 | 未 |  | #83 closed | あり |
| `integration/venue-part2-20261224` | 2026-12-24 | 済 |  |  |  |
| `venue-liveliness-3-20261223` | 2026-12-24 | 済 |  |  | あり |
| `perf-study-20261223` | 2026-12-23 | 未 |  |  | あり |
| `origin/audit-section6-prompt-2026-12-23` | 2026-12-23 | 未 |  | #82 closed |  |
| `experiments/shared-driving-design-1223` | 2026-12-23 | 未 |  |  |  |
| `experiments/shared-driving-r86-003f8227` | 2026-12-23 | 未 |  |  |  |
| `origin/venue-prompt-2-from-master-2026-12-23` | 2026-12-23 | 未 |  | #81 closed |  |
| `kjpc-recommendations-20261223` | 2026-12-23 | 未 | Racing |  |  |
| `oh12kj-dot/aoyama-ring-venue-upgrades` | 2026-12-23 | 済 |  |  |  |
| `oh12kj-dot/benchmark-spectator-optimization` | 2026-12-23 | 済 |  |  |  |
| `oh12kj-dot/continue-commentary-radio` | 2026-12-23 | 済 |  |  |  |
| `oh12kj-dot/fix-audit-section6-findings` | 2026-12-23 | 済 |  |  |  |
| `oh12kj-dot/gt3-real-car-models` | 2026-12-23 | 済 |  |  |  |
| `venue-liveliness-2-20261221` | 2026-12-23 | 済 |  |  | あり |
| `kjpc-check-audit-20261222` | 2026-12-23 | 未 |  |  | あり |
| `kjpc-check-audit-on-master-20261223` | 2026-12-23 | 未 |  |  | あり |
| `art/road-z-mustang-m2` | 2026-12-23 | 未 | road-z-mustang-m2 |  | あり |
| `art/supra-production-surfaces` | 2026-12-22 | 未 | supra-production-surfaces |  |  |
| `origin/vehicle-specs-ss1le-nismo` | 2026-12-21 | 未 |  | #70 open | あり |
| `origin/fix/iphone-demo-root-audit-2026-09-27` | 2026-09-27 | 未 |  | #65 open |  |
| `origin/claude/sleepy-keller-bio593` | 2026-09-27 | 未 |  | #59 open |  |
| `origin/tmp/hybrid-visual-camera-integration-2026-09-24` | 2026-09-24 | 未 |  | #52 open |  |
| `origin/tmp/hybrid-visual-racecraft-integration-2026-09-24` | 2026-09-24 | 未 |  | #51 open |  |
| `origin/tmp/hybrid-visual-integration-2026-09-24` | 2026-09-24 | 未 |  | #50 open |  |
| `origin/tmp/fuel-mass-2026-09-24` | 2026-09-24 | 未 |  | #49 open |  |
| `origin/tmp/energy-telemetry-2026-09-24` | 2026-09-24 | 未 |  | #48 open |  |
| `origin/tmp/energy-strategy-2026-09-24` | 2026-09-24 | 未 |  | #47 open |  |
| `origin/tmp/visual-motion-audit-2026-09-23` | 2026-09-24 | 未 |  | #46 open |  |
| `origin/refactor/runtime-simplify-no-behavior-change` | 2026-09-20 | 未 |  | #44 open |  |
| `origin/fix/remove-floating-road-plate-20260919` | 2026-09-19 | 未 |  | #43 open |  |
| `origin/audit/realism-damage-model-v2-20260918` | 2026-09-18 | 未 |  | #35 open |  |
| `origin/remove/qualifying-session-20260918` | 2026-09-18 | 未 |  | #31 open |  |
| `origin/remove-startup-qualifying-20260918` | 2026-09-18 | 未 |  | #30 open |  |
| `origin/fix/remove-101kmh-speed-lock` | 2026-09-17 | 未 |  | #27 open |  |
| `origin/audit/post-merge-spin-ownership-20260916` | 2026-09-16 | 未 |  | #23 open |  |
| `origin/fix/scenery-clearance-contact-shadows` | 2026-09-15 | 未 |  | #11 open |  |
| `origin/fix-pit-road-radio-dialogue-damage-limp-2026-09-15` | 2026-09-15 | 未 |  | #6 open |  |

## 消してよさそう

| ブランチ | 最後のコミット | master に | 作業フォルダ | PR | 文書に名前 |
|---|---|---|---|---|---|
| `deploy/supra-production-desktop` | 2026-12-22 | 済 |  |  |  |
| `oh12kj-dot/verify-audit-pr-78` | 2026-12-22 | 済 |  |  |  |
| `releases/shared-pace-provenance-20261222` | 2026-12-22 | 済 |  |  |  |
| `oh12kj-dot/tilapia` | 2026-12-21 | 済 |  |  |  |
| `origin/car-references-gt3-2026-12-21` | 2026-12-21 | 済 |  | #72 closed | あり |
| `origin/car-references-2026-12-20` | 2026-12-21 | 済 |  | #69 merged | あり |
| `fix/supra-desktop-overlap` | 2026-12-21 | 済 |  |  |  |
| `oh12kj-dot/cusk` | 2026-12-21 | 済 |  |  |  |
| `candidate/f1-ribbon-1221-2169ec44` | 2026-12-21 | 済 |  |  |  |
| `origin/release/trunk` | 2026-12-20 | 済 |  |  |  |
| `oh12kj-dot/audit-production-car-specs` | 2026-12-20 | 済 |  |  | あり |
| `dot/f1-v4-master-b3ccc6d6` | 2026-12-20 | 済 |  |  |  |
| `dot/f1-v4-live-1f8dbdfd` | 2026-12-20 | 済 |  |  |  |
| `guard/dist-overwrite` | 2026-12-20 | 済 |  |  |  |
| `tmp/photoreal-merge` | 2026-12-20 | 済 |  |  |  |
| `oh12kj-dot/feat-garage-car-color` | 2026-12-20 | 済 |  |  |  |
| `dot/f1-pit-abi4-1220` | 2026-12-20 | 済 |  |  |  |
| `oh12kj-dot/fix-vehicle-controls` | 2026-12-19 | 済 |  |  |  |
| `oh12kj-dot/improve-photoreal-car-model` | 2026-12-19 | 済 |  |  | あり |
| `release/final-1219` | 2026-12-19 | 済 |  |  |  |
| `integration/photoreal-current-1219` | 2026-12-19 | 済 |  |  |  |
| `release/merged-1219` | 2026-12-19 | 済 |  |  |  |
| `fix/broadcast-improvements-d3` | 2026-12-19 | 済 |  |  | あり |
| `deploy/master-latest` | 2026-12-19 | 済 |  |  |  |
| `fix/ireland-bank` | 2026-12-19 | 済 |  |  |  |
| `dot/astra62-proven-road-and-pit-on-weather` | 2026-12-19 | 済 |  |  |  |
| `dot/astra62-narrow-three-on-weather` | 2026-12-19 | 済 |  |  |  |
| `dot/astra62-weather-camaro-optics-brow` | 2026-12-19 | 済 |  |  |  |
| `dot/astra62-weather-euro-local-smoke` | 2026-12-19 | 済 |  |  |  |
| `dot/astra62-db-mc-local-fixes` | 2026-12-19 | 済 |  |  |  |
| `dot/astra62-camaro-exact-optics` | 2026-12-19 | 済 |  |  |  |
| `dot/astra62-road-camaro-only-8e5a` | 2026-12-19 | 済 |  |  |  |
| `dot/astra62-road-db11-only-8e5a` | 2026-12-19 | 済 |  |  |  |
| `dot/8e5a1e0e-weather-damage-qa` | 2026-12-19 | 済 |  |  |  |
| `dot/all-class-damage` | 2026-12-19 | 済 |  |  |  |
| `feat/female-intonation` | 2026-12-19 | 済 |  |  |  |
| `fix/topic-reuse` | 2026-12-19 | 済 |  |  |  |
| `feat/commentary-p456` | 2026-12-19 | 済 |  |  |  |
| `dot/all-class-weather-menu` | 2026-12-19 | 済 |  |  |  |
| `dot/road-four-plus-broadcast` | 2026-12-18 | 済 |  |  |  |
| `feat/broadcast-mix` | 2026-12-18 | 済 |  |  |  |
| `fix/callout-surname` | 2026-12-18 | 済 |  |  |  |
| `feat/broadcast-intonation` | 2026-12-18 | 済 |  |  |  |
| `fix/pit-off-and-flags` | 2026-12-18 | 済 |  |  |  |
| `feat/photoreal-grade-1217` | 2026-12-18 | 済 |  |  |  |
| `integ/commentary-gaps-1217` | 2026-12-17 | 済 |  |  |  |
| `feat/hdr-output` | 2026-12-17 | 済 |  |  | あり |
| `fix/commentary-screen-match` | 2026-12-17 | 済 |  |  |  |
| `feat/freecam-right-drag` | 2026-12-16 | 済 |  |  | あり |
| `art/sky-pause-1216` | 2026-12-16 | 済 |  |  |  |
| `art/livery-1216` | 2026-12-16 | 済 |  |  |  |
| `art/hud-1216` | 2026-12-16 | 済 |  |  |  |
| `art/dust-readability-1216` | 2026-12-16 | 済 |  |  |  |
| `art/spectator-reactions-1216` | 2026-12-16 | 済 |  |  |  |
| `feat/broadcast-lively-1216` | 2026-12-16 | 済 |  |  |  |
| `feat/radio-variety-1216` | 2026-12-16 | 済 |  |  |  |
| `release/gt3-pace-1216` | 2026-12-16 | 済 |  |  |  |
| `art/spectator-shapes-1216` | 2026-12-16 | 済 |  |  |  |
| `fix/formula-grid-observed-1216` | 2026-12-16 | 済 |  |  |  |
| `release/convoy-current-1216` | 2026-12-16 | 済 |  |  |  |
| `fix/formula-pit-established-1216` | 2026-12-16 | 済 |  |  |  |
| `fix/formula-pit-observed-1216` | 2026-12-16 | 済 |  |  |  |
| `exp/gt3-combined-paired-1216` | 2026-12-16 | 済 |  |  |  |
| `fix/formula-release-integration-1216` | 2026-12-16 | 済 |  |  |  |
| `fix/start-verified-1216` | 2026-12-16 | 済 |  |  |  |
| `diag/speech-drop-log` | 2026-12-16 | 済 |  |  |  |
| `t3/isolate-spectator-render-load` | 2026-12-16 | 済 |  |  | あり |
| `validation/start-coast-on-ca8d-1216` | 2026-12-16 | 済 |  |  |  |
| `release/racecraft-validated-1215` | 2026-12-16 | 済 |  |  |  |
| `t3/optimize-crowd-animation-1` | 2026-12-16 | 済 |  |  | あり |
| `t3/optimize-crowd-animation` | 2026-12-16 | 済 |  |  | あり |
| `fix/voice-and-heli-20261215` | 2026-12-16 | 済 |  |  | あり |
| `diag/gt3-pit-handoff-current-1215` | 2026-12-15 | 済 |  |  |  |
| `release/road-closure-qualified-1215` | 2026-12-15 | 済 |  |  |  |
| `fix/formula-crew-stance-1215` | 2026-12-15 | 済 |  |  |  |
| `codex/course-graphics-improvements` | 2026-12-15 | 済 |  |  | あり |
| `fix/formula-pit-fixture-1215` | 2026-12-15 | 済 |  |  |  |
| `art/people-motion-1215` | 2026-12-15 | 済 |  |  |  |
| `art/road-axle-buck-1215` | 2026-12-15 | 済 |  |  |  |
| `integration/road-refresh-1215` | 2026-12-15 | 済 |  |  |  |
| `art/road-studio-1215` | 2026-12-15 | 済 |  |  |  |
| `art/road-prod-persistent-1215` | 2026-12-15 | 済 |  |  |  |
| `impl/road-nine-ue-1215` | 2026-12-15 | 済 |  |  |  |
| `release/road-cabin-join-1215` | 2026-12-15 | 済 |  |  |  |
| `release/pit-formula-v9-1215` | 2026-12-15 | 済 |  |  |  |
| `release/pit-formula-v8-1215` | 2026-12-15 | 済 |  |  |  |
| `release/road-finish-1215` | 2026-12-15 | 済 |  |  |  |
| `release/road-front-optics-1215` | 2026-12-15 | 済 |  |  |  |
| `release/road-tail-optics-1215` | 2026-12-15 | 済 |  |  |  |
| `release/pit-exit-gt3-only-1215` | 2026-12-15 | 済 |  |  |  |
| `release/road-cabin-rear-1215` | 2026-12-15 | 済 |  |  |  |
| `release/road-outline-only-1215` | 2026-12-15 | 済 |  |  |  |
| `release/start-menu-1215` | 2026-12-15 | 済 |  |  |  |
| `impl/voice-openings-compose-1215` | 2026-12-15 | 済 |  |  |  |
| `release/formula-pit-1215` | 2026-12-15 | 済 |  |  |  |
| `release/voice-crew-1214` | 2026-12-14 | 済 |  |  |  |
| `release/pit-gt3-1214` | 2026-12-14 | 済 |  |  |  |
| `feature/astra-formula-1214` | 2026-12-14 | 済 |  |  |  |
| `claude/radio-variations-20261213` | 2026-12-13 | 済 |  |  |  |
| `release/astra-race-realism-1213` | 2026-12-13 | 済 |  |  |  |
| `fix/intro-after-load-1213` | 2026-12-13 | 済 |  |  |  |
| `integration/astra-clear-road-dry-1213` | 2026-12-13 | 済 |  |  |  |
| `art/astra-aoyama-1213` | 2026-12-13 | 済 |  |  |  |
| `integration/astra-clear-road-1213` | 2026-12-13 | 済 |  |  |  |
| `integration/astra-side-pair-1213` | 2026-12-13 | 済 |  |  |  |
| `art/astra-photoreal-1213` | 2026-12-13 | 済 |  |  |  |
| `integration/astra-held-1213` | 2026-12-13 | 済 |  |  |  |
| `release/gt3-fidelity-1213` | 2026-12-13 | 済 |  |  |  |
| `integration/astra-gt3-groundup-1213` | 2026-12-13 | 済 |  |  |  |
| `integration/astra-corridor-1213` | 2026-12-13 | 済 |  |  |  |
| `integration/astra-gt3-crest-pilot-1213` | 2026-12-13 | 済 |  |  |  |
| `integration/astra-driving-release-1213` | 2026-12-13 | 済 |  |  |  |
| `integration/astra-driving-1213` | 2026-12-13 | 済 |  |  |  |
| `codex/astra-venue-people-1213` | 2026-12-13 | 済 |  |  |  |
| `art/astra-gt3-groundup-1213` | 2026-12-13 | 済 |  |  |  |
| `art/astra-gt3-realism-1213` | 2026-12-13 | 済 |  |  |  |
| `integration/pit-broadcast-1213` | 2026-12-13 | 済 |  |  |  |
| `claude/app1-g0` | 2026-12-13 | 済 |  |  | あり |
| `gt3-number-panel` | 2026-12-13 | 済 |  |  |  |
| `wet-water-redesign` | 2026-12-13 | 済 |  |  |  |
| `rain-visual-local` | 2026-12-13 | 済 |  |  |  |
| `gt3-face-local` | 2026-12-13 | 済 |  |  |  |
| `immersive-venue-local` | 2026-12-12 | 済 |  |  |  |
| `worktree-agent-ac8ac8f525aeb2f89` | 2026-09-28 | 済 |  |  |  |

## 分からない

| ブランチ | 最後のコミット | master に | 作業フォルダ | PR | 文書に名前 |
|---|---|---|---|---|---|
| `origin/perf-study-prompt-2026-12-23` | 2026-12-22 | 未 |  | #80 closed |  |
| `art/road-supra-reference-rebuild` | 2026-12-22 | 未 |  |  | あり |
| `origin/kjpc-check-prompt-2026-12-22` | 2026-12-22 | 未 |  | #79 closed |  |
| `rescue/racecraft-r86-paired-native-clean-1222` | 2026-12-22 | 未 |  |  |  |
| `rescue/racecraft-r85-joint-factor-eye-1222` | 2026-12-22 | 未 |  |  |  |
| `rescue/racecraft-r82-native-hard-only-1222` | 2026-12-22 | 未 |  |  |  |
| `rescue/racecraft-r80-atomic-factor-source-1222` | 2026-12-22 | 未 |  |  |  |
| `rescue/racecraft-r79-current-column-paired-traffic-1222` | 2026-12-22 | 未 |  |  |  |
| `rescue/racecraft-r73-observed-pressure-contract-1222` | 2026-12-22 | 未 |  |  |  |
| `rescue/racecraft-r67-grid-shape-merges-1222` | 2026-12-22 | 未 |  |  |  |
| `rescue/racecraft-r62-real-field-sight-1222` | 2026-12-22 | 未 |  |  |  |
| `rescue/racecraft-r58-native-choice-1222` | 2026-12-22 | 未 |  |  |  |
| `rescue/racecraft-r54-normalized-control-1222` | 2026-12-22 | 未 |  |  |  |
| `rescue/racecraft-r49-field-1222` | 2026-12-22 | 未 |  |  |  |
| `rescue/racecraft-r43-cells-1222` | 2026-12-22 | 未 |  |  |  |
| `rescue/racecraft-r40-cells-1222` | 2026-12-22 | 未 |  |  |  |
| `rescue/racecraft-r35-cells-1222` | 2026-12-22 | 未 |  |  |  |
| `rescue/racecraft-r32-closed-loop-1222` | 2026-12-22 | 未 |  |  |  |
| `rescue/racecraft-r26-corridor-proof-1222` | 2026-12-22 | 未 |  |  |  |
| `rescue/racecraft-r22-atomic-source-1222` | 2026-12-22 | 未 |  |  |  |
| `rescue/racecraft-r19-behavior-1222` | 2026-12-22 | 未 |  |  |  |
| `origin/audit-prompt-2026-12-21` | 2026-12-21 | 未 |  | #77 closed |  |
| `origin/commentary-variety-2026-12-21` | 2026-12-21 | 未 |  | #74 closed | あり |
| `origin/venue-liveliness-2026-12-21` | 2026-12-21 | 未 |  | #73 closed |  |
| `rescue/20261221-backup-wt-backup-20261217-racing-gt3-reserve-lab` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-20261217-racing-gt3-reserve-lab` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-20261217-racing-gt3-atomic-lab` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-20261217-racing-gt3-atomic-lab` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-mq2` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-mq2` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-21-launch-control-causality-1220` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-21-launch-control-causality-1220` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-18-callout` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-18-callout` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-16-startshared766` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-16-startshared766` | 2026-12-21 | 未 |  |  |  |
| `audit/gt3-launch-actuator-1217` | 2026-12-21 | 未 |  |  |  |
| `origin/audit/gt3-launch-actuator-1217` | 2026-12-21 | 未 |  |  |  |
| `fix/formula-pit-aligning-1216` | 2026-12-21 | 未 |  |  |  |
| `origin/fix/formula-pit-aligning-1216` | 2026-12-21 | 未 |  |  |  |
| `fix/formula-pit-additive-1216` | 2026-12-21 | 未 |  |  |  |
| `origin/fix/formula-pit-additive-1216` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-16-formulapit1216` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-16-formulapit1216` | 2026-12-21 | 未 |  |  |  |
| `deploy/supra-desktop-4d4ebcc3` | 2026-12-21 | 未 |  |  |  |
| `origin/deploy/supra-desktop-4d4ebcc3` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-shared-racecraft-src` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-shared-racecraft-src` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-shared-racecraft-authority` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-shared-racecraft-authority` | 2026-12-21 | 未 |  |  |  |
| `origin/art/road-supra-reference-rebuild` | 2026-12-21 | 未 |  |  | あり |
| `rescue/20261221-backup-wt-backup-2026-12-20-plain-racing-weather-damage-native-0e34794d` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-20-plain-racing-weather-damage-native-0e34794d` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-20-plain-racing-radio-import-1214` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-20-plain-racing-radio-import-1214` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-20-plain-racing-ireland-merge-release-c3179bed` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-20-plain-racing-ireland-merge-release-c3179bed` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-20-plain-racing-formula-pit-ingress-drop` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-20-plain-racing-formula-pit-ingress-drop` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-20-plain-racing-astra-other-road-dec19` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-20-plain-racing-astra-other-road-dec19` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-20-t3-cb8aa0ba-1a02cb9ddafeb546` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-20-t3-cb8aa0ba-1a02cb9ddafeb546` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-20-t3-33a2f93c-a982861d9f64cf18` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-20-t3-33a2f93c-a982861d9f64cf18` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-20-racing-start-peer-audit-526a` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-20-racing-start-peer-audit-526a` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-20-racing-sol-road-native-eye` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-20-racing-sol-road-native-eye` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-20-racing-sol-racecraft-1218` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-20-racing-sol-racecraft-1218` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-20-racing-sol-joint-1218` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-20-racing-sol-joint-1218` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-20-racing-gt3-tach-4526` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-20-racing-gt3-tach-4526` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-20-racing-capacity-stress-526a` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-20-racing-capacity-stress-526a` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-20-r-road4-cause-1217` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-20-r-road4-cause-1217` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-20-r-road3-queue-1217` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-20-r-road3-queue-1217` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-20-r-road-native-1218` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-20-r-road-native-1218` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-20-r-road-envelope-1218` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-20-r-road-envelope-1218` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-20-r-road-authority-3c29` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-20-r-road-authority-3c29` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-20-r-road-abort-age-1218` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-20-r-road-abort-age-1218` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-20-r-formula-pitfps-1217` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-20-r-formula-pitfps-1217` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-20-r-f1route-1218` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-20-r-f1route-1218` | 2026-12-21 | 未 |  |  |  |
| `impl/start-menu-layout-1215` | 2026-12-21 | 未 |  |  |  |
| `origin/impl/start-menu-layout-1215` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-15-road-ui-five-1214` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-15-road-ui-five-1214` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-15-road-launch-lab-1214` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-15-road-launch-lab-1214` | 2026-12-21 | 未 |  |  |  |
| `impl/pit-team-strategy-v2-1214` | 2026-12-21 | 未 |  |  |  |
| `origin/impl/pit-team-strategy-v2-1214` | 2026-12-21 | 未 |  |  |  |
| `impl/pit-team-strategy-1214` | 2026-12-21 | 未 |  |  |  |
| `origin/impl/pit-team-strategy-1214` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-15-pit-formula-v4-delta-1215` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-15-pit-formula-v4-delta-1215` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-15-pit-formula-gt3freeze-1214` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-15-pit-formula-gt3freeze-1214` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-15-pit-crew-gt3-only-1215` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-15-pit-crew-gt3-only-1215` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-15-pit-crew-clear-1215` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-15-pit-crew-clear-1215` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-15-gt3-wheel-observe-1216` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-15-gt3-wheel-observe-1216` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-15-gt3-launch-causes-1216` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-15-gt3-launch-causes-1216` | 2026-12-21 | 未 |  |  |  |
| `integration/git-sync-1213` | 2026-12-21 | 未 |  |  |  |
| `origin/integration/git-sync-1213` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-15-formula-wear-audit-1214` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-15-formula-wear-audit-1214` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-backup-wt-backup-2026-12-15-f1-paired-stock-1216` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-backup-wt-backup-2026-12-15-f1-paired-stock-1216` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/tow-retro-proof-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/tow-retro-proof-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/tow-permission-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/tow-permission-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/stall-queue-static-eye-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/stall-queue-static-eye-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/stall-queue-force-stock-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/stall-queue-force-stock-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/slow-weave-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/slow-weave-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/shared-path-contract-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/shared-path-contract-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/retirement-eye-force-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/retirement-eye-force-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/rejoin-asphalt-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/rejoin-asphalt-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/recoverer-rear-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/recoverer-rear-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/recoverer-guard-integration-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/recoverer-guard-integration-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/race-speech-context-work` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/race-speech-context-work` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/race-passing-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/race-passing-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/race-dynamics-review-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/race-dynamics-review-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/race-dynamics-promotion-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/race-dynamics-promotion-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/queue-release-final-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/queue-release-final-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/pit-brisk-work` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/pit-brisk-work` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/pass-reach-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/pass-reach-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/owned-offset-shipped-observer-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/owned-offset-shipped-observer-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/owned-offset-retro-a4-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/owned-offset-retro-a4-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/owned-offset-retro-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/owned-offset-retro-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/immersion3-root` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/immersion3-root` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/gt3-edge-lift-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/gt3-edge-lift-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/green-preparation-clean-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/green-preparation-clean-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/green-low-bypass-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/green-low-bypass-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/engagement-realisation-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/engagement-realisation-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/contact-consequence-tactic-1213` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/contact-consequence-tactic-1213` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/broadcast-lifecycle-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/broadcast-lifecycle-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/active-snake-narrow-force-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/active-snake-narrow-force-20261212` | 2026-12-21 | 未 |  |  |  |
| `archive/racing-20261213/active-snake-force-20261212` | 2026-12-21 | 未 |  |  |  |
| `origin/archive/racing-20261213/active-snake-force-20261212` | 2026-12-21 | 未 |  |  |  |
| `oh12kj-dot/improve-photoreal-car-model-2` | 2026-12-21 | 未 |  |  | あり |
| `origin/oh12kj-dot/improve-photoreal-car-model-2` | 2026-12-21 | 未 |  |  | あり |
| `art/photoreal-garage-candidate` | 2026-12-21 | 未 |  |  | あり |
| `origin/art/photoreal-garage-candidate` | 2026-12-21 | 未 |  |  | あり |
| `rescue/20261221-mahimahi-landmark-release-8c497cc8` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-mahimahi-landmark-release-8c497cc8` | 2026-12-21 | 未 |  |  |  |
| `oh12kj-dot/improve-track-environment-graphics` | 2026-12-21 | 未 |  |  |  |
| `origin/oh12kj-dot/improve-track-environment-graphics` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-wt-gt3-max-1220` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-wt-gt3-max-1220` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-wt-driving-gt3-1220` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-wt-driving-gt3-1220` | 2026-12-21 | 未 |  |  |  |
| `art/venue-ground-1215` | 2026-12-21 | 未 |  |  |  |
| `origin/art/venue-ground-1215` | 2026-12-21 | 未 |  |  |  |
| `integration/vehicle-f-check-1219` | 2026-12-21 | 未 |  |  |  |
| `origin/integration/vehicle-f-check-1219` | 2026-12-21 | 未 |  |  |  |
| `research/grid-relative-spin-proof-1216` | 2026-12-21 | 未 |  |  |  |
| `origin/research/grid-relative-spin-proof-1216` | 2026-12-21 | 未 |  |  |  |
| `research/settled-grid-attack-1216` | 2026-12-21 | 未 |  |  |  |
| `origin/research/settled-grid-attack-1216` | 2026-12-21 | 未 |  |  |  |
| `research/visible-braking-formula-witness-1216` | 2026-12-21 | 未 |  |  |  |
| `origin/research/visible-braking-formula-witness-1216` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-startribbonrisk` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-startribbonrisk` | 2026-12-21 | 未 |  |  |  |
| `fix/start-ribbon-projected-body-1216` | 2026-12-21 | 未 |  |  |  |
| `origin/fix/start-ribbon-projected-body-1216` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-startribbonchoice` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-startribbonchoice` | 2026-12-21 | 未 |  |  |  |
| `fix/start-swept-yield-ablation-1215` | 2026-12-21 | 未 |  |  |  |
| `origin/fix/start-swept-yield-ablation-1215` | 2026-12-21 | 未 |  |  |  |
| `fix/start-racecraft-lined-handover-1215` | 2026-12-21 | 未 |  |  |  |
| `origin/fix/start-racecraft-lined-handover-1215` | 2026-12-21 | 未 |  |  |  |
| `fix/start-racecraft-finite-opening-1215` | 2026-12-21 | 未 |  |  |  |
| `origin/fix/start-racecraft-finite-opening-1215` | 2026-12-21 | 未 |  |  |  |
| `fix/start-racecraft-reuse-1215` | 2026-12-21 | 未 |  |  |  |
| `origin/fix/start-racecraft-reuse-1215` | 2026-12-21 | 未 |  |  |  |
| `fix/start-racecraft-1215` | 2026-12-21 | 未 |  |  |  |
| `origin/fix/start-racecraft-1215` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-startpublication766` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-startpublication766` | 2026-12-21 | 未 |  |  |  |
| `research/start-path-choice-preservation-1216` | 2026-12-21 | 未 |  |  |  |
| `origin/research/start-path-choice-preservation-1216` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-startparallelshadow` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-startparallelshadow` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-startparallelablation` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-startparallelablation` | 2026-12-21 | 未 |  |  |  |
| `research/actual-parallel-room-1216` | 2026-12-21 | 未 |  |  |  |
| `origin/research/actual-parallel-room-1216` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-startownership766` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-startownership766` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-startneutralmerge` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-startneutralmerge` | 2026-12-21 | 未 |  |  |  |
| `research/first-merge-hazard-readout-1216` | 2026-12-21 | 未 |  |  |  |
| `origin/research/first-merge-hazard-readout-1216` | 2026-12-21 | 未 |  |  |  |
| `research/progress-aware-launch-latch-1216` | 2026-12-21 | 未 |  |  |  |
| `origin/research/progress-aware-launch-latch-1216` | 2026-12-21 | 未 |  |  |  |
| `research/visible-headway-1216` | 2026-12-21 | 未 |  |  |  |
| `origin/research/visible-headway-1216` | 2026-12-21 | 未 |  |  |  |
| `research/grid-hazard-readout-1216` | 2026-12-21 | 未 |  |  |  |
| `origin/research/grid-hazard-readout-1216` | 2026-12-21 | 未 |  |  |  |
| `research/stock-hairpin-control-1216` | 2026-12-21 | 未 |  |  |  |
| `origin/research/stock-hairpin-control-1216` | 2026-12-21 | 未 |  |  |  |
| `fix/start-grid-physical-axis-1216` | 2026-12-21 | 未 |  |  |  |
| `origin/fix/start-grid-physical-axis-1216` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-startforwardyield` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-startforwardyield` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-startdefer766` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-startdefer766` | 2026-12-21 | 未 |  |  |  |
| `research/clutch-hazard-proof-1216` | 2026-12-21 | 未 |  |  |  |
| `origin/research/clutch-hazard-proof-1216` | 2026-12-21 | 未 |  |  |  |
| `research/first-merge-choice-shadow-1216` | 2026-12-21 | 未 |  |  |  |
| `origin/research/first-merge-choice-shadow-1216` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-sol-driving-audit-1220-haz-note-wt` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-sol-driving-audit-1220-haz-note-wt` | 2026-12-21 | 未 |  |  |  |
| `diag/road-spin-57631-1215` | 2026-12-21 | 未 |  |  |  |
| `origin/diag/road-spin-57631-1215` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-roadauditcurrent` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-roadauditcurrent` | 2026-12-21 | 未 |  |  |  |
| `diag/road-abort-witness-1215` | 2026-12-21 | 未 |  |  |  |
| `origin/diag/road-abort-witness-1215` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-road-unified-stock` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-road-unified-stock` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-road-max-1220` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-road-max-1220` | 2026-12-21 | 未 |  |  |  |
| `fix/gt3-on-track-pit-retirement-1215` | 2026-12-21 | 未 |  |  |  |
| `origin/fix/gt3-on-track-pit-retirement-1215` | 2026-12-21 | 未 |  |  |  |
| `impl/pit-team-strategy-v4-1214` | 2026-12-21 | 未 |  |  |  |
| `origin/impl/pit-team-strategy-v4-1214` | 2026-12-21 | 未 |  |  |  |
| `impl/pit-team-strategy-v3-1214` | 2026-12-21 | 未 |  |  |  |
| `origin/impl/pit-team-strategy-v3-1214` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-pit-release-audit-1214` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-pit-release-audit-1214` | 2026-12-21 | 未 |  |  |  |
| `impl/pit-path-release-1214` | 2026-12-21 | 未 |  |  |  |
| `origin/impl/pit-path-release-1214` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-pit-path-joint-probe-1214` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-pit-path-joint-probe-1214` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-pit-formula-seed3-trace-1214` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-pit-formula-seed3-trace-1214` | 2026-12-21 | 未 |  |  |  |
| `fix/moving-return-ribbon-766` | 2026-12-21 | 未 |  |  |  |
| `origin/fix/moving-return-ribbon-766` | 2026-12-21 | 未 |  |  |  |
| `integration/latest-visual-1219` | 2026-12-21 | 未 |  |  |  |
| `origin/integration/latest-visual-1219` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-formulapitstate` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-formulapitstate` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-formulapitp40` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-formulapitp40` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-formulapitobserved` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-formulapitobserved` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-formulapitnarrow` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-formulapitnarrow` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-formulapit550` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-formulapit550` | 2026-12-21 | 未 |  |  |  |
| `lab/astra-f1gt-standing-1216` | 2026-12-21 | 未 |  |  |  |
| `origin/lab/astra-f1gt-standing-1216` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-f1-racecraft-max-1220-work` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-f1-racecraft-max-1220-work` | 2026-12-21 | 未 |  |  |  |
| `diag/eye-queue-1215` | 2026-12-21 | 未 |  |  |  |
| `origin/diag/eye-queue-1215` | 2026-12-21 | 未 |  |  |  |
| `rescue/20261221-brisk-box-departure-1213` | 2026-12-21 | 未 |  |  |  |
| `origin/rescue/20261221-brisk-box-departure-1213` | 2026-12-21 | 未 |  |  |  |
| `fix/observed-braking-chain-766` | 2026-12-21 | 未 |  |  |  |
| `origin/fix/observed-braking-chain-766` | 2026-12-21 | 未 |  |  |  |
| `fix/attack-paint-route-766` | 2026-12-21 | 未 |  |  |  |
| `origin/fix/attack-paint-route-766` | 2026-12-21 | 未 |  |  |  |
| `dot/formula-pit-ingress-dbb214b` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/formula-pit-ingress-dbb214b` | 2026-12-19 | 未 |  |  |  |
| `release/number-panel-1219` | 2026-12-19 | 未 |  |  |  |
| `origin/release/number-panel-1219` | 2026-12-19 | 未 |  |  |  |
| `fix/ireland-asr` | 2026-12-19 | 未 |  |  |  |
| `origin/fix/ireland-asr` | 2026-12-19 | 未 |  |  |  |
| `dot/zr1-astra62-lamp-envelope-r6` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/zr1-astra62-lamp-envelope-r6` | 2026-12-19 | 未 |  |  |  |
| `dot/zr1-astra62-real-r5-to-r6-qa` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/zr1-astra62-real-r5-to-r6-qa` | 2026-12-19 | 未 |  |  |  |
| `dot/astra62-camaro-formed-reflector` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/astra62-camaro-formed-reflector` | 2026-12-19 | 未 |  |  |  |
| `dot/zr1-astra62-real-r4b-to-r5-qa` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/zr1-astra62-real-r4b-to-r5-qa` | 2026-12-19 | 未 |  |  |  |
| `dot/zr1-astra62-optic-and-closure-r5` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/zr1-astra62-optic-and-closure-r5` | 2026-12-19 | 未 |  |  |  |
| `dot/astra62-mc20-three-window-alloy` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/astra62-mc20-three-window-alloy` | 2026-12-19 | 未 |  |  |  |
| `dot/astra62-mc20-arch-alone` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/astra62-mc20-arch-alone` | 2026-12-19 | 未 |  |  |  |
| `dot/astra62-nonzr3-cam-optics-next` | 2026-12-19 | 未 |  |  |  |
| `dot/astra62-nonzr3-cam-optics-next-qa` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/astra62-nonzr3-cam-optics-next` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/astra62-nonzr3-cam-optics-next-qa` | 2026-12-19 | 未 |  |  |  |
| `dot/zr1-astra62-shoulder-rebuild` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/zr1-astra62-shoulder-rebuild` | 2026-12-19 | 未 |  |  |  |
| `dot/zr1-astra62-full-r4b-qa` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/zr1-astra62-full-r4b-qa` | 2026-12-19 | 未 |  |  |  |
| `qa/astra62-mc20-near-arch` | 2026-12-19 | 未 |  |  |  |
| `origin/qa/astra62-mc20-near-arch` | 2026-12-19 | 未 |  |  |  |
| `dot/astra62-mc20-wheel-occlusion` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/astra62-mc20-wheel-occlusion` | 2026-12-19 | 未 |  |  |  |
| `dot/astra62-nonzr-qa-candidate-8e5a` | 2026-12-19 | 未 |  |  |  |
| `dot/astra62-nonzr-qa-stock-8e5a` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/astra62-nonzr-qa-candidate-8e5a` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/astra62-nonzr-qa-stock-8e5a` | 2026-12-19 | 未 |  |  |  |
| `dot/astra62-road-nonzr-production-8e5a` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/astra62-road-nonzr-production-8e5a` | 2026-12-19 | 未 |  |  |  |
| `dot/astra62-road-nonzr1-mc20-1219` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/astra62-road-nonzr1-mc20-1219` | 2026-12-19 | 未 |  |  |  |
| `dot/zr1-astra62-shelf-r3-qa` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/zr1-astra62-shelf-r3-qa` | 2026-12-19 | 未 |  |  |  |
| `dot/astra62-road-nonzr1-grille-1219` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/astra62-road-nonzr1-grille-1219` | 2026-12-19 | 未 |  |  |  |
| `dot/zr1-astra62-pressed-shelf-refine` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/zr1-astra62-pressed-shelf-refine` | 2026-12-19 | 未 |  |  |  |
| `dot/astra62-road-nonzr1-door-1219` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/astra62-road-nonzr1-door-1219` | 2026-12-19 | 未 |  |  |  |
| `dot/zr1-astra62-cheek-return-draft` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/zr1-astra62-cheek-return-draft` | 2026-12-19 | 未 |  |  |  |
| `dot/zr1-astra62-fascia-qualified-source` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/zr1-astra62-fascia-qualified-source` | 2026-12-19 | 未 |  |  |  |
| `dot/zr1-astra62-witness` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/zr1-astra62-witness` | 2026-12-19 | 未 |  |  |  |
| `dot/zr1-astra62-fascia-draw` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/zr1-astra62-fascia-draw` | 2026-12-19 | 未 |  |  |  |
| `dot/zr1-astra62-fascia-native-qa` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/zr1-astra62-fascia-native-qa` | 2026-12-19 | 未 |  |  |  |
| `dot/road-sol-r8-db11-flying-cpillar` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/road-sol-r8-db11-flying-cpillar` | 2026-12-19 | 未 |  |  |  |
| `dot/road-sol-r8-camaro-fascia` | 2026-12-19 | 未 |  |  |  |
| `origin/dot/road-sol-r8-camaro-fascia` | 2026-12-19 | 未 |  |  |  |
| `dot/road-sol-r8-grouped-qa` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-sol-r8-grouped-qa` | 2026-12-18 | 未 |  |  |  |
| `dot/road-sol-whole-vehicle-r8` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-sol-whole-vehicle-r8` | 2026-12-18 | 未 |  |  |  |
| `dot/road-sol-db11-wheel-r9` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-sol-db11-wheel-r9` | 2026-12-18 | 未 |  |  |  |
| `dot/road-sol-r8-mc20-qa` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-sol-r8-mc20-qa` | 2026-12-18 | 未 |  |  |  |
| `dot/road-sol-r7-group-candidate` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-sol-r7-group-candidate` | 2026-12-18 | 未 |  |  |  |
| `dot/road-sol-r7-mc-lcd` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-sol-r7-mc-lcd` | 2026-12-18 | 未 |  |  |  |
| `dot/road-sol-r7-lcd-qa` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-sol-r7-lcd-qa` | 2026-12-18 | 未 |  |  |  |
| `dot/road-sol-r7-staged` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-sol-r7-staged` | 2026-12-18 | 未 |  |  |  |
| `dot/road-sol-four-measure-r7` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-sol-four-measure-r7` | 2026-12-18 | 未 |  |  |  |
| `dot/road-sol-four-measure-r7-qa` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-sol-four-measure-r7-qa` | 2026-12-18 | 未 |  |  |  |
| `dot/road-sol-zl1-ducts` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-sol-zl1-ducts` | 2026-12-18 | 未 |  |  |  |
| `dot/road-sol-zl1-ducts-qa` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-sol-zl1-ducts-qa` | 2026-12-18 | 未 |  |  |  |
| `dot/road-sol-db11-waterfall` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-sol-db11-waterfall` | 2026-12-18 | 未 |  |  |  |
| `dot/road-sol-db11-waterfall-qa` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-sol-db11-waterfall-qa` | 2026-12-18 | 未 |  |  |  |
| `dot/road-sol-mc20-native` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-sol-mc20-native` | 2026-12-18 | 未 |  |  |  |
| `dot/road-sol-mc20-native-qa` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-sol-mc20-native-qa` | 2026-12-18 | 未 |  |  |  |
| `dot/road-sol-zr1-diffuser` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-sol-zr1-diffuser` | 2026-12-18 | 未 |  |  |  |
| `dot/road-sol-mc20-side-duct` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-sol-mc20-side-duct` | 2026-12-18 | 未 |  |  |  |
| `dot/road-sol-small-sill-trim` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-sol-small-sill-trim` | 2026-12-18 | 未 |  |  |  |
| `dot/road-euro-screen` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-euro-screen` | 2026-12-18 | 未 |  |  |  |
| `dot/road-euro-art` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-euro-art` | 2026-12-18 | 未 |  |  |  |
| `dot/road-gm-art` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-gm-art` | 2026-12-18 | 未 |  |  |  |
| `dot/road-sol-photo-evidence` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-sol-photo-evidence` | 2026-12-18 | 未 |  |  |  |
| `dot/road-four-physics` | 2026-12-18 | 未 |  |  |  |
| `origin/dot/road-four-physics` | 2026-12-18 | 未 |  |  |  |
| `fix/broadcast-comparison` | 2026-12-18 | 未 |  |  |  |
| `origin/fix/broadcast-comparison` | 2026-12-18 | 未 |  |  |  |
| `feat/driver-bios` | 2026-12-18 | 未 |  |  | あり |
| `origin/feat/driver-bios` | 2026-12-18 | 未 |  |  | あり |
| `lab/route-choice-joint-1217` | 2026-12-18 | 未 |  |  |  |
| `origin/lab/route-choice-joint-1217` | 2026-12-18 | 未 |  |  |  |
| `lab/gt3-supported-column-and-queue-dec17` | 2026-12-17 | 未 |  |  |  |
| `origin/lab/gt3-supported-column-and-queue-dec17` | 2026-12-17 | 未 |  |  |  |
| `lab/gt3-supported-column-dec17` | 2026-12-17 | 未 |  |  |  |
| `origin/lab/gt3-supported-column-dec17` | 2026-12-17 | 未 |  |  |  |
| `lab/gt3-moving-return-trace-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/lab/gt3-moving-return-trace-1216` | 2026-12-16 | 未 |  |  |  |
| `lab/gt3-paired-occupancy-active-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/lab/gt3-paired-occupancy-active-1216` | 2026-12-16 | 未 |  |  |  |
| `lab/gt3-atomic-gate-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/lab/gt3-atomic-gate-1216` | 2026-12-16 | 未 |  |  |  |
| `lab/gt3-atomic-zero-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/lab/gt3-atomic-zero-1216` | 2026-12-16 | 未 |  |  |  |
| `lab/gt3-native-funnel-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/lab/gt3-native-funnel-1216` | 2026-12-16 | 未 |  |  |  |
| `lab/gt3-wet-reserve-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/lab/gt3-wet-reserve-1216` | 2026-12-16 | 未 |  |  |  |
| `lab/gt3-braking-reserve-p52-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/lab/gt3-braking-reserve-p52-1216` | 2026-12-16 | 未 |  |  |  |
| `lab/gt3-antecedent-stock-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/lab/gt3-antecedent-stock-1216` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-launch-mechanical-1217` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-launch-mechanical-1217` | 2026-12-16 | 未 |  |  |  |
| `lab/gt3-wet-reserve-current-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/lab/gt3-wet-reserve-current-1216` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-e428-slip-diagnostic-1217` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-e428-slip-diagnostic-1217` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-e428-handoff-1217` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-e428-handoff-1217` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-tiny-route-handoff-1217` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-tiny-route-handoff-1217` | 2026-12-16 | 未 |  |  |  |
| `lab/gt3-opening-persistent-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/lab/gt3-opening-persistent-1216` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-slip-held-comparison-1217` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-slip-held-comparison-1217` | 2026-12-16 | 未 |  |  |  |
| `fix/gt3-wrongway-recovery-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/fix/gt3-wrongway-recovery-1216` | 2026-12-16 | 未 |  |  |  |
| `lab/gt3-opening-persistent-p52-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/lab/gt3-opening-persistent-p52-1216` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-bounded-takeup-1217` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-bounded-takeup-1217` | 2026-12-16 | 未 |  |  |  |
| `lab/gt3-braking-reserve-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/lab/gt3-braking-reserve-1216` | 2026-12-16 | 未 |  |  |  |
| `lab/gt3-certified-pace-clean-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/lab/gt3-certified-pace-clean-1216` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-slip-avoid-cause-1217` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-slip-avoid-cause-1217` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-start-verification-fixtures-1217` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-start-verification-fixtures-1217` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-launch-witness-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-launch-witness-1216` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-return-nonoriginal-fixture-1217` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-return-nonoriginal-fixture-1217` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-return-nonoriginal-stock-1217` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-return-nonoriginal-stock-1217` | 2026-12-16 | 未 |  |  |  |
| `fix/formula-pit-established-joint-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/fix/formula-pit-established-joint-1216` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-response-frozen-active-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-response-frozen-active-1216` | 2026-12-16 | 未 |  |  |  |
| `audit/formula-grid-pit-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/formula-grid-pit-1216` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-response-coast-fixture-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-response-coast-fixture-1216` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-response-distance-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-response-distance-1216` | 2026-12-16 | 未 |  |  |  |
| `fix/formula-pit-recent-release-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/fix/formula-pit-recent-release-1216` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-response-distance-proof-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-response-distance-proof-1216` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-handoff-late-chain-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-handoff-late-chain-1216` | 2026-12-16 | 未 |  |  |  |
| `fix/formula-pit-prediction-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/fix/formula-pit-prediction-1216` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-handoff-coast-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-handoff-coast-1216` | 2026-12-16 | 未 |  |  |  |
| `fix/start-race-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/fix/start-race-1216` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-prod-launch-handoff-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-prod-launch-handoff-1216` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-launch-handoff-343-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-launch-handoff-343-1216` | 2026-12-16 | 未 |  |  |  |
| `exp/gt3-small-launch-corridor-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/exp/gt3-small-launch-corridor-1216` | 2026-12-16 | 未 |  |  |  |
| `exp/gt3-small-launch-held-frame-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/exp/gt3-small-launch-held-frame-1216` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-early-takeup-small-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-early-takeup-small-1216` | 2026-12-16 | 未 |  |  |  |
| `exp/gt3-small-launch-on-composite-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/exp/gt3-small-launch-on-composite-1216` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-two-ahead-437-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-two-ahead-437-1216` | 2026-12-16 | 未 |  |  |  |
| `exp/gt3-paired-compression-fixture-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/exp/gt3-paired-compression-fixture-1216` | 2026-12-16 | 未 |  |  |  |
| `exp/gt3-active-paired-compression-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/exp/gt3-active-paired-compression-1216` | 2026-12-16 | 未 |  |  |  |
| `evidence/formula-held-release-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/evidence/formula-held-release-1216` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-two-ahead-shadow-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-two-ahead-shadow-1216` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-return-bound-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-return-bound-1216` | 2026-12-16 | 未 |  |  |  |
| `fix/formula-route-resolve-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/fix/formula-route-resolve-1216` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-return-positive-fixture-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-return-positive-fixture-1216` | 2026-12-16 | 未 |  |  |  |
| `audit/gt3-return-observer-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/audit/gt3-return-observer-1216` | 2026-12-16 | 未 |  |  |  |
| `fix/gt3-moving-return-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/fix/gt3-moving-return-1216` | 2026-12-16 | 未 |  |  |  |
| `fix/gt3-held-column-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/fix/gt3-held-column-1216` | 2026-12-16 | 未 |  |  |  |
| `fix/start-resolve-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/fix/start-resolve-1216` | 2026-12-16 | 未 |  |  |  |
| `exp/gt3-shared-clearance-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/exp/gt3-shared-clearance-1216` | 2026-12-16 | 未 |  |  |  |
| `exp/gt3-aligned-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/exp/gt3-aligned-1216` | 2026-12-16 | 未 |  |  |  |
| `fix/gt3-pit-997-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/fix/gt3-pit-997-1216` | 2026-12-16 | 未 |  |  |  |
| `exp/gt-launch-handoff-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/exp/gt-launch-handoff-1216` | 2026-12-16 | 未 |  |  |  |
| `fix/gt3-pit-resolve-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/fix/gt3-pit-resolve-1216` | 2026-12-16 | 未 |  |  |  |
| `fix/gt3-launch-clock-resolve-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/fix/gt3-launch-clock-resolve-1216` | 2026-12-16 | 未 |  |  |  |
| `fix/gt3-wall-spin-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/fix/gt3-wall-spin-1216` | 2026-12-16 | 未 |  |  |  |
| `fix/desktop-shortcut-retention-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/fix/desktop-shortcut-retention-1216` | 2026-12-16 | 未 |  |  |  |
| `exp/start-shared-premerge-shadow` | 2026-12-16 | 未 |  |  |  |
| `origin/exp/start-shared-premerge-shadow` | 2026-12-16 | 未 |  |  |  |
| `fix/formula-queue-witness-b013` | 2026-12-16 | 未 |  |  |  |
| `origin/fix/formula-queue-witness-b013` | 2026-12-16 | 未 |  |  |  |
| `fix/convoy-release-1215` | 2026-12-16 | 未 |  |  |  |
| `origin/fix/convoy-release-1215` | 2026-12-16 | 未 |  |  |  |
| `validation/start-coast-on-v18-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/validation/start-coast-on-v18-1216` | 2026-12-16 | 未 |  |  |  |
| `fix/start-visible-parallel-coast-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/fix/start-visible-parallel-coast-1216` | 2026-12-16 | 未 |  |  |  |
| `fix/start-physical-hazard-window-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/fix/start-physical-hazard-window-1216` | 2026-12-16 | 未 |  |  |  |
| `fix/visible-braking-conflict-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/fix/visible-braking-conflict-1216` | 2026-12-16 | 未 |  |  |  |
| `fix/start-actual-motion-1216` | 2026-12-16 | 未 |  |  |  |
| `origin/fix/start-actual-motion-1216` | 2026-12-16 | 未 |  |  |  |
| `fix/road-sweep-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/fix/road-sweep-1215` | 2026-12-15 | 未 |  |  |  |
| `fix/gt3-paired-cues-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/fix/gt3-paired-cues-1215` | 2026-12-15 | 未 |  |  |  |
| `fix/gt3-stage-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/fix/gt3-stage-1215` | 2026-12-15 | 未 |  |  |  |
| `fix/road-tangent-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/fix/road-tangent-1215` | 2026-12-15 | 未 |  |  |  |
| `art/road-rebody-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/art/road-rebody-1215` | 2026-12-15 | 未 |  |  |  |
| `fix/dry-dual-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/fix/dry-dual-1215` | 2026-12-15 | 未 |  |  |  |
| `fix/gt3-sign-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/fix/gt3-sign-1215` | 2026-12-15 | 未 |  |  |  |
| `fix/road-start-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/fix/road-start-1215` | 2026-12-15 | 未 |  |  |  |
| `fix/gt3-standing-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/fix/gt3-standing-1215` | 2026-12-15 | 未 |  |  |  |
| `fix/bay-lane-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/fix/bay-lane-1215` | 2026-12-15 | 未 |  |  |  |
| `fix/gt3-driveline-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/fix/gt3-driveline-1215` | 2026-12-15 | 未 |  |  |  |
| `fix/gt3-energy-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/fix/gt3-energy-1215` | 2026-12-15 | 未 |  |  |  |
| `fix/driving-core-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/fix/driving-core-1215` | 2026-12-15 | 未 |  |  |  |
| `integration/road-cabin-qa-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/integration/road-cabin-qa-1215` | 2026-12-15 | 未 |  |  |  |
| `lab/formula-launch-exact-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/lab/formula-launch-exact-1215` | 2026-12-15 | 未 |  |  |  |
| `lab/astra-gt3-clear-strip-1216` | 2026-12-15 | 未 |  |  |  |
| `origin/lab/astra-gt3-clear-strip-1216` | 2026-12-15 | 未 |  |  |  |
| `lab/astra-gt3-wheel-preview-1216` | 2026-12-15 | 未 |  |  |  |
| `origin/lab/astra-gt3-wheel-preview-1216` | 2026-12-15 | 未 |  |  |  |
| `lab/astra-gt3-bite-1216` | 2026-12-15 | 未 |  |  |  |
| `origin/lab/astra-gt3-bite-1216` | 2026-12-15 | 未 |  |  |  |
| `lab/astra-f1-paired-stock-1216` | 2026-12-15 | 未 |  |  |  |
| `origin/lab/astra-f1-paired-stock-1216` | 2026-12-15 | 未 |  |  |  |
| `diag/road-nine-release-coast-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/diag/road-nine-release-coast-1215` | 2026-12-15 | 未 |  |  |  |
| `impl/road-side-strip-transition` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/road-side-strip-transition` | 2026-12-15 | 未 |  |  |  |
| `art/astra-road-civic-gr86-1214` | 2026-12-15 | 未 |  |  |  |
| `origin/art/astra-road-civic-gr86-1214` | 2026-12-15 | 未 |  |  |  |
| `art/astra-r8-gtr-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/art/astra-r8-gtr-1215` | 2026-12-15 | 未 |  |  |  |
| `impl/road-side-strip-probe` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/road-side-strip-probe` | 2026-12-15 | 未 |  |  |  |
| `impl/road-nine-1216` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/road-nine-1216` | 2026-12-15 | 未 |  |  |  |
| `impl/road-side-contact-witness` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/road-side-contact-witness` | 2026-12-15 | 未 |  |  |  |
| `impl/road-gravel-stabilisation` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/road-gravel-stabilisation` | 2026-12-15 | 未 |  |  |  |
| `test/road-mirror-qa-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/test/road-mirror-qa-1215` | 2026-12-15 | 未 |  |  |  |
| `impl/road-recovery-witness` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/road-recovery-witness` | 2026-12-15 | 未 |  |  |  |
| `impl/road-stock-brake-reach` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/road-stock-brake-reach` | 2026-12-15 | 未 |  |  |  |
| `impl/road-paired-brake-proof` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/road-paired-brake-proof` | 2026-12-15 | 未 |  |  |  |
| `impl/road-paced-sweep` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/road-paced-sweep` | 2026-12-15 | 未 |  |  |  |
| `impl/road-unified-selector` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/road-unified-selector` | 2026-12-15 | 未 |  |  |  |
| `test/road-cabin-join-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/test/road-cabin-join-1215` | 2026-12-15 | 未 |  |  |  |
| `art/astra-road-realism-max-1214` | 2026-12-15 | 未 |  |  |  |
| `origin/art/astra-road-realism-max-1214` | 2026-12-15 | 未 |  |  |  |
| `test/pit-formula-v9-1215` | 2026-12-15 | 未 |  |  |  |
| `test/road-glass-qa-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/test/pit-formula-v9-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/test/road-glass-qa-1215` | 2026-12-15 | 未 |  |  |  |
| `test/pit-formula-v8-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/test/pit-formula-v8-1215` | 2026-12-15 | 未 |  |  |  |
| `impl/road-handoff-certified-admission` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/road-handoff-certified-admission` | 2026-12-15 | 未 |  |  |  |
| `impl/road-handoff-revocable-path` | 2026-12-15 | 未 |  |  |  |
| `impl/road-handoff-safe-recapture` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/road-handoff-revocable-path` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/road-handoff-safe-recapture` | 2026-12-15 | 未 |  |  |  |
| `test/road-finish-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/test/road-finish-1215` | 2026-12-15 | 未 |  |  |  |
| `release/pit-formula-v7-1215` | 2026-12-15 | 未 |  |  |  |
| `test/pit-formula-v7-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/release/pit-formula-v7-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/test/pit-formula-v7-1215` | 2026-12-15 | 未 |  |  |  |
| `impl/road-handoff-physical-lifetime` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/road-handoff-physical-lifetime` | 2026-12-15 | 未 |  |  |  |
| `release/pit-formula-v6-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/release/pit-formula-v6-1215` | 2026-12-15 | 未 |  |  |  |
| `test/pit-formula-v6-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/test/pit-formula-v6-1215` | 2026-12-15 | 未 |  |  |  |
| `impl/road-parallel-held-handoff` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/road-parallel-held-handoff` | 2026-12-15 | 未 |  |  |  |
| `test/road-front-optics-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/test/road-front-optics-1215` | 2026-12-15 | 未 |  |  |  |
| `release/pit-formula-v5-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/release/pit-formula-v5-1215` | 2026-12-15 | 未 |  |  |  |
| `test/pit-formula-v5-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/test/pit-formula-v5-1215` | 2026-12-15 | 未 |  |  |  |
| `impl/road-standing-occupied-handoff` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/road-standing-occupied-handoff` | 2026-12-15 | 未 |  |  |  |
| `release/pit-formula-v4-1215` | 2026-12-15 | 未 |  |  |  |
| `test/pit-formula-v4-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/release/pit-formula-v4-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/test/pit-formula-v4-1215` | 2026-12-15 | 未 |  |  |  |
| `test/road-tail-optics-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/test/road-tail-optics-1215` | 2026-12-15 | 未 |  |  |  |
| `test/pit-exit-gt3-only-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/test/pit-exit-gt3-only-1215` | 2026-12-15 | 未 |  |  |  |
| `release/pit-exit-v3-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/release/pit-exit-v3-1215` | 2026-12-15 | 未 |  |  |  |
| `test/pit-exit-v3-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/test/pit-exit-v3-1215` | 2026-12-15 | 未 |  |  |  |
| `impl/road-release-proof-only` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/road-release-proof-only` | 2026-12-15 | 未 |  |  |  |
| `impl/road-release-separate-pace` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/road-release-separate-pace` | 2026-12-15 | 未 |  |  |  |
| `test/road-cabin-rear-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/test/road-cabin-rear-1215` | 2026-12-15 | 未 |  |  |  |
| `release/pit-exit-v2-1215` | 2026-12-15 | 未 |  |  |  |
| `test/pit-exit-v2-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/release/pit-exit-v2-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/test/pit-exit-v2-1215` | 2026-12-15 | 未 |  |  |  |
| `impl/road-minimal-launch` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/road-minimal-launch` | 2026-12-15 | 未 |  |  |  |
| `release/road-pit-presentation-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/release/road-pit-presentation-1215` | 2026-12-15 | 未 |  |  |  |
| `test/menu-voice-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/test/menu-voice-1215` | 2026-12-15 | 未 |  |  |  |
| `impl/road-late-envelope` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/road-late-envelope` | 2026-12-15 | 未 |  |  |  |
| `test/road-outline-only-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/test/road-outline-only-1215` | 2026-12-15 | 未 |  |  |  |
| `impl/road-launch-braking` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/road-launch-braking` | 2026-12-15 | 未 |  |  |  |
| `impl/voice-openings-1215` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/voice-openings-1215` | 2026-12-15 | 未 |  |  |  |
| `impl/road-launch-integration` | 2026-12-15 | 未 |  |  |  |
| `origin/impl/road-launch-integration` | 2026-12-15 | 未 |  |  |  |
| `integration/aoyama-venue-intro-1213` | 2026-12-15 | 未 |  |  |  |
| `origin/integration/aoyama-venue-intro-1213` | 2026-12-15 | 未 |  |  |  |
| `fix/pit-crew-pop-1214` | 2026-12-14 | 未 |  |  |  |
| `origin/fix/pit-crew-pop-1214` | 2026-12-14 | 未 |  |  |  |
| `impl/voice-semantic-1214` | 2026-12-14 | 未 |  |  |  |
| `origin/impl/voice-semantic-1214` | 2026-12-14 | 未 |  |  |  |
| `impl/road-launch-production` | 2026-12-14 | 未 |  |  |  |
| `origin/impl/road-launch-production` | 2026-12-14 | 未 |  |  |  |
| `lab/road-launch-gentle` | 2026-12-14 | 未 |  |  |  |
| `origin/lab/road-launch-gentle` | 2026-12-14 | 未 |  |  |  |
| `integration/pit-team-release-1214` | 2026-12-14 | 未 |  |  |  |
| `origin/integration/pit-team-release-1214` | 2026-12-14 | 未 |  |  |  |
| `art/astra-road-three-audit-1214` | 2026-12-14 | 未 |  |  |  |
| `origin/art/astra-road-three-audit-1214` | 2026-12-14 | 未 |  |  |  |
| `art/astra-road-two-audit-1214` | 2026-12-14 | 未 |  |  |  |
| `origin/art/astra-road-two-audit-1214` | 2026-12-14 | 未 |  |  |  |
| `lab/road-launch-1214` | 2026-12-14 | 未 |  |  |  |
| `origin/lab/road-launch-1214` | 2026-12-14 | 未 |  |  |  |
| `art/astra-road-two-1214` | 2026-12-14 | 未 |  |  |  |
| `origin/art/astra-road-two-1214` | 2026-12-14 | 未 |  |  |  |
| `impl/road-neutral-1214` | 2026-12-14 | 未 |  |  |  |
| `origin/impl/road-neutral-1214` | 2026-12-14 | 未 |  |  |  |
| `art/road-three-refine-1214` | 2026-12-14 | 未 |  |  |  |
| `origin/art/road-three-refine-1214` | 2026-12-14 | 未 |  |  |  |
| `impl/road-sim-five-1214` | 2026-12-14 | 未 |  |  |  |
| `origin/impl/road-sim-five-1214` | 2026-12-14 | 未 |  |  |  |
| `art/astra-road-1214` | 2026-12-14 | 未 |  |  |  |
| `origin/art/astra-road-1214` | 2026-12-14 | 未 |  |  |  |
| `impl/road-sim-1214` | 2026-12-14 | 未 |  |  |  |
| `origin/impl/road-sim-1214` | 2026-12-14 | 未 |  |  |  |
| `art/astra-gt3-pit-four-1214` | 2026-12-14 | 未 |  |  |  |
| `origin/art/astra-gt3-pit-four-1214` | 2026-12-14 | 未 |  |  |  |
| `feature/astra-gt3-pit-time-1214` | 2026-12-14 | 未 |  |  |  |
| `origin/feature/astra-gt3-pit-time-1214` | 2026-12-14 | 未 |  |  |  |
| `feature/astra-formula-pit-1214` | 2026-12-14 | 未 |  |  |  |
| `origin/feature/astra-formula-pit-1214` | 2026-12-14 | 未 |  |  |  |
| `art/astra-ax26-fidelity-1214` | 2026-12-14 | 未 |  |  |  |
| `origin/art/astra-ax26-fidelity-1214` | 2026-12-14 | 未 |  |  |  |
| `integration/astra-grid-pressure-1213` | 2026-12-14 | 未 |  |  |  |
| `origin/integration/astra-grid-pressure-1213` | 2026-12-14 | 未 |  |  |  |
| `integration/astra-grid-advantage-1213` | 2026-12-14 | 未 |  |  |  |
| `origin/integration/astra-grid-advantage-1213` | 2026-12-14 | 未 |  |  |  |
| `integration/astra-grid-routes-1213` | 2026-12-14 | 未 |  |  |  |
| `origin/integration/astra-grid-routes-1213` | 2026-12-14 | 未 |  |  |  |
| `integration/astra-clear-road-wet-1213` | 2026-12-13 | 未 |  |  |  |
| `origin/audit/astra-held-pass-1213` | 2026-12-13 | 未 |  |  |  |
| `origin/integration/astra-clear-road-wet-1213` | 2026-12-13 | 未 |  |  |  |
| `integration/astra-clear-road-wet-release-1213` | 2026-12-13 | 未 |  |  |  |
| `origin/integration/astra-clear-road-wet-release-1213` | 2026-12-13 | 未 |  |  |  |
| `integration/astra-clear-road-wet-guard-1213` | 2026-12-13 | 未 |  |  |  |
| `origin/integration/astra-clear-road-wet-guard-1213` | 2026-12-13 | 未 |  |  |  |
| `codex/gt3-nine-1213` | 2026-12-13 | 未 |  |  |  |
| `origin/codex/gt3-nine-1213` | 2026-12-13 | 未 |  |  |  |
| `art/astra-gt3-exterior-fidelity-1213` | 2026-12-13 | 未 |  |  |  |
| `origin/art/astra-gt3-exterior-fidelity-1213` | 2026-12-13 | 未 |  |  |  |
| `art/astra-gt3-interior-fidelity-1213` | 2026-12-13 | 未 |  |  |  |
| `origin/art/astra-gt3-interior-fidelity-1213` | 2026-12-13 | 未 |  |  |  |
| `codex/gt3-cockpit-real-1213` | 2026-12-13 | 未 |  |  |  |
| `origin/codex/gt3-cockpit-real-1213` | 2026-12-13 | 未 |  |  |  |
| `art/astra-gt3-surface-1213` | 2026-12-13 | 未 |  |  |  |
| `origin/art/astra-gt3-surface-1213` | 2026-12-13 | 未 |  |  |  |
| `art/astra-gt3-optics-1213` | 2026-12-13 | 未 |  |  |  |
| `origin/art/astra-gt3-optics-1213` | 2026-12-13 | 未 |  |  |  |
| `experiment/astra-rejected-hold-1213` | 2026-12-13 | 未 |  |  |  |
| `origin/experiment/astra-rejected-hold-1213` | 2026-12-13 | 未 |  |  |  |
| `art/astra-gt3-cohort-1213` | 2026-12-13 | 未 |  |  |  |
| `origin/art/astra-gt3-cohort-1213` | 2026-12-13 | 未 |  |  |  |
| `archive/racing-20261213/wet-audio-work` | 2026-12-13 | 未 |  |  |  |
| `origin/archive/racing-20261213/wet-audio-work` | 2026-12-13 | 未 |  |  |  |
| `archive/racing-20261213/team-radio-work-20261212` | 2026-12-13 | 未 |  |  |  |
| `origin/archive/racing-20261213/team-radio-work-20261212` | 2026-12-13 | 未 |  |  |  |
| `archive/racing-20261213/stall-queue-review-20261212` | 2026-12-13 | 未 |  |  |  |
| `origin/archive/racing-20261213/stall-queue-review-20261212` | 2026-12-13 | 未 |  |  |  |
| `archive/racing-20261213/slow-weave-paired-20261212` | 2026-12-13 | 未 |  |  |  |
| `origin/archive/racing-20261213/slow-weave-paired-20261212` | 2026-12-13 | 未 |  |  |  |
| `archive/racing-20261213/shared-launch-caller-20261212` | 2026-12-13 | 未 |  |  |  |
| `origin/archive/racing-20261213/shared-launch-caller-20261212` | 2026-12-13 | 未 |  |  |  |
| `archive/racing-20261213/retirement-eye-clean-20261212` | 2026-12-13 | 未 |  |  |  |
| `origin/archive/racing-20261213/retirement-eye-clean-20261212` | 2026-12-13 | 未 |  |  |  |
| `archive/racing-20261213/pit-garage-work-20261212` | 2026-12-13 | 未 |  |  |  |
| `origin/archive/racing-20261213/pit-garage-work-20261212` | 2026-12-13 | 未 |  |  |  |
| `archive/racing-20261213/pit-brisk-timing-20261212-source` | 2026-12-13 | 未 |  |  |  |
| `origin/archive/racing-20261213/pit-brisk-timing-20261212-source` | 2026-12-13 | 未 |  |  |  |
| `archive/racing-20261213/pit-block-work-20261212` | 2026-12-13 | 未 |  |  |  |
| `origin/archive/racing-20261213/pit-block-work-20261212` | 2026-12-13 | 未 |  |  |  |
| `archive/racing-20261213/paired-release-hold-20261212-source` | 2026-12-13 | 未 |  |  |  |
| `origin/archive/racing-20261213/paired-release-hold-20261212-source` | 2026-12-13 | 未 |  |  |  |
| `archive/racing-20261213/engagement-realisation-old-20261212` | 2026-12-13 | 未 |  |  |  |
| `origin/archive/racing-20261213/engagement-realisation-old-20261212` | 2026-12-13 | 未 |  |  |  |
| `archive/racing-20261213/engagement-envelope-old-20261212` | 2026-12-13 | 未 |  |  |  |
| `origin/archive/racing-20261213/engagement-envelope-old-20261212` | 2026-12-13 | 未 |  |  |  |
| `archive/racing-20261213/engagement-envelope-20261212` | 2026-12-13 | 未 |  |  |  |
| `origin/archive/racing-20261213/engagement-envelope-20261212` | 2026-12-13 | 未 |  |  |  |
| `archive/racing-20261213/eight-queue-20261212-source` | 2026-12-13 | 未 |  |  |  |
| `origin/archive/racing-20261213/eight-queue-20261212-source` | 2026-12-13 | 未 |  |  |  |
| `archive/racing-20261213/cooldown-production-20261212` | 2026-12-13 | 未 |  |  |  |
| `origin/archive/racing-20261213/cooldown-production-20261212` | 2026-12-13 | 未 |  |  |  |
| `archive/racing-20261213/checker-classification-20261212` | 2026-12-13 | 未 |  |  |  |
| `origin/archive/racing-20261213/checker-classification-20261212` | 2026-12-13 | 未 |  |  |  |
| `archive/racing-20261213/active-snake-narrow-20261212` | 2026-12-13 | 未 |  |  |  |
| `origin/archive/racing-20261213/active-snake-narrow-20261212` | 2026-12-13 | 未 |  |  |  |
| `wip/a3-starts` | 2026-11-24 | 未 |  |  | あり |
| `origin/wip/a3-starts` | 2026-11-24 | 未 |  |  | あり |
| `archive/task-2-13-stale-worktree-20260915` | 2026-09-28 | 未 |  |  |  |
| `origin/archive/task-2-13-stale-worktree-20260915` | 2026-09-28 | 未 |  |  |  |
| `origin/tmp/intermediate-tyre-2026-09-23` | 2026-09-27 | 未 |  |  |  |
| `origin/tmp/component-brake-performance-2026-09-27` | 2026-09-27 | 未 |  | #64 merged |  |
| `origin/tmp/component-steering-performance-2026-09-27` | 2026-09-27 | 未 |  | #63 merged |  |
| `origin/tmp/component-powertrain-performance-2026-09-27` | 2026-09-27 | 未 |  | #62 merged |  |
| `origin/tmp/component-aero-performance-2026-09-27` | 2026-09-27 | 未 |  | #61 merged |  |
| `origin/tmp/component-damage-foundation-2026-09-27` | 2026-09-27 | 未 |  | #60 merged |  |
| `origin/gh-pages` | 2026-09-26 | 未 |  |  |  |
| `worktree-agent-a23d2fcc8e0f496e9` | 2026-09-27 | 未 |  |  |  |
| `worktree-agent-a7859b9febfc87d4d` | 2026-09-27 | 未 |  |  |  |
| `origin/backup/master-before-20261213-ca5b9de` | 2026-09-27 | 未 |  |  |  |
| `origin/worktree-agent-a23d2fcc8e0f496e9` | 2026-09-27 | 未 |  |  |  |
| `origin/worktree-agent-a7859b9febfc87d4d` | 2026-09-27 | 未 |  |  |  |
| `origin/claude/elegant-fermi-p71sas` | 2026-09-26 | 未 |  | #54 merged |  |
| `origin/tmp/weather-forecast-strategy-2026-09-27` | 2026-09-27 | 未 |  | #58 merged |  |
| `origin/tmp/pit-service-duration-2026-09-27` | 2026-09-27 | 未 |  | #57 merged |  |
| `origin/tmp/pit-service-plan-2026-09-27` | 2026-09-27 | 未 |  | #56 merged |  |
| `origin/tmp/fuel-distance-projection-2026-09-27` | 2026-09-27 | 未 |  | #55 merged |  |
| `origin/tmp/hybrid-defense-window-2026-09-26` | 2026-09-27 | 未 |  | #53 merged |  |
| `origin/tmp/hybrid-energy-v2-2026-09-23` | 2026-09-26 | 未 |  | #45 merged |  |
| `origin/tmp/hybrid-standing-start-integration-2026-09-24` | 2026-09-24 | 未 |  |  |  |
| `origin/tmp/visual-behavior-audit-2026-09-23` | 2026-09-23 | 未 |  |  |  |
| `origin/docs/rebuild-spec-2026-09-20` | 2026-09-23 | 未 |  |  |  |
| `origin/tmp/wet-line-standing-water-2026-09-21` | 2026-09-23 | 未 |  |  |  |
| `origin/tmp/hybrid-energy-2026-09-23` | 2026-09-23 | 未 |  |  |  |
| `origin/tmp/class-performance-audit-2026-09-21` | 2026-09-21 | 未 |  |  |  |
| `origin/tmp/tyre-slip-physics-2026-09-21` | 2026-09-21 | 未 |  |  |  |
| `origin/tmp/incident-physics-2026-09-21` | 2026-09-21 | 未 |  |  |  |
| `origin/tmp/contact-impulse-2026-09-21` | 2026-09-21 | 未 |  |  |  |
| `origin/tmp/contact-geometry-2026-09-21` | 2026-09-21 | 未 |  |  |  |
| `origin/tmp/red-flag-restart-2026-09-21` | 2026-09-21 | 未 |  |  |  |
| `origin/tmp/red-flag-verify2-2026-09-21` | 2026-09-21 | 未 |  |  |  |
| `origin/tmp/red-flag-verify-2026-09-21` | 2026-09-21 | 未 |  |  |  |
| `origin/tmp/wet-weather-2026-09-21` | 2026-09-21 | 未 |  |  |  |
| `origin/tmp/causal-damage-reliability-2026-09-20` | 2026-09-21 | 未 |  |  |  |
| `origin/tmp/reliability-validate-2026-09-21` | 2026-09-21 | 未 |  |  |  |
| `origin/tmp/vsc-safety-car-2026-09-20` | 2026-09-20 | 未 |  |  |  |
| `origin/tmp/physical-brake-envelope-2026-09-20` | 2026-09-20 | 未 |  |  |  |
| `origin/tmp/tyre-load-slip-2026-09-20` | 2026-09-20 | 未 |  |  |  |
| `origin/tmp/ground-contact-2026-09-20` | 2026-09-20 | 未 |  |  |  |
| `origin/tmp/readme-scope-2026-09-20` | 2026-09-20 | 未 |  |  |  |
| `origin/tmp/track-roundtrip-runoff-2026-09-20` | 2026-09-20 | 未 |  |  |  |
| `origin/tmp/classification-ui-2026-09-20` | 2026-09-20 | 未 |  |  |  |
| `origin/tmp/barrier-contract-2026-09-20` | 2026-09-20 | 未 |  |  |  |
| `origin/tmp/classification-contract-2026-09-20` | 2026-09-20 | 未 |  |  |  |
| `origin/tmp/racecraft-defense-blue-2026-09-20` | 2026-09-20 | 未 |  |  |  |
| `origin/tmp/session-classification-2026-09-20` | 2026-09-20 | 未 |  |  |  |
| `origin/tmp/pit-contracts-2026-09-20` | 2026-09-20 | 未 |  |  |  |
| `origin/tmp/steering-contact-authority-2026-09-20` | 2026-09-20 | 未 |  |  |  |
| `origin/tmp/track-world-contracts-2026-09-20` | 2026-09-20 | 未 |  |  |  |
| `origin/tmp/racecraft-phases-2026-09-20` | 2026-09-20 | 未 |  |  |  |
| `origin/tmp/aero-vehicle-state-2026-09-20` | 2026-09-20 | 未 |  |  |  |
| `origin/archive/racing-pre-clean-2026-09-20` | 2026-09-20 | 未 |  |  |  |
| `origin/audit/realism-2026-09-18` | 2026-09-19 | 未 |  |  |  |
| `origin/fix/pit-entry-realism-20260919` | 2026-09-19 | 未 |  | #39 merged |  |
| `origin/fix/rebuild-road-surface-20260919` | 2026-09-19 | 未 |  | #42 merged |  |
| `origin/hotfix/full-runtime-revert-to-f4bf-20260919` | 2026-09-19 | 未 |  | #41 merged |  |
| `origin/hotfix/revert-pr38-world-regression-20260919` | 2026-09-19 | 未 |  | #40 merged |  |
| `origin/fix/radio-track-clearance-20260919` | 2026-09-19 | 未 |  | #38 merged |  |
| `origin/fix/runtime-world-clearance-20260919` | 2026-09-19 | 未 |  |  |  |
| `origin/fix/normal-overtake-commit` | 2026-09-19 | 未 |  | #37 merged |  |
| `origin/fix/radio-track-pit-hygiene-20260919` | 2026-09-19 | 未 |  | #36 merged |  |
| `origin/audit/realism-damage-model-20260918` | 2026-09-18 | 未 |  | #34 closed |  |
| `origin/fix/physical-corner-speed-envelope` | 2026-09-18 | 未 |  | #33 merged |  |
| `origin/ci/fast-browser-regression-20260918` | 2026-09-18 | 未 |  |  |  |
| `origin/fix/full-regression-audit-20260918` | 2026-09-18 | 未 |  |  |  |
| `origin/fix/multiclass-green-regression-20260918` | 2026-09-18 | 未 |  |  |  |
| `origin/chatgpt/multiclass-realism-fix` | 2026-09-18 | 未 |  |  |  |
| `origin/fix/multiclass-realism-2026` | 2026-09-18 | 未 |  |  |  |
| `origin/fix/realistic-spin-frequency` | 2026-09-18 | 未 |  | #32 merged |  |
| `origin/audit/contact-rate-20260917` | 2026-09-18 | 未 |  | #29 merged |  |
| `worktree-agent-a7d97e017e7474bda` | 2026-09-17 | 未 |  |  |  |
| `origin/worktree-agent-a7d97e017e7474bda` | 2026-09-17 | 未 |  |  |  |
| `origin/audit/pit-stop-capture-20260916` | 2026-09-17 | 未 |  | #24 merged |  |
| `origin/fix/remove-101kmh-speed-lock-v2` | 2026-09-17 | 未 |  | #28 merged |  |
| `origin/fix/remove-101kph-formation-lock-20260917` | 2026-09-17 | 未 |  | #26 merged |  |
| `origin/hotfix/speed-variety-20260916` | 2026-09-17 | 未 |  | #25 merged |  |
| `origin/diagnostic/pre-trajectory-speed-20260916` | 2026-09-16 | 未 |  |  |  |
| `origin/audit/post-merge-realism-hardening-20260916` | 2026-09-16 | 未 |  | #22 merged |  |
| `origin/audit/full-racing-realism-20260916-v3` | 2026-09-16 | 未 |  | #21 merged |  |
| `origin/audit/full-racing-realism-20260916-v2` | 2026-09-16 | 未 |  | #20 closed |  |
| `origin/perf/quality-preserving-optimizations-v2` | 2026-09-16 | 未 |  | #18 merged |  |
| `origin/audit/full-racing-realism-20260916` | 2026-09-16 | 未 |  |  |  |
| `origin/perf/quality-preserving-optimizations-v3` | 2026-09-16 | 未 |  |  |  |
| `origin/fix/full-race-logic-audit-20260915` | 2026-09-16 | 未 |  | #19 merged |  |
| `origin/perf/quality-preserving-optimizations` | 2026-09-15 | 未 |  | #16 closed |  |
| `origin/feature/spectator-racecraft-broadcast-v2` | 2026-09-15 | 未 |  | #15 merged |  |
| `origin/fix/remove-replay` | 2026-09-15 | 未 |  | #14 merged |  |
| `origin/feat/terrain-tv-ai-overhaul` | 2026-09-15 | 未 |  | #13 merged |  |
| `origin/fix/suzuka-scene-shadow-hygiene` | 2026-09-15 | 未 |  | #12 merged |  |
| `origin/fix/start-telemetry-suzuka-full` | 2026-09-15 | 未 |  | #10 merged |  |
| `origin/fix/restore-static-publish` | 2026-09-15 | 未 |  | #9 merged |  |
| `origin/fix/enable-github-pages` | 2026-09-15 | 未 |  | #8 merged |  |
| `origin/fix/grid-audio-suzuka-facilities` | 2026-09-15 | 未 |  | #7 merged |  |
| `origin/fix-smooth-pit-radio-context-supercar-livery-2026-09-15` | 2026-09-15 | 未 |  | #5 merged |  |
| `origin/fix-pit-animation-radio-rate-2026-09-15` | 2026-09-15 | 未 |  | #4 merged |  |
| `origin/fix-pit-building-pavement-2026-09-15` | 2026-09-15 | 未 |  | #3 merged |  |
| `origin/fix-pit-entry-buildings-livery-2026-09-15` | 2026-09-15 | 未 |  | #2 merged |  |
| `origin/audit-remediation-2026-09-14` | 2026-09-15 | 未 |  | #1 merged |  |
