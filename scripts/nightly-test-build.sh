#!/bin/sh
# The nightly test build: builds GitHub's newest main for macOS, Windows and
# Linux (scripts/test-build.sh) when main has changed since the last nightly
# build, keeps it on this Mac, and writes its "what to check" list. It never
# publishes. The maintainer tries the build with the list, and once he
# approves it, that same build goes up with
#
#   scripts/test-build.sh --publish <its folder>
#
# (the maintainer, 2026-12-16: no more automatic test builds on GitHub).
#
#   scripts/nightly-test-build.sh            build if main moved
#   scripts/nightly-test-build.sh --force    build anyway
#
# scripts/nightly.sh runs it after the night's tests pass, when the
# schedule was installed with `scripts/nightly-install.sh --test-builds`.
# It can also be run by hand. Needs what test-build.sh needs: the GitHub CLI
# signed in (Linux builds on GitHub's machine unless OPERANDI_LINUX_SSH or
# OPERANDI_LINUX_WSL names one), and OPERANDI_WINDOWS_SSH for Windows (left
# out when unset; such a build can't be published).
#
# Where things go:
#   ~/Developer/Operandi-Builds/nightly/<date> <commit>/
#       Operandi Test Build ... .app   the Mac app, ready to open
#       CHECK.md                       what to check (see below)
#       upload/                        the three files --publish puts up
#   E:\Operandi-Builds\nightly <date> <commit>\ on the Windows machine:
#       the Windows build unzipped, ready to run.
# The newest NIGHTLY_KEEP builds are kept on each machine.
#
# CHECK.md lists the pull requests merged since the build that is public
# now, and the open "Things to try" cards: those for these pull requests
# first, then the older ones still waiting. The cards are read from
# OPERANDI_THINGS_TO_TRY (default ~/Developer/Operandi-Handoff/things-to-try.html,
# a copy of the Things to try page that the threads editing that page keep
# up to date; see scripts/test-build-checklist.py).
#
# Log: ~/Developer/Operandi-Test-Results/test-build/<date>.log, and
# latest-test-build.md says what happened, with the list. A finished build
# or a failure also shows a macOS notification.
set -u
PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin"
export PATH

# Nightly builds kept on each machine: about a week of nights main moved.
NIGHTLY_KEEP=7

REPO=$(cd "$(dirname "$0")/.." && git rev-parse --path-format=absolute --git-common-dir)
REPO=$(dirname "$REPO")
OUT="${OPERANDI_NIGHTLY_OUT:-$HOME/Developer/Operandi-Test-Results}"
BUILDS="${OPERANDI_NIGHTLY_BUILDS:-$HOME/Developer/Operandi-Builds/nightly}"
WIN_BUILDS="${OPERANDI_NIGHTLY_WINDOWS_BUILDS:-/e/Operandi-Builds}"
CARDS="${OPERANDI_THINGS_TO_TRY:-$HOME/Developer/Operandi-Handoff/things-to-try.html}"
STAMP=$(date +%Y-%m-%d)
LOG="$OUT/test-build/$STAMP.log"
STATUS="$OUT/latest-test-build.md"
mkdir -p "$OUT/test-build" "$BUILDS"

FORCE=0
[ "${1:-}" = --force ] && FORCE=1

note() { # title, message: a macOS notification (best effort)
    command -v osascript >/dev/null 2>&1 || return 0
    osascript -e "display notification \"$2\" with title \"$1\"" >/dev/null 2>&1 || true
}
finish() { # result line, exit code
    printf '# Test build %s: %s\n\nLog: `%s`\n' "$STAMP" "$1" "$LOG" >"$STATUS"
    printf '%s\n' "$1" >>"$LOG"
    exit "$2"
}
info() { # folder, key: a value from that build's build-info.env
    sed -n "s/^$2='\(.*\)'\$/\1/p" "$1/build-info.env" 2>/dev/null
}

{
    echo "== Nightly test build, $(date)"
} >"$LOG"

if ! git -C "$REPO" fetch --quiet origin main >>"$LOG" 2>&1; then
    note "Operandi test build" "Couldn't reach GitHub; no test build tonight."
    finish "failed: couldn't fetch main from GitHub" 1
fi
MAIN=$(git -C "$REPO" rev-parse FETCH_HEAD)

# The public build's commit, from the hidden line test-build.sh writes in
# the release notes (empty when gh can't tell).
GH_REPO=$(gh repo view "$(git -C "$REPO" remote get-url origin)" --json nameWithOwner -q .nameWithOwner 2>>"$LOG")
export GH_REPO
PUBLIC=$(gh release view test-build --json body -q .body 2>/dev/null |
    grep '^<!-- operandi-build ' | head -1 | tr ' ' '\n' | sed -n 's/^mac=//p')

PLATFORMS=mac,linux
[ -n "${OPERANDI_WINDOWS_SSH:-}" ] && PLATFORMS=mac,windows,linux

LAST="$BUILDS/latest"
if [ "$FORCE" = 0 ]; then
    if [ "$(info "$LAST" COMMIT)" = "$MAIN" ]; then
        finish "skipped: last night's build is already main ($(printf '%.9s' "$MAIN")): $(cd "$LAST" && pwd -P)" 0
    fi
    if [ "$PUBLIC" = "$MAIN" ]; then
        finish "skipped: the public test build is already main ($(printf '%.9s' "$MAIN"))" 0
    fi
