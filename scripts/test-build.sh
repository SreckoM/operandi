#!/bin/sh
# Builds the Mac, Windows and Linux test apps, and (as a separate step, once
# the maintainer has tried that build and approved it) puts them on one
# rolling GitHub pre-release, "Test build" (tag `test-build`), replacing the
# files that were there. Testers keep one link that always has the newest
# build:
#
#   https://github.com/<owner>/<repo>/releases/tag/test-build
#
#   scripts/test-build.sh                 build GitHub's main; publish nothing
#   scripts/test-build.sh <branch>        build that branch from GitHub
#   scripts/test-build.sh --platforms mac only the Mac (or windows, linux,
#                                         or a list: mac,linux)
#   scripts/test-build.sh --publish <folder>
#                                         upload a build made earlier, as it
#                                         is (no rebuild): the folder it
#                                         printed (its build-info.env says
#                                         which commit). Needs all three
#                                         systems, from one commit.
#
# Building never uploads (the maintainer, 2026-12-16): every test build is
# tried by hand first, with its "what to check" list, and only the build he
# approved is published, byte for byte. --no-upload is still accepted and
# changes nothing. The nightly run builds one each night main moved
# (scripts/nightly-test-build.sh).
#
# OPERANDI_WINDOWS_SSH=user@host is the Windows machine. Windows builds
# there over ssh, in its checkout (OPERANDI_WINDOWS_SSH_REPO, default
# Developer/Operandi under its home folder), the same way scripts/release.sh
# does, while the Mac builds here. Linux builds on GitHub's own Linux
# machine (the "Linux build" workflow, .github/workflows/linux-build.yml),
# in the older-Linux container so the AppImage runs on older Linux too;
# nothing of yours needs to be on. To build on a Linux machine of your own
# instead, set OPERANDI_LINUX_SSH=user@host: it builds there in its
# checkout (OPERANDI_LINUX_SSH_REPO, default Development/Operandi) with
# scripts/build-release-container.sh, which needs podman. Or set
# OPERANDI_LINUX_WSL=user@host to build in WSL on a Windows machine (the
# Windows build machine's Debian, say): ssh lands in Windows and the build
# runs in its WSL distro (OPERANDI_LINUX_WSL_DISTRO, default Debian), in
# the same checkout path and container. Unlike GitHub's machine, both keep
# the Cycles and Rust builds between runs, so only what changed rebuilds.
#
# It builds what is on GitHub, never a local-only commit, so each file's
# source is public (the GPL). The Mac app is a QA build
# (scripts/bundle-dev.sh with Cycles), not signed or notarized. All
# three include physics (maintainer, 2026-12-09) and are built for the
# "test" update channel. The build
# happens in its own worktree, ~/Developer/Operandi-test-build, so it
# never switches branches in your main checkout. It never touches real
# releases such as v0.1.0, only the `test-build` tag and its release.
# Files that look like Foundry content or a private model stop the build.
#
# Needs the GitHub CLI, signed in (gh auth login). Plain-words guide:
# docs/RELEASING.md, "Test builds".
set -eu

say() { printf '%s\n' "$*"; }
stop() { printf '\nSTOPPED: %s\n' "$*" >&2; exit 1; }
usage() { sed -n '2,/^set -eu/p' "$0" | sed '$d; s/^# \{0,1\}//'; exit "${1:-0}"; }

TAG=test-build
TITLE="Test build"
MAC_FILE=Operandi-Test-macOS.zip
WIN_FILE=Operandi-Test-Windows-x64.zip
LINUX_FILE=Operandi-Test-Linux-x86_64.AppImage
# File names that must never be in a public download: Sylvain's model,
# Foundry content, Modo scenes and presets, and Mesa's software OpenGL
# (a Hydra testing aid on GPU-less Windows VMs, never shipped).
FORBIDDEN='sylvain|hc02|foundry|modo|\.lx[op]$|opengl32\.dll$|libgallium'

