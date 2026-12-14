# Automatic test runs (CI)

`.github/workflows/ci.yml` runs `cargo fmt --check` (Linux), clippy with
`-D warnings` and `cargo test` on every pull request, every push to `main`,
and by hand from the repo's Actions tab.

- **What gates a merge (Jason, 2026-12-08)**: Mac and Windows are the main
  audience. The Mac merge check (`scripts/merge-check.sh`) is the main gate
  and covers macOS. The cloud **macOS**, **Linux** and **Windows** jobs are
  advisory: they run on every pull request and train, and a failure is
  worth a look, but a train lands without waiting for them. GitHub's
  hosted macOS machines can queue for an hour. USD conformance, the
  sign-off check and split-when-touched still gate. merge-check.sh's last
  lines say which is which.
- **Windows** runs on GitHub's `windows-latest` with painting, physics and
  Python. It links the same pinned x86_64 MSVC CPython as the Windows
  release. Cycles and USD are off in the CI build.
  No GPU, so GPU tests skip. Some tests are known to fail on Windows at
  `main`. The job stays advisory (`continue-on-error`) until they're fixed
  or marked, then it becomes a gate. Jason's WinDev machine is kept for
  test builds and GPU or speed questions.

- **Where it runs (checked 2026-12-06)**: every run uses GitHub's own
  machines (`ubuntu-latest`, `macos-latest`), Jason's included. The
  workflow only picks a self-hosted runner when the person who started the
  run is the repo's owner, and since the repo moved to the `operandi3d`
  organization the owner is the organization, never a person. The repo is
  public, so GitHub's machines cost no minutes. The Linux runner on the
  old "gaming" box (below) was only still used by release builds, which
  now build Linux on GitHub too (`linux-build.yml`, see RELEASING.md); the
  box itself was retired on 2026-12-06. The notes below are kept for
  setting up a self-hosted runner again.
- **Linux** (as first set up) ran on Jason's Linux machine through a
  self-hosted runner. A manual run with "github_linux" ticked uses
  GitHub's Linux machine instead.
- **macOS** runs on GitHub's `macos-latest` (2026-12-08; the self-hosted
  Mac runner and the "github_mac" option are gone).
- Only runs Jason starts himself (his pushes and pull requests) use his
  machines. A push or pull request by anyone else runs on GitHub's machines
  (Mac at 10x minutes), so contributors' code never runs on Jason's.
- Physics is on by default since 2026-12-09 (maintainer). All three CI
  jobs and all test and release packages include it. Particle compute uses
  wgpu (Metal, Vulkan or DX12) and falls back to the CPU when the GPU path
  is unavailable.
- Cycles and USD aren't built; their features stay off. They're the Mac
  merge check's job (below).
- Python scripting is a default feature, so all three
  jobs build and test it, with the same pinned CPython the app bundles
  (`scripts/fetch-python.sh`). The separate "macOS + Python" job
  (2026-11-29) is gone.
- Pushes to `merge-train/...` branches run CI too, so a merge train
  (`scripts/merge-train.sh --push`) gets a cloud result.
- The Linux job also runs `scripts/area-deps.py --check --strict`, and
  so does `scripts/merge-check.sh`: either fails when a branch adds an area
  link against the flow inside a dependency cycle (see
  [AREA_DEPENDENCIES.md](AREA_DEPENDENCIES.md); what to do is in
  CONTRIBUTING.md, step 5).
- The Linux job also runs `scripts/function-size.py --check --base` against
  main: it fails when a function passes 150 code lines, when an
  allowlisted long function grows, or when a branch adds or raises a line
  in `scripts/function-size-allowlist.txt` (CONTRIBUTING.md, "Code style").
  A function with a reviewed `// function-size: allow - <reason>` comment
  above it is exempt; the job lists every exemption and marks the ones the
  branch adds ("NEW exemption") so the reviewer sees them. It fails on a
  marker without a real reason or on a function under the limit.
