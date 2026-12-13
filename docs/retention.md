# Retention policy for ignored build/dist trees

`build/`, `dist/` and `target/` are gitignored: git cannot restore them.
This policy keeps them bounded and makes every deletion deliberate.

Tool: `python -I tools/clean_workspaces.py inventory|prune-dist|prune-worktrees|prune-build`
(deletion commands are dry-run without `--apply`).

## Budgets

- `dist/`: at most 3 directories — current shortcut target, one rollback
  generation (hardlinked snapshot preferred over a full copy), and the
  canonical output `dist/RaceSpectator`.
- `build/`: at most ~10 live worktrees/staging trees. Everything else is a
  prune candidate once it is tracked-clean and detached or integrated.
  Hard budget 25 GB. The 2026-12-13 `prune-build` run took `build/` from
  92.3 GB to 14.1 GB (67 top entries retained, including the manifests,
  evidence copies and worktree backups under `build/retention-manifests/`;
  see that directory's `build-prune-20261213/`, `evidence-20261213/` and
  `wt-backup-20261213/`). Branch-checked-out worktrees and pinned trees are
  kept intact; detached dirty worktrees are removed only after backing up
  `git diff HEAD` plus untracked source/text files (generated traces and
  binaries are regenerable and are not backed up).
- `target/`: QA outputs carry an expiry in their directory name/date;
  regenerate instead of keeping.

## Keep-pinned

The pinned set lives in `tools/clean_workspaces.py` (`KEEP_SUBSTRINGS`) and
can be extended in `build/.keep-workspaces.json`. As of 2026-12-13 (after the
canonical `build_dist.ps1` output was verified end-to-end and the desktop
shortcut was switched to it):

- `dist/RaceSpectator` (canonical output; also the current shortcut target)
- `dist/RaceSpectator-unified-dust-1213` (rollback generation)
- `dist/RaceSpectator-dust-venue-1213` (second rollback generation)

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