fi

# Built into a temporary folder, then named after the commit test-build.sh
# actually built (main can move in between).
TMP="$BUILDS/.building"
rm -rf "$TMP"
echo "Building main at $(printf '%.9s' "$MAIN") for $PLATFORMS" >>"$LOG"
if ! OPERANDI_TEST_BUILD_OUTPUT="$TMP" sh "$REPO/scripts/test-build.sh" main --platforms "$PLATFORMS" >>"$LOG" 2>&1; then
    note "Operandi test build failed" "Tonight's test build failed. See latest-test-build.md."
    finish "**FAILED** (see the log)" 1
fi
BUILT=$(info "$TMP" COMMIT)
SHORT=$(printf '%.9s' "$BUILT")
DEST="$BUILDS/$STAMP $SHORT"
rm -rf "$DEST"
mv "$TMP" "$DEST"
rm -f "$LAST"
ln -s "$DEST" "$LAST"
# Only the build's own files: the scratch folders go (their logs stay).
rm -rf "$DEST/windows" "$DEST/linux"

# The Mac app, unzipped next to its zip so it opens with a double-click.
ditto -x -k "$DEST/upload/Operandi-Test-macOS.zip" "$DEST" >>"$LOG" 2>&1 ||
    echo "Couldn't unzip the Mac app" >>"$LOG"
MAC_APP=$(find "$DEST" -maxdepth 1 -name '*.app' | head -1)

# The Windows build, unzipped on the Windows machine. test-build.sh leaves
# the zip there as ~/operandi-test-build-windows.out.
WIN_EXE=""
if [ -n "${OPERANDI_WINDOWS_SSH:-}" ]; then
    WIN_NAME="nightly $STAMP $SHORT"
    cat >"$OUT/test-build/unzip-windows.sh" <<EOF
#!/bin/bash
set -eu
D="$WIN_BUILDS/$WIN_NAME"
rm -rf "\$D" && mkdir -p "\$D"
/c/Windows/System32/tar.exe -xf "\$(cygpath -w ~/operandi-test-build-windows.out)" -C "\$(cygpath -w "\$D")"
# Keep the newest $NIGHTLY_KEEP nightly folders.
ls -dt "$WIN_BUILDS"/nightly\\ * 2>/dev/null | tail -n +$((NIGHTLY_KEEP + 1)) | while IFS= read -r old; do rm -rf "\$old"; done
# The zip holds one folder; print where its Operandi.exe is.
cygpath -w "\$(find "\$D" -maxdepth 2 -name Operandi.exe | head -1)"
EOF
    if scp -q "$OUT/test-build/unzip-windows.sh" "$OPERANDI_WINDOWS_SSH:operandi-unzip-nightly.sh" >>"$LOG" 2>&1; then
        WIN_EXE=$(ssh -o ConnectTimeout=10 -o BatchMode=yes "$OPERANDI_WINDOWS_SSH" \
            '"C:\Program Files\Git\bin\bash.exe" -l operandi-unzip-nightly.sh' 2>>"$LOG" | tr -d '\r' | tail -1)
    fi
    [ -n "$WIN_EXE" ] || echo "Couldn't unzip the Windows build on $OPERANDI_WINDOWS_SSH" >>"$LOG"
fi

# What to check.
python3 "$REPO/scripts/test-build-checklist.py" --repo "$REPO" --since "$PUBLIC" --until "$BUILT" \
    --cards "$CARDS" >"$DEST/CHECK.md" 2>>"$LOG" ||
    echo "(Couldn't write the list; see the log.)" >"$DEST/CHECK.md"

# Keep the newest NIGHTLY_KEEP builds here too.
ls -dt "$BUILDS"/20* 2>/dev/null | tail -n +$((NIGHTLY_KEEP + 1)) | while IFS= read -r old; do
    rm -rf "$old"
done

MISSING=""
[ -n "${OPERANDI_WINDOWS_SSH:-}" ] || MISSING=" Windows wasn't built (OPERANDI_WINDOWS_SSH isn't set), so this one can't be published."
{
    printf '# Test build %s: built main %s, waiting for your check\n\n' "$STAMP" "$SHORT"
    printf 'Nothing was published.%s\n\n' "$MISSING"
    printf -- '- Mac app: `%s`\n' "${MAC_APP:-$DEST}"
    [ -z "$WIN_EXE" ] || printf -- '- Windows: `%s` on %s\n' "$WIN_EXE" "$OPERANDI_WINDOWS_SSH"
    printf -- '- Linux: `%s/upload/Operandi-Test-Linux-x86_64.AppImage`\n' "$DEST"
    printf -- '- Publish it once approved: `scripts/test-build.sh --publish "%s"`\n\n' "$DEST"
    printf 'Log: `%s`\n\n' "$LOG"
    cat "$DEST/CHECK.md"
} >"$STATUS"
cp "$STATUS" "$DEST/README.md"
printf 'built main %s into %s\n' "$SHORT" "$DEST" >>"$LOG"
note "Operandi test build ready" "Main $SHORT is built. Check it with latest-test-build.md, then publish."
exit 0
