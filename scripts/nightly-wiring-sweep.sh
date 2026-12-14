#!/bin/sh
# The nightly wiring sweep (Jason, 2026-12-04): presses every control and
# tries every Tool Properties setting, headless (wiring_sweep_tests.rs);
# then scrubs, types into and undoes every number field (field_sweep_tests.rs,
# Jason 2026-12-14); then compares with the night before. Report only: it never fails the
# nightly. scripts/nightly.sh runs it last, in its own worktree; it can also
# be run by hand from any checkout:
#
#   scripts/nightly-wiring-sweep.sh
#
# Results go to ~/Developer/Operandi-Test-Results/:
#
#   latest-wiring-sweep.md          tonight vs the run before: new dead or
#                                   crashing controls and settings, what got
#                                   fixed, totals
#   wiring-sweep/<date>/            the sweep's own output (controls.md,
#                                   tool-properties.md, JSON, pictures/)
#                                   and one log per step
#
# Something new broke: a macOS notification says so. Nothing new: silence.
# Pictures (about 25 MB a night) are kept for the last 7 runs only.
set -u
PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin"
export PATH
CARGO_BIN="${CARGO_BIN:-cargo}"
cd "$(dirname "$0")/.."

OUT="${OPERANDI_NIGHTLY_OUT:-$HOME/Developer/Operandi-Test-Results}"
BASE="$OUT/wiring-sweep"
STAMP=$(date +%Y-%m-%d)
DIR="$BASE/$STAMP"
LATEST="$OUT/latest-wiring-sweep.md"
# How many nights of pictures to keep.
KEEP_PICTURES=7
mkdir -p "$DIR"

# The sweep writes here; the app's frames need a deep stack.
OPERANDI_WIRING_OUT="$DIR"
RUST_MIN_STACK=268435456
export OPERANDI_WIRING_OUT RUST_MIN_STACK

note() { # title, message: a macOS notification (best effort)
    command -v osascript >/dev/null 2>&1 || return 0
    osascript -e "display notification \"$2\" with title \"$1\"" >/dev/null 2>&1 || true
}

# Python for the comparison: the system's, else the pinned one nightly.sh
# fetches.
PY=$(command -v python3 || true)
[ -n "$PY" ] || PY=development/python/python/bin/python3

# The pictures read controls.json, so the steps run one after another.
STEPS_FAILED=""
for step in wiring_sweep_controls wiring_sweep_tool_properties wiring_sweep_pictures field_sweep; do
    if ! "$CARGO_BIN" test --locked -p operandi-app "$step" -- --ignored --nocapture \
        >"$DIR/$step.log" 2>&1; then
        STEPS_FAILED="$STEPS_FAILED $step"
    fi
done

# The run before tonight's that has results.
PREVIOUS=""
for d in $(ls -1d "$BASE"/*/ 2>/dev/null | sort); do
    d=${d%/}
    [ "$d" = "$DIR" ] && continue
    [ -f "$d/controls.json" ] && PREVIOUS=$d
done

"$PY" scripts/wiring-sweep-diff.py "$DIR" $PREVIOUS >"$DIR/REPORT.md"
CODE=$?
if [ -n "$STEPS_FAILED" ]; then
    {
        echo
        echo "**Steps that failed to run:**$STEPS_FAILED (logs in \`$DIR\`)."
    } >>"$DIR/REPORT.md"
fi
cp "$DIR/REPORT.md" "$LATEST"

if [ "$CODE" = 3 ]; then
    note "Operandi wiring sweep" "Something new broke. See latest-wiring-sweep.md."
elif [ "$CODE" != 0 ] || [ -n "$STEPS_FAILED" ]; then
    note "Operandi wiring sweep" "The sweep didn't finish. See latest-wiring-sweep.md."
fi

# Keep pictures for the newest nights only.
ls -1d "$BASE"/*/pictures 2>/dev/null | sort -r | awk -v keep="$KEEP_PICTURES" 'NR > keep' |
    while read -r old; do rm -rf "$old"; done
exit 0