# ---- Arguments
BRANCH=main
PLATFORMS=mac,windows,linux
PUBLISH=""
GOT_BRANCH=0
while [ $# -gt 0 ]; do
    case "$1" in
        -h | --help) usage 0 ;;
        --no-upload) ;; # the default now; kept so old commands still work
        --publish) [ $# -ge 2 ] || usage 1; PUBLISH="$2"; shift ;;
        --publish=*) PUBLISH="${1#--publish=}" ;;
        --platforms) [ $# -ge 2 ] || usage 1; PLATFORMS="$2"; shift ;;
        --platforms=*) PLATFORMS="${1#--platforms=}" ;;
        -*) say "Unknown option $1"; usage 1 ;;
        *) [ "$GOT_BRANCH" = 0 ] || stop "Give only one branch (got $BRANCH and $1)."; BRANCH="$1"; GOT_BRANCH=1 ;;
    esac
    shift
done
BRANCH="${BRANCH#origin/}"
WANT_MAC=0; WANT_WINDOWS=0; WANT_LINUX=0
for p in $(printf '%s' "$PLATFORMS" | tr ',' ' '); do
    case "$p" in
        mac | macos) WANT_MAC=1 ;;
        windows) WANT_WINDOWS=1 ;;
        linux) WANT_LINUX=1 ;;
        *) stop "Unknown platform \"$p\" (use mac, windows, linux)." ;;
    esac
done
[ "$WANT_MAC$WANT_WINDOWS$WANT_LINUX" != 000 ] || stop "Nothing to build."
[ "$(uname)" = Darwin ] || stop "Run this on the Mac."

# The main checkout, wherever this copy of the script lives.
REPO="${OPERANDI_REPO:-}"
if [ -z "$REPO" ]; then
    REPO="$(cd "$(dirname "$0")" && git rev-parse --path-format=absolute --git-common-dir)"
    REPO="$(dirname "$REPO")"
fi
TREE="$(dirname "$REPO")/Operandi-test-build"
OUT="${OPERANDI_TEST_BUILD_OUTPUT:-$HOME/Developer/Operandi-Builds/test-build}"
WIN_SSH="${OPERANDI_WINDOWS_SSH:-}"
WIN_REPO="${OPERANDI_WINDOWS_SSH_REPO:-Developer/Operandi}"
LINUX_SSH="${OPERANDI_LINUX_SSH:-}"
LINUX_REPO="${OPERANDI_LINUX_SSH_REPO:-Development/Operandi}"
# Linux in WSL on a Windows machine: ssh to Windows, then into the distro.
LINUX_WSL=""
if [ -n "${OPERANDI_LINUX_WSL:-}" ]; then
    LINUX_SSH="$OPERANDI_LINUX_WSL"
    LINUX_WSL="${OPERANDI_LINUX_WSL_DISTRO:-Debian}"
fi
LINUX_WORKFLOW=linux-build.yml
# Linux on GitHub's machine unless a Linux machine of your own is named.
LINUX_ON_GITHUB=0
[ "$WANT_LINUX" = 1 ] && [ -z "$LINUX_SSH" ] && LINUX_ON_GITHUB=1

# remote_sh <login> <WSL distro or empty> <command>: runs a one-line shell
# command (no double quotes in it) on that machine, inside the WSL distro
# when one is given. Windows' cmd sits in between for WSL, so the command
# goes over in double quotes, which cmd leaves alone; wsl starts in the
# Windows home folder, so the command starts with a cd to the distro's.
remote_sh() {
    if [ -n "$2" ]; then
        ssh -o ConnectTimeout=10 -o BatchMode=yes "$1" "wsl -d $2 -- sh -c \"cd && $3\""
    else
        ssh -o ConnectTimeout=10 -o BatchMode=yes "$1" "$3"
    fi
}