- `split-when-touched.yml` ("Split when touched") fails a pull request that
  edits an allowlisted function without splitting it first (its allowlist
  line didn't drop). The `urgent-fix` label turns it into a warning; adding
  or removing the label re-runs only this check. GitHub's Linux machine, a
  few seconds.

## The merge check: cloud half and Mac half

Since 2026-11-29 a merge needs two green results for the same commit:

| Where | What | Why there |
|---|---|---|
| Cloud CI (this file's jobs) | fmt, area dependencies, clippy and tests of the default build, with Python on macOS, Linux and Windows | Needs nothing of Jason's; runs in parallel with other PRs |
| `scripts/merge-check.sh` on Jason's Mac | fmt, area dependencies, then clippy and every test with Cycles and USD on (Python too, a default feature) | Cycles and USD libraries, the private spec tests and the real Apple GPU are only there |
| Nightly (`scripts/nightly.sh`) | Cycles alone and USD alone, each with every test; monkey sessions | Catches a feature that only breaks on its own, within a day |

The Mac half used to build the workspace six ways (plain clippy, each
extra alone, a Cycles+USD and a Python test build) and run every test
twice; now it's two builds and one test run. A docs-only branch
(Markdown, `docs/guide/`, `.github/`) skips the Mac half.

**Merge trains.** `scripts/merge-train.sh [--push] <branch or PR number> ...`
merges approved branches together onto `origin/main` (without touching any
checkout), saves the result as `merge-train/<time>`, optionally pushes it so
cloud CI runs on it, and runs the Mac half on it once. On success it prints
the fast-forward push for main; on failure, the two halves to try next.

## The Mac runner

Set up once:

1. On GitHub: the Operandi repo > Settings > Actions > Runners > New
   self-hosted runner > macOS, ARM64.
2. Run the commands that page shows, but make the folder
   `~/Developer/actions-runner`. When
   `./config.sh` asks, name the runner `operandi-mac` and accept the default
   labels (`self-hosted`, `macOS`, `ARM64`).
3. Don't run `./svc.sh install`; that would make it start with the Mac.

Turn it on when working on Operandi, and off when done:

```bash
cd ~/Developer/actions-runner && ./run.sh   # on; leave the window open
# Ctrl+C in that window                    # off
```

Start it from a Terminal where `cargo` works (rustup's `~/.cargo/bin` on the
PATH). Its builds live in `~/Developer/actions-runner/_work` (several GB);
deleting `_work` is safe and just makes the next run slower.

**Before the repo goes public**, remove the runner (Settings > Actions >
Runners) and switch the macOS job back to `macos-latest`: on a public repo
anyone's pull request could run code on the Mac. Public repos get GitHub's
machines free.

## The Linux runner

Set up once, on a 64-bit Ubuntu or Debian machine (8+ cores and about 60 GB
free is comfortable):

1. Build tools and Rust:
   ```bash
   sudo apt update && sudo apt install -y build-essential cmake pkg-config git curl libwayland-dev libxkbcommon-dev
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
   source ~/.cargo/env
   ```
   `source ~/.cargo/env` matters: `./config.sh` saves the current PATH for
   the runner, and the runner needs `cargo` on it.
2. On GitHub: the Operandi repo > Settings > Actions > Runners > New
   self-hosted runner > Linux, x64. Run the commands that page shows, with
   the folder at `~/actions-runner`. Name the runner `operandi-linux` and
   accept the default labels (`self-hosted`, `Linux`, `X64`).
3. Start it with the machine:
   `cd ~/actions-runner && sudo ./svc.sh install $USER && sudo ./svc.sh start`
   (`sudo ./svc.sh stop` / `uninstall` to stop or remove it).

The tests there run with `OPERANDI_TEST_GPU=off`, so the GPU tests skip
as they do on GitHub's machine: they compare the card's pictures and shader
maths with tolerances tuned to Apple's GPUs, and run on the Mac job. (On
2026-11-18 the gaming machine's card failed two of them by small rounding
differences and once crashed the test program.)

Builds live in `~/actions-runner/_work`; deleting `_work` is safe and just
makes the next run slower. While the runner is offline, Linux jobs wait in
the queue.

**Before the repo goes public**, remove this runner too and switch the Linux
job back to `ubuntu-latest`.

## Nightly run on the Mac

`scripts/nightly.sh` tests the newest local `main` every night, in its own
detached worktree `~/Developer/Operandi-nightly`, so it never touches a
checkout someone is working in. It's plain shell and cargo: no Claude.
It runs fmt, clippy, every test, 2,000 random monkey-user sessions
(`monkey_tests.rs`), and the Cycles and USD tests when their
libraries are built in the main checkout's `development/` folder.

Results go to `~/Developer/Operandi-Test-Results/`: `latest.md` (one line per
step, failing tests, and failures that are new since the night before),
`runs/<date>.md`, and full logs in `runs/<date>/`.

- Schedule it (02:30; if the Mac is asleep, it runs on wake):
  `scripts/nightly-install.sh`. Remove: `scripts/nightly-install.sh remove`.
- Run it now: `launchctl kickstart gui/$(id -u)/com.operandi.nightly`, or
  `scripts/nightly.sh` in a Terminal.
- The first night builds from cold; later nights reuse the worktree's
  build folder.
- Last, it runs the wiring sweep (`scripts/nightly-wiring-sweep.sh`, about
  20 minutes): the three `wiring_sweep_*` report tests and the field sweep
  (`field_sweep`: every number field in Tool Properties, tool panels,
  dialogs, Mini Properties and each item's Properties tabs is scrubbed,
  typed into and undone like a hand would), then
  `scripts/wiring-sweep-diff.py` compares with the night before.
  `latest-wiring-sweep.md` lists controls, Tool Properties settings and
  number fields that newly crash or do nothing, and what got fixed; the full output is in
  `wiring-sweep/<date>/` (pictures kept for 7 nights). A macOS
  notification appears only when something new broke. It never fails the
  night; `OPERANDI_NIGHTLY_WIRING=0` leaves it out.
