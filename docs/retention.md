# Retention policy for ignored build/dist trees

`build/`, `dist/` and `target/` are gitignored: git cannot restore them.
This policy keeps them bounded and makes every deletion deliberate.

Tool: `py -I tools/clean_workspaces.py inventory|check|prune-dist|prune-worktrees|prune-build`
(use the `py` launcher: bare `python` may resolve to the WindowsApps stub)
(deletion commands are dry-run without `--apply`).

## Enforcement (2026-12-15)

Budgets alone did not stop regrowth (see Keep-pinned below), so:

- **Session start**: run `check`. It FAILs on over-broad keep substrings
  (matching ≥2 dist dirs), non-keep dist dirs older than 6h, `build/` over
  40 GB, or ≥15 clean worktrees pending removal. Fix FAILs before coding.
- **`build_dist.ps1`** ends with `prune-dist --apply --grace-hours 6`:
  stale hand-mirrored dist dirs are deleted (manifest first); the 6h grace
  protects same-day QA candidates. Prune failure warns, never fails a build.
- **`package_app.ps1`** deletes its own UAT staging dir (`$Archive.stage`)
  on success paths; the verified archive is the retained artifact.
- **QA candidates live in `target/app1/package_Shipping_*` archives.**
  Named hand-mirrors into `dist/` are prohibited; `dist/` holds at most
  current shortcut target + rollback + canonical `RaceSpectator`.
- **Pins are exact dist dir names, max two** (shortcut target + rollback).
  Rotate them in the same change that moves the shortcut; never accumulate.
- **Clean worktrees are removed at session end** (branch refs survive;
  untracked source is backed up by prune-build). Tracked-dirty trees stay.

## Budgets

- `dist/`: at most 3 directories — current shortcut target, one rollback
  generation (hardlinked snapshot preferred over a full copy), and the
  canonical output `dist/RaceSpectator`.
- `build/`: at most ~10 live worktrees/staging trees. Everything else is a
  prune candidate once it is tracked-clean and detached or integrated.
  Hard budget 40 GB (raised from 25 GB on 2026-12-15: measurement showed the
  retained baseline alone was 24.6 GB, so parallel sessions breached 25 GB
  within the hour and `check` was permanently FAIL). The 2026-12-13 `prune-build` run took `build/` from
  92.3 GB to 14.1 GB (67 top entries retained, including the manifests,
  evidence copies and worktree backups under `build/retention-manifests/`;
  see that directory's `build-prune-20261213/`, `evidence-20261213/` and
  `wt-backup-20261213/`). Clean worktrees (branch or detached) are removed
  after backing up `git diff HEAD` plus untracked source/text files
  (generated traces and binaries are regenerable and are not backed up);
  tracked-dirty worktrees are kept intact. The 2026-12-15 run took
  `build/` from 232 GB to 24.3 GB, again with manifests, evidence and
  worktree backups under `build/retention-manifests/` (dated `2026-12-15`).
- `target/`: QA outputs carry an expiry in their directory name/date;
  regenerate instead of keeping.

## Keep-pinned

The pinned set lives in `tools/clean_workspaces.py` (`KEEP_SUBSTRINGS`) and
can be extended in `build/.keep-workspaces.json`. As of 2026-12-15:

- `dist/RaceSpectator` (canonical output and current desktop shortcut target, kept by the tool's name check)
- `dist/RaceSpectator-formula-pit-stance-1215` (rollback generation)
- `build/race-speech-generated` (generated English speech-bank staging for
  `package_app.ps1`, pinned via `KEEP_BUILD_TOPS`; pruning it on 2026-12-15
  shipped silent commentary/radio/subtitles, so `package_app.ps1` now fails
  Shipping builds and `distribution.py package` requires the bank)

Never pin bare substrings such as `dist/RaceSpectator` or `build/astra`:
the 2026-12-15 audit found the former matched all 62 dist dirs (57 GB) and
dozens of build worktrees were pinned individually, regrowing `build/` to
232 GB within two days of the 2026-12-13 prune. Pins were reset to the
three dist dirs above; the 2026-12-15 prune deleted the other 59 dist
dirs and all clean worktrees (branch refs preserved), leaving 12
tracked-dirty worktrees untouched.

Retired 2026-12-13: the staging provenance trees `build/immersion-phase2-work`,
`build/gt3-face-audit` and `build/dust-reflect-1213` (about 12.6 GB), removed
after symlink/junction targets were verified intact. Still tracked-dirty
worktrees and active named-branch worktrees remain `REVIEW-*` and are not
auto-deleted; see the inventory classes below.

## Deletion protocol

1. Run `inventory` and review classes (`KEEP-PINNED`, `DELETE-CANDIDATE`,
   `REVIEW-*`). Nothing tracked-dirty is ever auto-deleted.
2. `prune-dist --apply` writes a manifest (file list + SHA-256 of
   exe/dll/pak/utoc/ucas) to `build/retention-manifests/` before deleting.
3. Worktrees are removed with `git worktree remove` (never raw `rm` of the
   directory), so git registration stays consistent. Branch refs are kept;
   delete merged branches separately after confirming integration.
4. New experiments: use a worktree under `build/wt-<topic>-<date>` and share
   `ue/Content` by junction instead of copying it. Copying generated content
   requires adding the path to the keep list first.

## Shipped artifact provenance

Every directory produced by the canonical pipeline must contain
`SOURCE_COMMIT.txt` (HEAD sha + dirty flag). `package_app.ps1` writes it;
hand-assembled clone-chain outputs do not qualify as releases.