# ---- Publish a build made earlier (--publish <folder>)
# upload_build: puts $OUT/upload/* on the pre-release. Needs COMMIT, BRANCH,
# GH_REPO, WANT_<system> and <system>_BUILT.
upload_build() {
    say
    say "== Uploading to the \"$TITLE\" pre-release"
    # A hidden line in the release notes remembers which commit each file came
    # from and when it was built (Unix seconds), so a Mac-only run still says
    # where the Windows file it leaves in place came from, and the app's update
    # check can compare build times:
    #   <!-- operandi-build mac=<sha> mac_time=<unix> windows=<sha> windows_time=<unix>
    #        linux=<sha> linux_time=<unix> -->  (all on one line)
    OLD_BODY="$(gh release view "$TAG" --json body -q .body 2>/dev/null || true)"
    was() { printf '%s\n' "$OLD_BODY" | grep '^<!-- operandi-build ' | head -1 | tr ' ' '\n' | sed -n "s/^$1=//p"; }
    MAC_SHA="$(was mac)"; MAC_TIME="$(was mac_time)"
    WIN_SHA="$(was windows)"; WIN_TIME="$(was windows_time)"
    LINUX_SHA="$(was linux)"; LINUX_TIME="$(was linux_time)"
    [ "$WANT_MAC" = 1 ] && MAC_SHA="$COMMIT" && MAC_TIME="$MAC_BUILT"
    [ "$WANT_WINDOWS" = 1 ] && WIN_SHA="$COMMIT" && WIN_TIME="$WIN_BUILT"
    [ "$WANT_LINUX" = 1 ] && LINUX_SHA="$COMMIT" && LINUX_TIME="$LINUX_BUILT"
    URL_BASE="https://github.com/$GH_REPO"
    line() { # platform, file, sha
        [ -n "$3" ] || return 0
        say "- **$1**: \`$2\`, built from [\`$(printf '%.8s' "$3")\`]($URL_BASE/tree/$3) ($(git -C "$REPO" log -1 --format='%s, %cd' --date=format:'%b %d %H:%M' "$3" 2>/dev/null || echo "commit $3"))."
    }
    NOTES="$OUT/notes.md"
    {
        say "The newest test build of Operandi. It isn't a release: the files here are replaced every time a new test build goes up, so this page always has the latest."
        say
        say "Built from \`$BRANCH\` on $(date '+%b %d %Y, %H:%M %Z')."
        say
        line macOS "$MAC_FILE" "$MAC_SHA"
        line Windows "$WIN_FILE" "$WIN_SHA"
        line Linux "$LINUX_FILE" "$LINUX_SHA"
        say
        say "**macOS** (Apple silicon): unzip and drag the app to Applications. It isn't notarized, so the first time macOS refuses to open it: open System Settings > Privacy & Security, scroll down and click **Open Anyway**. Or run \`xattr -dr com.apple.quarantine \"/Applications/Operandi Test Build\"*.app\` in Terminal."
        say
        say "**Windows** (64-bit): unzip anywhere and run \`Operandi.exe\`. It isn't signed, so Windows may warn first (More info > Run anyway)."
        say
        say "**Linux** (x86_64): make it runnable (\`chmod +x Operandi-Test-Linux-x86_64.AppImage\`) and open it. Rendering uses an NVIDIA or AMD GPU when there is one (AMD also needs the HIP runtime from ROCm), otherwise the CPU."
        say
        say "Found a bug? Use Help > Report Bug or Idea… in the app."
        say
        say "Operandi is free software under the GNU GPL v3; each file's source is the commit linked above. Not affiliated with or endorsed by Foundry."
        say
        say "<!-- operandi-build mac=$MAC_SHA mac_time=$MAC_TIME windows=$WIN_SHA windows_time=$WIN_TIME linux=$LINUX_SHA linux_time=$LINUX_TIME -->"
    } > "$NOTES"

    if gh release view "$TAG" >/dev/null 2>&1; then
        gh release upload "$TAG" "$OUT/upload"/* --clobber
        # Move the tag to this commit, so GitHub's source download matches.
        gh api -X PATCH "repos/$GH_REPO/git/refs/tags/$TAG" -f sha="$COMMIT" -F force=true >/dev/null
        gh release edit "$TAG" --title "$TITLE" --notes-file "$NOTES" --prerelease --latest=false >/dev/null
    else
        gh release create "$TAG" "$OUT/upload"/* --target "$COMMIT" --title "$TITLE" \
            --notes-file "$NOTES" --prerelease --latest=false >/dev/null
    fi

    say
    say "Done: $(gh release view "$TAG" --json url -q .url)"
}
if [ -n "$PUBLISH" ]; then
    [ "$GOT_BRANCH" = 0 ] || stop "--publish takes a build folder, not a branch: the build already says which commit it is."
    OUT="$(cd "$PUBLISH" 2>/dev/null && pwd)" || stop "There's no build folder $PUBLISH."
    [ -f "$OUT/build-info.env" ] || stop "$OUT has no build-info.env, so it isn't a finished test build."
    COMMIT=""; BRANCH=""; MAC_BUILT=""; WIN_BUILT=""; LINUX_BUILT=""
    # shellcheck disable=SC1091 # written by this script below
    . "$OUT/build-info.env"
    [ -n "$COMMIT" ] || stop "$OUT/build-info.env doesn't say which commit it is."
    WANT_MAC=0; WANT_WINDOWS=0; WANT_LINUX=0
    [ -n "$MAC_BUILT" ] && [ -s "$OUT/upload/$MAC_FILE" ] && WANT_MAC=1
    [ -n "$WIN_BUILT" ] && [ -s "$OUT/upload/$WIN_FILE" ] && WANT_WINDOWS=1
    [ -n "$LINUX_BUILT" ] && [ -s "$OUT/upload/$LINUX_FILE" ] && WANT_LINUX=1
    # One commit, all three systems (the maintainer, 2026-12-16), so the
    # public build never mixes commits.
    [ "$WANT_MAC$WANT_WINDOWS$WANT_LINUX" = 111 ] ||
        stop "$OUT doesn't have all three systems (macOS $WANT_MAC, Windows $WANT_WINDOWS, Linux $WANT_LINUX). Build them together, then publish."
    for f in "$OUT/upload"/*; do
        case "$f" in */"$MAC_FILE" | */"$WIN_FILE" | */"$LINUX_FILE") ;; *) stop "Unexpected file in $OUT/upload: $f" ;; esac
    done
    command -v gh >/dev/null 2>&1 || stop "The GitHub CLI isn't installed. Run: brew install gh   then: gh auth login"
    gh auth status >/dev/null 2>&1 || stop "The GitHub CLI isn't signed in. Run: gh auth login"
    GH_REPO="$(gh repo view "$(git -C "$REPO" remote get-url origin)" --json nameWithOwner -q .nameWithOwner)" ||
        stop "Couldn't find the repo on GitHub."
    export GH_REPO
    # The notes quote the commit's subject, so have it here.
    git -C "$REPO" cat-file -e "$COMMIT^{commit}" 2>/dev/null || git -C "$REPO" fetch --quiet origin "$BRANCH" || true
    say "== Publishing $(printf '%.8s' "$COMMIT") ($BRANCH) from $OUT"
    upload_build
    exit 0
