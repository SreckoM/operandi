#!/usr/bin/env python3
"""Compares two wiring sweep runs and writes a short morning report.

    python3 scripts/wiring-sweep-diff.py <tonight's folder> [<previous folder>]

Each folder is what the wiring sweep tests write (wiring_sweep_tests.rs):
controls.json, tool-properties.json, field-sweep.json (field_sweep_tests.rs)
and, when the pictures ran, pictures.json. The report (Markdown) goes to stdout. Exit code 0 means
nothing new broke, 3 means a control or tool setting newly crashes or
newly does nothing, 2 means tonight's results are missing.

scripts/nightly-wiring-sweep.sh runs it every night. `--self-test` checks
the comparison on made-up runs.
"""

import json
import os
import sys

# Control verdicts (wiring_sweep_tests.rs `Verdict`) that mean "broken":
# a new one of these is worth a notification.
BROKEN = ("Crash", "Dead", "Unknown")
# Verdicts worth a look but not a notification: the control works, but
# its look or its undo step disagrees with what it does.
ODD = ("EnabledButRefuses", "GreyedButWorks", "EmptyUndo", "ToggleUnlit")
# Tool Properties results ("crash: ...", "no effect: said ...") that mean
# "broken", by the word before the first colon.
TOOL_BROKEN = ("crash", "no effect")

EXIT_NEW = 3
EXIT_MISSING = 2


def load(folder, name):
    path = os.path.join(folder, name)
    if not os.path.isfile(path):
        return None
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def controls(folder):
    """{line: verdict}"""
    data = load(folder, "controls.json")
    if data is None:
        return None
    return {r["line"]: r["verdict"] for r in data}


def tool_kind(result):
    return result.split(":")[0].strip()


def tool_settings(folder):
    """{"tool / setting (key)": result}"""
    data = load(folder, "tool-properties.json")
    if data is None:
        return None
    return {f"{r['tool']} / {r['label']} (`{r['key']}`)": r["result"] for r in data}


def field_results(folder):
    """{"panel / field (key)": "ok" or its problems} from the field sweep."""
    data = load(folder, "field-sweep.json")
    if data is None:
        return None
    out = {}
    for r in data:
        key = f" (`{r['key']}`)" if r.get("key") else ""
        name = f"{r['opener'] or 'no tool'} / {r['label'] or '(no label)'}{key}"
        out[name] = "; ".join(r["problems"]) or "ok"
    return out


def compare_fields(now, before):
    """Returns (broken, fixed) lists of (name, before, now) for fields."""
    broken, fixed = [], []
    for name, result in sorted(now.items()):
        was = before.get(name, "(new field)")
        if (result == "ok") == (was == "ok"):
            continue
        if result != "ok":
            broken.append((name, was, result))
        elif was != "(new field)":
            fixed.append((name, was, result))
    return broken, fixed


def pictures(folder):
    """{line: picture file}"""
    data = load(folder, "pictures.json") or []
    return {p["line"]: os.path.join("pictures", p["file"]) for p in data}


def compare(now, before):
    """Returns (broken, odd, fixed) lists of (name, before, now) for controls."""
    broken, odd, fixed = [], [], []
    for line, verdict in sorted(now.items()):
        was = before.get(line, "(new control)")
        if verdict == was:
            continue
        if verdict in BROKEN:
            broken.append((line, was, verdict))
        elif verdict in ODD:
            odd.append((line, was, verdict))
        elif was in BROKEN or was in ODD:
            fixed.append((line, was, verdict))
    return broken, odd, fixed


def compare_tools(now, before):
    """Returns (broken, fixed) lists of (name, before, now) for settings."""
    broken, fixed = [], []
    for name, result in sorted(now.items()):
        was = before.get(name, "(new setting)")
        if tool_kind(result) == tool_kind(was):
            continue
        if tool_kind(result) in TOOL_BROKEN:
            broken.append((name, was, result))
        elif tool_kind(was) in TOOL_BROKEN:
            fixed.append((name, was, result))
    return broken, fixed


def counts(table, kind=lambda v: v):
    out = {}
    for v in table.values():
        out[kind(v)] = out.get(kind(v), 0) + 1
    return out


