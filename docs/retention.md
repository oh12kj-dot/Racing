# Retention policy for ignored build/dist trees

`build/`, `dist/` and `target/` are gitignored: git cannot restore them.
This policy keeps them bounded and makes every deletion deliberate.

Tool: `py -I tools/clean_workspaces.py inventory|check|prune-dist|prune-worktrees|prune-build`
(use the `py` launcher: bare `python` may resolve to the WindowsApps stub)
(deletion commands are dry-run without `--apply`).

Making and removing the work folder of one session, and the shared assets: [worktrees.md](worktrees.md).
Run from a linked worktree, the tool looks at `build/` and `dist/` of the main checkout (since 2026-12-26; before that
`check` looked at the worktree's own empty `build/` and always passed).

## Project-only workspace (2026-12-20)

Do not create Race Spectator files or folders outside the project root. On Windows, the project root is the primary Racing checkout. Put worktrees and evidence under its ignored build/ directory, generated QA under target/, and shipped packages under dist/. This includes temporary files, scratch checkouts, logs, screenshots, bundles, staging paths, and compiler caches associated with the job. Set tool-specific output/cache and temporary paths inside the checkout before launching a job; do not fall back to the user profile, Desktop, another managed checkout, or global temp. Existing installed toolchains may be read. If a task cannot keep its writes in scope, stop that operation instead of opening a new external workspace. An existing shortcut may be read without changing its target.

For previously generated items outside the project, keep only unique source, references, and reproducible evidence, in the project. Delete regenerable output and redundant copies after checking the active shortcut, processes, references and verified rollback. Never remove another session's live work or an unverified original. Count actual free-space change, not the summed apparent size of hardlinked files.

## Enforcement (2026-12-15)

Budgets alone did not stop regrowth (see Keep-pinned below), so:

- **Session start**: run `check`. It FAILs on over-broad keep substrings
  (matching ≥2 dist dirs), non-keep dist dirs older than 6h, `build/` over
  50 GB, or ≥15 clean worktrees pending removal. Fix FAILs before coding.
- **`build_dist.ps1`** no longer prunes unrelated dist trees implicitly.
  Review the inventory at session end and remove only verified redundant
  owned outputs using the existing manifest/shortcut/rollback protections.
  A separate approved prune still uses the 6h grace; never remove another
  session's live or unverified candidates.
- **`package_app.ps1`** deletes only the unique, newly created Shipping UAT
  stage (`$Archive.stage`) after success (no links, no existing reused stage).
  The verified archive, including its matching symbols, is retained.
- **Useful incremental caches stay:** `build/shared/ue-ddc` is the common
  project-local filesystem DDC, counted against the build budget; never
  purge it just to make a validation clean. Worktree-local Cargo target and
  UBA are retained until that worktree is safely removed. Do not automatically
  migrate/delete the previous global UE cache. Only unavoidable small UE standard logs/traces/markers are the
  standing exception; no per-build approval. Controlled outputs stay inside
  Racing. See [worktrees.md](worktrees.md) for bounded growth monitoring.
- **Debug symbols stay in the archive** (`package_Shipping_*/Symbols`, since 2026-12-24); `dist/` ships
  without the `.pdb`. Keep the archive whose `Symbols/SOURCE_COMMIT.txt` matches the deployed build: a
  crash of that build cannot be read without it, and a rebuild does not give the same file.
- **QA candidates live in `target/app1/package_Shipping_*` archives.**
  Named hand-mirrors into `dist/` are prohibited; `dist/` holds at most
  current shortcut target + rollback + canonical `RaceSpectator`.
- **The active Windows shortcut is a live pin**, not a hand-maintained
  substring. Rotate the explicit rollback pin when moving the shortcut;
  never accumulate historic release pins.
- **Clean worktrees are removed at session end** (branch refs survive;
  untracked source is backed up by prune-build). Tracked-dirty trees stay.

## Budgets

- `dist/`: at most 3 directories — current shortcut target, one rollback
  generation (hardlinked snapshot preferred over a full copy), and the
  canonical output `dist/RaceSpectator`.
- `build/`: at most ~10 live worktrees/staging trees. Everything else is a
  prune candidate once it is tracked-clean and detached or integrated.
  Hard budget 50 GB (approved by KJ on 2027-01-01). The previous increase from
  25 GB to 40 GB on 2026-12-15 followed a measured retained baseline of 24.6 GB,
  which left too little room for parallel sessions. The 2026-12-13 `prune-build` run took `build/` from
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

On Windows, `inventory`, `check` and `prune-dist` read **Race Spectator.lnk**
from the user and Public Desktop known folders (including a redirected
Desktop). For each link, protect the exact top-level package containing its
executable under this checkout's `dist/`. Neither similarly named directories
nor copies sharing hardlinked files become live pins. A missing, unreadable
or broken shortcut with no verifiable target blocks pruning with exit code 2.
Non-Windows runs retain the explicit pin policy.

Other pins live in `tools/clean_workspaces.py` and can be extended in
`build/.keep-workspaces.json`:

- `dist/RaceSpectator` (canonical output, always kept even if the shortcut points elsewhere)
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
   After hashing, it checks the live shortcut and pins **again** before
   each deletion. A package promoted during hashing is skipped; its manifest
   alone is not evidence of deletion. Test this without deleting releases:
   `py -I -B -m unittest discover -s tools -p test_clean_workspaces.py -v`.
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