fi

# ---- Checks
say "== Checks"
# A Linux machine that is named but can't be reached (switched off, say)
# falls back to GitHub's machine rather than stopping the whole build.
if [ "$WANT_LINUX" = 1 ] && [ "$LINUX_ON_GITHUB" = 0 ]; then
    if remote_sh "$LINUX_SSH" "$LINUX_WSL" "cd $LINUX_REPO && git rev-parse --git-dir && command -v podman" >/dev/null 2>&1; then
        :
    else
        say "   Linux: can't reach $LINUX_SSH (or it has no checkout at $LINUX_REPO, or no podman); building on GitHub's machine instead"
        LINUX_ON_GITHUB=1
    fi
fi
if [ "$LINUX_ON_GITHUB" = 1 ]; then
    command -v gh >/dev/null 2>&1 || stop "The GitHub CLI isn't installed. Run: brew install gh   then: gh auth login"
    gh auth status >/dev/null 2>&1 || stop "The GitHub CLI isn't signed in. Run: gh auth login"
    ORIGIN_URL="$(git -C "$REPO" remote get-url origin)" || stop "The checkout has no \"origin\" remote."
    GH_REPO="$(gh repo view "$ORIGIN_URL" --json nameWithOwner -q .nameWithOwner)" || stop "Couldn't find the repo on GitHub."
    export GH_REPO
fi
if [ "$WANT_WINDOWS" = 1 ]; then
    [ -n "$WIN_SSH" ] || stop "Windows builds over ssh: set OPERANDI_WINDOWS_SSH=user@host (or use --platforms mac)."
    ssh -o ConnectTimeout=10 -o BatchMode=yes "$WIN_SSH" "cd $WIN_REPO && git rev-parse --git-dir" >/dev/null 2>&1 ||
        stop "Can't reach the Windows machine $WIN_SSH over ssh, or it has no checkout at $WIN_REPO."
    say "   Windows: $WIN_SSH is reachable"
fi
if [ "$LINUX_ON_GITHUB" = 1 ]; then
    gh workflow view "$LINUX_WORKFLOW" >/dev/null 2>&1 ||
        stop "The $LINUX_WORKFLOW workflow isn't on GitHub's main yet, so Linux can't build there. Set OPERANDI_LINUX_SSH=user@host to build on a Linux machine of your own, or leave linux out of --platforms."
    say "   Linux: builds on GitHub's machine ($LINUX_WORKFLOW)"