def report(tonight, previous):
    """(markdown, exit code)"""
    now_c = controls(tonight)
    now_t = tool_settings(tonight)
    now_f = field_results(tonight)
    title = os.path.basename(os.path.normpath(tonight))
    if now_c is None and now_t is None:
        return (f"# Wiring sweep {title}: didn't run\n\nNo results in `{tonight}`; "
                "see the logs there.\n", EXIT_MISSING)
    first = previous is None
    # A half the previous run lacks (a step that didn't run) isn't compared:
    # everything in it would look new.
    before_c = controls(previous) if previous else None
    before_t = tool_settings(previous) if previous else None
    before_f = field_results(previous) if previous else None
    now_c = now_c or {}
    now_t = now_t or {}
    shots = pictures(tonight)

    broken, odd, fixed, t_broken, t_fixed = [], [], [], [], []
    if before_c is not None:
        broken, odd, fixed = compare(now_c, before_c)
    if before_t is not None:
        t_broken, t_fixed = compare_tools(now_t, before_t)
    f_broken, f_fixed = [], []
    if now_f is not None and before_f is not None:
        f_broken, f_fixed = compare_fields(now_f, before_f)
    before_c = before_c or {}
    before_t = before_t or {}
    new = len(broken) + len(t_broken) + len(f_broken)

    md = []
    if first:
        md.append(f"# Wiring sweep {title}: first run, nothing to compare with")
    elif new:
        md.append(f"# Wiring sweep {title}: {new} new problem(s)")
    else:
        md.append(f"# Wiring sweep {title}: nothing new broke")
    md.append("")
    against = os.path.basename(os.path.normpath(previous)) if previous else "nothing"
    md.append(f"Compared with {against}. Full lists: `controls.md` and "
              f"`tool-properties.md` and `field-sweep.md` in `{tonight}`.")
    md.append("")

    def section(heading, rows, with_pictures=False):
        if not rows:
            return
        md.append(f"## {heading}")
        md.append("")
        for name, was, is_now in rows:
            pic = f" (picture: `{shots[name]}`)" if with_pictures and name in shots else ""
            md.append(f"- `{name}`: {was} -> **{is_now}**{pic}")
        md.append("")

    section("New: controls that crash or do nothing", broken, True)
    section("New: tool settings that crash or change nothing", t_broken)
    section("New: number fields that don't scrub, type or undo", f_broken)
    section("New, worth a look (control works, but its look or undo disagrees)", odd, True)
    section("Fixed since last time", fixed + t_fixed + f_fixed)

    md.append("## Totals")
    md.append("")
    md.append("| Controls | Last time | Tonight |")
    md.append("|---|---|---|")
    c_now, c_before = counts(now_c), counts(before_c)
    for v in sorted(set(c_now) | set(c_before)):
        md.append(f"| {v} | {c_before.get(v, '-')} | {c_now.get(v, 0)} |")
    md.append("")
    md.append("| Tool settings | Last time | Tonight |")
    md.append("|---|---|---|")
    t_now, t_before = counts(now_t, tool_kind), counts(before_t, tool_kind)
    for v in sorted(set(t_now) | set(t_before)):
        md.append(f"| {v} | {t_before.get(v, '-')} | {t_now.get(v, 0)} |")
    md.append("")
    if now_f is not None:
        f_bad = sum(1 for v in now_f.values() if v != "ok")
        was = (f"{sum(1 for v in before_f.values() if v != 'ok')}"
               if before_f is not None else "-")
        md.append("| Number fields | Last time | Tonight |")
        md.append("|---|---|---|")
        md.append(f"| swept | {len(before_f) if before_f is not None else '-'} | {len(now_f)} |")
        md.append(f"| with problems | {was} | {f_bad} |")
        md.append("")
    return "\n".join(md), (EXIT_NEW if new else 0)


def self_test():
    import tempfile

    def write(folder, ctl, tools):
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, "controls.json"), "w") as f:
            json.dump([{"line": k, "verdict": v} for k, v in ctl.items()], f)
        with open(os.path.join(folder, "tool-properties.json"), "w") as f:
            json.dump([{"tool": t, "label": l, "key": l.lower(), "result": r}
                       for (t, l), r in tools.items()], f)

    with tempfile.TemporaryDirectory() as tmp:
        a, b = os.path.join(tmp, "2026-12-01"), os.path.join(tmp, "2026-12-02")
        write(a, {"x": "Works", "y": "Dead", "z": "Works", "w": "Works"},
              {("bevel", "Round"): "works", ("bevel", "Shift"): "no effect"})
        write(b, {"x": "Crash", "y": "Works", "z": "GreyedButWorks", "w": "Works",
                  "v": "Dead"},
              {("bevel", "Round"): "no effect: said \"x\"", ("bevel", "Shift"): "works"})
        md, code = report(b, a)
        assert code == EXIT_NEW, code
        assert "3 new problem(s)" in md, md
        assert "`x`: Works -> **Crash**" in md, md
        assert "`v`: (new control) -> **Dead**" in md, md
        assert "`z`: Works -> **GreyedButWorks**" in md, md
        assert "`y`: Dead -> **Works**" in md, md
        assert "bevel / Shift" in md.split("Fixed since")[1], md
        md, code = report(b, b)
        assert code == 0 and "nothing new broke" in md, md
        def fields(folder, rows):
            with open(os.path.join(folder, "field-sweep.json"), "w") as f:
                json.dump([{"opener": o, "label": l, "key": None, "problems": p}
                           for (o, l), p in rows.items()], f)
        fields(a, {("tool.set bevel", "Round"): [], ("tool.set x", "Seed"): ["scrub: nothing"]})
        fields(b, {("tool.set bevel", "Round"): ["scrub: nothing"], ("tool.set x", "Seed"): []})
        md, code = report(b, a)
        assert "4 new problem(s)" in md, md
        assert "`tool.set bevel / Round`: ok -> **scrub: nothing**" in md, md
        assert "tool.set x / Seed" in md.split("Fixed since")[1], md
        os.remove(os.path.join(a, "field-sweep.json"))
        os.remove(os.path.join(b, "field-sweep.json"))
        md, code = report(b, None)
        assert code == 0 and "first run" in md, md
        os.remove(os.path.join(a, "tool-properties.json"))
        md, code = report(b, a)
        assert code == EXIT_NEW and "2 new problem(s)" in md, md
        md, code = report(os.path.join(tmp, "missing"), a)
        assert code == EXIT_MISSING, code
    print("wiring-sweep-diff self-test: ok")


def main(argv):
    if argv[1:] == ["--self-test"]:
        self_test()
        return 0
    if len(argv) not in (2, 3):
        print(__doc__, file=sys.stderr)
        return 1
    md, code = report(argv[1], argv[2] if len(argv) == 3 else None)
    print(md)
    return code


if __name__ == "__main__":
    sys.exit(main(sys.argv))
