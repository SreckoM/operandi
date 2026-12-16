#!/usr/bin/env python3
"""Writes a test build's "what to check" list (Markdown, to stdout).

    scripts/test-build-checklist.py --since <public build commit> --until <built commit>
                                    [--cards <things-to-try.html>] [--repo <checkout>]

It lists the pull requests merged between the two commits (from the merge
commits' subjects: "Merge #123 ..." or "Merge pull request #123 ..."), with their titles from GitHub when the GitHub CLI
can tell, and the open hand checks from the "Things to try" cards: first
the cards for these pull requests, then the older ones still waiting.

The cards file is a saved copy of the Things to try page (its HTML), or
just the JSON inside it (<script id="checks">): {"items": [{"id", "area", "os", "title", "why",
"steps": [...], "see", "src": "#123, #124", "done": bool}, ...]}. A missing
file just leaves the cards out and says so.

scripts/nightly-test-build.sh writes it as CHECK.md next to each nightly
build (the maintainer, 2026-12-16: every test build is checked by hand
before it is published).
"""

import argparse
import json
import re
import subprocess
import sys

# Pull request numbers in merge commit subjects (merge trains and GitHub's
# own merges). Other subjects' "(#123)" are often issue numbers, so only
# merges count.
PR_MERGE = re.compile(r"^Merge (?:pull request )?#(\d+)\b")
# Older cards still waiting are listed by title only, newest first, up to this many.
OLDER_CARDS_SHOWN = 40


def git(repo, *args):
    return subprocess.run(
        ["git", "-C", repo, *args], check=True, capture_output=True, text=True
    ).stdout


def merged_prs(repo, since, until):
    """[(number, subject)] merged in since..until, oldest first, each once."""
    span = f"{since}..{until}" if since else f"-50 {until}"
    out = git(repo, "log", "--merges", "--reverse", "--format=%s", *span.split())
    seen, prs = set(), []
    for subject in out.splitlines():
        m = PR_MERGE.search(subject)
        if m and m.group(1) not in seen:
            seen.add(m.group(1))
            prs.append((int(m.group(1)), subject))
    return prs


def pr_title(number):
    """The pull request's title and link from GitHub, or None."""
    try:
        out = subprocess.run(
            ["gh", "pr", "view", str(number), "--json", "title,url"],
            check=True, capture_output=True, text=True, timeout=30,
        ).stdout
        data = json.loads(out)
        return data["title"], data["url"]
    except (OSError, subprocess.SubprocessError, ValueError, KeyError):
        return None


# The cards' JSON inside a saved copy of the Things to try page.
CARDS_IN_PAGE = re.compile(r'<script type="application/json" id="checks">\s*(\{.*?)</script>', re.S)


def load_cards(path):
    """Every card, from the page's HTML or from its JSON alone; None if unreadable."""
    try:
        with open(path, encoding="utf-8") as f:
            text = f.read()
        m = CARDS_IN_PAGE.search(text)
        return json.loads(m.group(1) if m else text).get("items", [])
    except (OSError, ValueError, AttributeError):
        return None


def card_prs(card):
    return {int(n) for n in re.findall(r"#(\d+)", card.get("src", ""))}


def write_card(out, card):
    os_name = card.get("os", "Any")
    where = "" if os_name == "Any" else f" ({os_name} only)"
    out.append(f"### {card.get('title', card.get('id', '?'))}{where}")
    out.append("")
    if card.get("why"):
        out.append(f"_{card['why']}_ ({card.get('src', '')})")
        out.append("")
    for i, step in enumerate(card.get("steps", []), 1):
        out.append(f"{i}. {step}")
    if card.get("see"):
        out.append("")
        out.append(f"**You should see:** {card['see']}")
    out.append("")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--repo", default=".")
    ap.add_argument("--since", default="", help="the public build's commit (empty: unknown)")
    ap.add_argument("--until", required=True, help="the commit that was built")
    ap.add_argument("--cards", default="")
    args = ap.parse_args()

    prs = merged_prs(args.repo, args.since, args.until)
    numbers = {n for n, _ in prs}
    all_cards = load_cards(args.cards) if args.cards else None
    cards = None if all_cards is None else [c for c in all_cards if not c.get("done")]

    out = ["## What to check", ""]
    if args.since:
        out.append(f"Changes since the public test build (`{args.since[:9]}`) up to `{args.until[:9]}`.")
    else:
        out.append(f"The public test build's commit is unknown, so this lists the last 50 merges up to `{args.until[:9]}`.")
    out.append("")

    if cards is None:
        out.append(f"_No Things to try cards: couldn't read `{args.cards}`._")
        out.append("")
    else:
        new = [c for c in cards if card_prs(c) & numbers]
        older = [c for c in cards if not card_prs(c) & numbers]
        out.append(f"### Hand checks for this build ({len(new)})")
        out.append("")
        if not new:
            out.append("None of the open cards is for these pull requests.")
            out.append("")
        for card in new:
            write_card(out, card)
        if older:
            out.append(f"### Older checks still open ({len(older)})")
            out.append("")
            older.sort(key=lambda c: c.get("added", ""), reverse=True)
            for card in older[:OLDER_CARDS_SHOWN]:
                out.append(f"- {card.get('title', card.get('id'))} ({card.get('src', '')})")
            if len(older) > OLDER_CARDS_SHOWN:
                out.append(f"- ...and {len(older) - OLDER_CARDS_SHOWN} more on the Things to try page")
            out.append("")

    out.append(f"## Pull requests in this build ({len(prs)})")
    out.append("")
    carded = set().union(*(card_prs(c) for c in all_cards)) if all_cards else set()
    for number, subject in prs:
        found = pr_title(number)
        title, link = found if found else (subject, "")
        mark = "" if number in carded or cards is None else " (no hand-check card)"
        text = f"[#{number}]({link})" if link else f"#{number}"
        out.append(f"- {text} {title}{mark}")
    if not prs:
        out.append("None found.")
    out.append("")
    sys.stdout.write("\n".join(out))


if __name__ == "__main__":
    main()