elif [ "$WANT_LINUX" = 1 ]; then
    say "   Linux: $LINUX_SSH${LINUX_WSL:+ (WSL $LINUX_WSL)} is reachable"
fi

git -C "$REPO" fetch --quiet origin "$BRANCH" ||
    stop "There's no branch \"$BRANCH\" on GitHub. Test builds only come from pushed branches."
COMMIT="$(git -C "$REPO" rev-parse FETCH_HEAD)"
SHORT="$(git -C "$REPO" rev-parse --short=8 "$COMMIT")"
SUBJECT="$(git -C "$REPO" log -1 --format=%s "$COMMIT")"

# One run at a time. The lock is a folder holding its run's process id.
# A lock whose process is gone, or one older than LOCK_HOURS (a full
# three-platform build takes well under that), was left by a run that died
# (a crash, a reboot, a kill -9), so it is cleared instead of blocking
# every run after it.
LOCK_HOURS=6
mkdir -p "$OUT" || stop "Can't make the output folder $OUT (is its drive mounted?)."
# One lock for every output folder: the runs share the build worktree.
LOCK="${OPERANDI_TEST_BUILD_LOCK:-$HOME/Developer/Operandi-Builds/.test-build-running}"
mkdir -p "$(dirname "$LOCK")" || stop "Can't make the lock's folder $(dirname "$LOCK")."
take_lock() { LOCK_ERROR="$(mkdir "$LOCK" 2>&1)" && echo $$ >"$LOCK/pid"; }
if ! take_lock; then
    # mkdir failed for another reason (permissions, a missing drive): say
    # so instead of blaming another run.
    [ -d "$LOCK" ] || stop "Can't make the lock folder $LOCK: $LOCK_ERROR"
    OWNER="$(cat "$LOCK/pid" 2>/dev/null || true)"
    if [ -n "$OWNER" ] && kill -0 "$OWNER" 2>/dev/null &&
        [ -z "$(find "$LOCK" -maxdepth 0 -mmin +$((LOCK_HOURS * 60)))" ]; then
        stop "Another test build is running (process $OWNER, lock $LOCK)."
    fi
    say "   Clearing a lock left by a run that died (process ${OWNER:-unknown})"
    rm -rf "$LOCK"
    take_lock || stop "Can't take the lock $LOCK: $LOCK_ERROR"
fi
WIN_PID=""; LINUX_PID=""
cleanup() {
    [ -z "$WIN_PID" ] || kill "$WIN_PID" 2>/dev/null || true
    [ -z "$LINUX_PID" ] || kill "$LINUX_PID" 2>/dev/null || true
    # Only our own lock, never one a later run took after clearing ours.
    if [ "$(cat "$LOCK/pid" 2>/dev/null)" = $$ ]; then rm -rf "$LOCK"; fi
}
trap cleanup EXIT
trap 'exit 130' INT TERM

# ---- The build worktree, on the commit to build
if [ ! -f "$TREE/Cargo.toml" ]; then
    say
    say "== Making the build worktree $TREE (first run only)"
    # Seeds the worktree's build cache from the main checkout. It has to
    # start on a branch; the worktree then sits on the commit itself
    # ("detached"), and the branch is deleted again.
    (cd "$REPO" && scripts/new-worktree.sh test-build "$COMMIT")
    git -C "$TREE" checkout --quiet --detach
    git -C "$TREE" branch -q -d test-build 2>/dev/null || true
fi
git -C "$TREE" checkout --quiet --force --detach "$COMMIT"
# The Cycles interface version a header asks for, and the one a built
# library reports (0 when it can't be loaded).
header_abi() {
    sed -n 's/^#define OC_ABI_VERSION \([0-9]*\).*/\1/p' "$1/crates/operandi-cycles/cycles/operandi_cycles.h"
}
lib_abi() {
    DYLD_LIBRARY_PATH="$(dirname "$1")" python3 -c 'import ctypes,sys; print(ctypes.CDLL(sys.argv[1]).oc_abi_version())' "$1" 2>/dev/null || echo 0
}
WANT_ABI="$(header_abi "$TREE")"
# The Cycles and USD libraries are built once, in the main checkout. A
# commit whose Cycles interface differs from that build (a branch that
# bumped OC_ABI_VERSION, or a main checkout not rebuilt since a bump) gets
# its own Cycles build in the test-build checkout instead, so the app never
# ships a library it refuses to load.
for lib in cycles usd; do
    [ -d "$REPO/development/$lib/install" ] || continue
    if [ "$lib" = cycles ] && [ "$WANT_ABI" != "$(lib_abi "$REPO/development/cycles/install/lib/liboperandi_cycles.dylib")" ]; then
        [ -L "$TREE/development/cycles" ] && rm "$TREE/development/cycles"
        if [ "$WANT_ABI" != "$(lib_abi "$TREE/development/cycles/install/lib/liboperandi_cycles.dylib")" ]; then
            say "== Building Cycles for interface v$WANT_ABI (the main checkout's is different; log: $OUT/cycles.log)"
            mkdir -p "$OUT"
            (cd "$TREE" && scripts/build-cycles.sh) > "$OUT/cycles.log" 2>&1 || { tail -20 "$OUT/cycles.log" >&2; stop "The Cycles build failed (log: $OUT/cycles.log)."; }
        fi
        continue
    fi
    [ -L "$TREE/development/$lib" ] && continue
    mkdir -p "$TREE/development"
    rm -rf "$TREE/development/$lib"
    ln -s "$REPO/development/$lib" "$TREE/development/$lib"
done

say
say "Plan: test build of $BRANCH at $SHORT ($SUBJECT)"
rm -rf "$OUT/upload" "$OUT/windows" "$OUT/linux"
mkdir -p "$OUT/upload"

# ---- Windows and Linux over ssh, in the background while the Mac builds
# start_remote <key> <ssh login> <checkout> <how to run bash there> <build
# command> <file to copy back> [WSL distro]: sends the commit with a git
# bundle, builds in that machine's checkout, and copies the result to
# $OUT/<key>/<file>, with a list of the files inside it for the check
# below. With a WSL distro, the files land in the Windows home folder and a
# small hop script moves them into the distro's home and back. Sets
# REMOTE_PID.
start_remote() {
    key=$1; login=$2; checkout=$3; runner=$4; build=$5; file=$6; wsl=${7:-}
    mkdir -p "$OUT/$key"
    # Send only what that checkout doesn't have yet when we can.
    there="$(remote_sh "$login" "$wsl" "cd $checkout && git rev-parse HEAD" 2>/dev/null | tr -d '\r' || true)"
    if [ -n "$there" ] && [ "$there" != "$COMMIT" ] && git -C "$TREE" merge-base --is-ancestor "$there" HEAD 2>/dev/null; then
        git -C "$TREE" bundle create "$OUT/$key/build.bundle" HEAD "^$there" 2>/dev/null
    else
        git -C "$TREE" bundle create "$OUT/$key/build.bundle" HEAD 2>/dev/null
    fi
    # Windows' cmd mangles inline bash, so the steps go over as a file.
    cat > "$OUT/$key/operandi-test-build-$key.sh" <<EOF
#!/bin/bash
set -eu
rm -f ~/operandi-test-build-$key.out ~/operandi-test-build-$key.list
# Visual Studio's CMake and Python aren't on Windows' ssh PATH by default.
export PATH="/c/Program Files/Python312:\$HOME/.cargo/bin:\$PATH"
cd ~/$checkout
git fetch -q ~/operandi-test-build-$key.bundle HEAD
git checkout -q --force --detach $COMMIT
rm -f ~/operandi-test-build-$key.bundle
OUT=~/operandi-test-build-$key-out
rm -rf "\$OUT" && mkdir -p "\$OUT"
OPERANDI_DEFAULT_UPDATE_CHANNEL=test OPERANDI_RELEASE_OUTPUT="\$OUT" $build
# A fixed name to copy back: scp from Windows doesn't expand wildcards.
F="\$(ls "\$OUT"/*.zip "\$OUT"/*.AppImage 2>/dev/null | head -1)"
case "\$F" in
    # Windows' own tar reads zips; Git Bash's has no unzip.
    *.zip) if command -v unzip >/dev/null; then unzip -Z1 "\$F"; else /c/Windows/System32/tar.exe -tf "\$F"; fi > ~/operandi-test-build-$key.list ;;
    *.AppImage) (cd "\$OUT" && chmod +x "\$F" && "\$F" --appimage-extract >/dev/null && find squashfs-root) > ~/operandi-test-build-$key.list ;;
esac
mv "\$F" ~/operandi-test-build-$key.out
rm -rf "\$OUT"
EOF
    if [ -n "$wsl" ]; then
        # wsl starts in the Windows home folder (/mnt/c/Users/<you>), where
        # scp put the files; the build runs from the distro's own home, on
        # its own disk, which is far faster than /mnt/c.
        cat > "$OUT/$key/operandi-wsl-hop.sh" <<'EOF'
#!/bin/bash
set -eu
WIN="$PWD"
NAME="${1%.sh}"
mv "$WIN/$NAME.bundle" ~/
bash -l "$WIN/$1"
cp ~/"$NAME.out" ~/"$NAME.list" "$WIN/"
EOF
        runner="wsl -d $wsl -- bash -l operandi-wsl-hop.sh"
    fi
    (
        set -e
        scp -q "$OUT/$key/build.bundle" "$login:operandi-test-build-$key.bundle"
        scp -q "$OUT/$key/operandi-test-build-$key.sh" "$login:operandi-test-build-$key.sh"
        [ -z "$wsl" ] || scp -q "$OUT/$key/operandi-wsl-hop.sh" "$login:operandi-wsl-hop.sh"
        ssh "$login" "$runner operandi-test-build-$key.sh"
        scp -q "$login:operandi-test-build-$key.list" "$OUT/$key/contents.list"
        scp -q "$login:operandi-test-build-$key.out" "$OUT/$key/$file"
    ) > "$OUT/$key.log" 2>&1 &
    REMOTE_PID=$!
}
# start_github_linux: runs the "Linux build" workflow on GitHub's machine for
# $COMMIT and fetches its AppImage and file list into $OUT/linux, like
# start_remote does. Sets REMOTE_PID.
start_github_linux() {
    mkdir -p "$OUT/linux"
    request="$(date +%Y%m%d%H%M%S)-$$"
    (
        set -e
        gh workflow run "$LINUX_WORKFLOW" --ref main -f ref="$COMMIT" -f channel=test -f request_id="$request"
        run_id=""
        tries=0
        while [ -z "$run_id" ]; do
            tries=$((tries + 1))
            [ "$tries" -le 30 ] || { echo "GitHub never showed the run for request $request"; exit 1; }
            sleep 10
            run_id="$(gh run list --workflow "$LINUX_WORKFLOW" --limit 20 --json databaseId,displayTitle \
                --jq ".[] | select(.displayTitle | contains(\"$request\")) | .databaseId" | head -1)"
        done
        echo "run: $(gh run view "$run_id" --json url -q .url)"
        if ! gh run watch "$run_id" --exit-status --interval 60; then
            gh run view "$run_id" --log-failed | tail -60 || true
            exit 1
        fi
        rm -rf "$OUT/linux/dl"
        gh run download "$run_id" -n linux -D "$OUT/linux/dl"
        gh run download "$run_id" -n linux-contents -D "$OUT/linux/dl"
        mv "$OUT/linux/dl/contents.list" "$OUT/linux/contents.list"
        f="$(find "$OUT/linux/dl" -name '*.AppImage' | head -1)"
        [ -n "$f" ] || { echo "The run left no AppImage"; exit 1; }
        mv "$f" "$OUT/linux/$LINUX_FILE"
        rm -rf "$OUT/linux/dl"
    ) > "$OUT/linux.log" 2>&1 &
    REMOTE_PID=$!
}
# finish_remote <key> <name> <pid> <file>: waits, checks, moves it to upload/.
finish_remote() {
    say
    say "== Waiting for the $2 build"
    if ! wait "$3"; then
        tail -30 "$OUT/$1.log" >&2
        stop "The $2 build failed (above; whole log: $OUT/$1.log)."
    fi
    [ -s "$OUT/$1/$4" ] || stop "The $2 build finished but nothing came back (log: $OUT/$1.log)."
    [ -s "$OUT/$1/contents.list" ] || stop "The $2 build came back without its list of files (log: $OUT/$1.log)."
    bad="$(grep -iE "$FORBIDDEN" "$OUT/$1/contents.list" || true)"
    [ -z "$bad" ] || { say "$bad" >&2; stop "The $2 build has files that must not be shared (above)."; }
    mv "$OUT/$1/$4" "$OUT/upload/"
    say "   $(du -h "$OUT/upload/$4" | cut -f1) $4"
}
if [ "$WANT_WINDOWS" = 1 ]; then
    say
    say "== Starting the Windows build on $WIN_SSH (log: $OUT/windows.log)"
    start_remote windows "$WIN_SSH" "$WIN_REPO" '"C:\Program Files\Git\bin\bash.exe" -l' scripts/build-release.sh "$WIN_FILE"
    WIN_PID=$REMOTE_PID
fi
if [ "$LINUX_ON_GITHUB" = 1 ]; then
    say
    say "== Starting the Linux build on GitHub's machine (log: $OUT/linux.log)"
    start_github_linux
    LINUX_PID=$REMOTE_PID
elif [ "$WANT_LINUX" = 1 ]; then
    say
    say "== Starting the Linux build on $LINUX_SSH${LINUX_WSL:+ (WSL $LINUX_WSL)} (log: $OUT/linux.log)"
    # In an older-Linux container, so the AppImage runs on most distros.
    start_remote linux "$LINUX_SSH" "$LINUX_REPO" 'bash -l' scripts/build-release-container.sh "$LINUX_FILE" "$LINUX_WSL"
    LINUX_PID=$REMOTE_PID
fi

# ---- macOS
if [ "$WANT_MAC" = 1 ]; then
    say
    say "== macOS (scripts/bundle-dev.sh with Cycles; log: $OUT/mac.log)"
    if ! (cd "$TREE" &&
        OPERANDI_CYCLES=1 OPERANDI_PHYSICS=1 OPERANDI_DEV_NAME="Operandi Test Build" \
            OPERANDI_DEFAULT_UPDATE_CHANNEL=test OPERANDI_REMAP_PATHS=1 sh scripts/bundle-dev.sh
    ) > "$OUT/mac.log" 2>&1; then
        tail -30 "$OUT/mac.log" >&2
        stop "The Mac build failed (above; whole log: $OUT/mac.log). If it's about Cycles or USD, rebuild them in the main checkout (scripts/build-cycles.sh, scripts/build-usd.sh) and run this again."
    fi
    APP="$(tail -1 "$OUT/mac.log")"
    case "$APP" in *.app) [ -d "$APP" ] ;; *) false ;; esac || stop "The Mac build finished but left no app (log: $OUT/mac.log)."
    # The bundled Cycles library must be the interface this commit expects.
    BUNDLED="$(find "$APP" -name liboperandi_cycles.dylib | head -1)"
    [ -n "$BUNDLED" ] || stop "The Mac app has no Cycles library (log: $OUT/mac.log)."
    GOT_ABI="$(lib_abi "$BUNDLED")"
    [ "$GOT_ABI" = "$WANT_ABI" ] || stop "The Mac app bundles Cycles interface v$GOT_ABI but this commit needs v$WANT_ABI."
    say "   Cycles interface v$GOT_ABI (matches)"
    BAD="$(find "$APP" | grep -iE "$FORBIDDEN" || true)"
    [ -z "$BAD" ] || { say "$BAD" >&2; stop "The Mac app has files that must not be shared (above)."; }
    ditto -c -k --sequesterRsrc --keepParent "$APP" "$OUT/upload/$MAC_FILE"
    MAC_BUILT="$(date +%s)"
    say "   $(du -h "$OUT/upload/$MAC_FILE" | cut -f1) $MAC_FILE"
fi

# ---- Wait for Windows and Linux
if [ -n "$WIN_PID" ]; then
    pid=$WIN_PID; WIN_PID=""
    finish_remote windows Windows "$pid" "$WIN_FILE"
    WIN_BUILT="$(date +%s)"
fi
if [ -n "$LINUX_PID" ]; then
    pid=$LINUX_PID; LINUX_PID=""
    finish_remote linux Linux "$pid" "$LINUX_FILE"
    LINUX_BUILT="$(date +%s)"
fi
# What was built, for --publish and the nightly's "what to check" list.
{
    printf "COMMIT='%s'\n" "$COMMIT"
    printf "BRANCH='%s'\n" "$(printf '%s' "$BRANCH" | tr -d "'")"
    printf "MAC_BUILT='%s'\n" "${MAC_BUILT:-}"
    printf "WIN_BUILT='%s'\n" "${WIN_BUILT:-}"
    printf "LINUX_BUILT='%s'\n" "${LINUX_BUILT:-}"
} >"$OUT/build-info.env"
say
say "Built $SHORT; nothing was published. Files: $OUT/upload"
say "Once it has been checked and approved: scripts/test-build.sh --publish \"$OUT\""
