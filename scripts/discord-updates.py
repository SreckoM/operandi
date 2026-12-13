#!/usr/bin/env python3
"""Posts what just landed on main, and what the new test build has, to Discord.

    scripts/discord-updates.py push BEFORE AFTER         after a push to main
    scripts/discord-updates.py test-build OLD NEW        after a new test build
    scripts/discord-updates.py test-build-event          the same, reading the
                                                          commits from the release event
    ... --dry-run                                         print, don't post

.github/workflows/discord-updates.yml runs it. Both modes list the pull
requests whose work arrived between two commits, one line each, in the
same words as operandi3d.org/whats-new/, followed by the issues they close.
A merge train is one push, so it is one post, not one per pull request.

  push        "Just landed on main": changes testers can't run yet.
  test-build  "Now in the test build": what changed since the previous
              test build, with a link to download it.

Wording, in order of preference (the same rules as the website's
scripts/whats-new/make_whats_new.py; keep the two in step):

  1. the website's scripts/whats-new/wording.json ({"177": "Better wording"}
     or {"242": "skip"}). The website repo is private, so this needs
     WEBSITE_DEPLOY_TOKEN; without it this step is skipped.
  2. a "What's new: ..." line in the pull request description
     ("What's new: skip" leaves it off).
  3. the title, minus "(#220)"-style references.

Only features and bug fixes are posted: a pull request that changes no
shipped file (program or assets under crates/ or kits/, tests excluded) is
left off, so docs, CI, agent files (AGENTS.md, .claude/), scripts and
dependency-lock bumps never appear. Titles of tidying work are left off too,
and so is any line naming another 3D application (the list in scripts/guide-name-check.sh).
If nothing is left, nothing is posted. Closed issues are read from
"Fixes #12" / "Closes #12" / "Resolves #12" in the description.

Reads DISCORD_WEBHOOK_URL, GITHUB_TOKEN, and optionally WEBSITE_DEPLOY_TOKEN
and RELEASE_URL. Standard library only.

Other servers (for example a partner community's channel) can get the
"New test build" post, and only that post, through
DISCORD_TESTBUILD_WEBHOOKS: one or more webhook URLs separated by spaces,
commas or new lines. "push" mode never reads it. When it's unset nothing
extra happens; when one of those servers refuses the post, the run warns
and carries on, so our own channel is never held up by theirs.
"""
import importlib.util
import json
import os
import re
import sys
import time
import urllib.error
import urllib.request

REPO = os.environ.get("GITHUB_REPOSITORY", "operandi3d/operandi")
API = "https://api.github.com"
HERE = os.path.dirname(os.path.abspath(__file__))
COMMITS_MAX = 250  # the compare API's limit; a longer push lists what it can
COLOUR_MAIN = 0x8A8F98
COLOUR_BUILD = 0xF2A93B

# Reuse the changelog poster's splitting and posting (rate limits, mentions off).
_spec = importlib.util.spec_from_file_location(
    "discord_changelog", os.path.join(HERE, "discord-changelog.py"))
changelog = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(changelog)

# Titles of work users never see. Starts from the website's What's new list.
INTERNAL = re.compile(
    r"^(docs?|ci|chore|tests?|build|refactor|style|lint)\b\s*[:(]"
    r"|^(untangle|split\b|bump\b|update dependenc(?:y|ies)|code style|wiring sweep|merge[- ]train|"
    r"release builds|kit reach|fix flaky|fix dev builds?)\b",
    re.I)
# Only features and bug fixes are posted (the maintainer, 2026-12-10: "people
# don't care about" agent files, docs, workflow and the like). A pull request
# is left off unless it changes something the app ships: program or asset
# files under a crate or a bundled kit, minus tests. This is checked on the
# files, so it holds whatever the title or wording says.
SHIPPED_PATHS = re.compile(r"^(crates/[^/]+/(src|assets)/|kits/)")
TEST_PATHS = re.compile(r"(^|/)tests?/|_tests?\.rs$")
FILES_PER_PAGE = 100  # the pull request files API's page size
REF_PAREN = re.compile(r"\s*\((?=[^)]*(#\d|UIC-\d))[^)]*\)")
BODY_LINE = re.compile(r"^\s*(?:\*\*)?what'?s new:?(?:\*\*)?:?\s*(.+?)\s*$", re.I | re.M)
CLOSES = re.compile(r"\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?)\s*:?\s+#(\d+)", re.I)


def names_pattern():
    """The clean-room name list, read from scripts/guide-name-check.sh."""
    with open(os.path.join(HERE, "guide-name-check.sh"), encoding="utf-8") as f:
        m = re.search(r"^NAMES='([^']+)'", f.read(), re.M)
    if not m:
        sys.exit("Couldn't read NAMES from scripts/guide-name-check.sh. Nothing was posted.")
    return re.compile(r"(^|[^0-9A-Za-z_])(" + m.group(1) + r")([^0-9A-Za-z_]|$)", re.I)


def get(path, token=None):
    req = urllib.request.Request(API + path, headers={
        "Accept": "application/vnd.github+json",
        "User-Agent": "operandi-discord-updates",
    })
    token = token or os.environ.get("GITHUB_TOKEN")
    if token:
        req.add_header("Authorization", "Bearer " + token)
    with urllib.request.urlopen(req, timeout=30) as r:
        return json.load(r)


def overrides():
    token = os.environ.get("WEBSITE_DEPLOY_TOKEN")
    if not token:
        return {}
    try:
        meta = get("/repos/operandi3d/website/contents/scripts/whats-new/wording.json", token)
        import base64
        data = json.loads(base64.b64decode(meta["content"]))
    except (urllib.error.URLError, ValueError, KeyError) as e:
        print(f"discord-updates: no website wording ({e}); using titles", file=sys.stderr)
        return {}
    return {k: v for k, v in data.items() if not k.startswith("_")}


def landed_prs(old, new):
    """Pull requests whose work arrived between two commits, oldest first."""
    try:
        cmp = get(f"/repos/{REPO}/compare/{old}...{new}?per_page=100")
    except urllib.error.HTTPError as e:
        # A force push or a deleted base: say nothing rather than guess.
        print(f"discord-updates: can't compare {old[:8]}...{new[:8]} ({e.code})", file=sys.stderr)
        return []
    commits = cmp.get("commits", [])[-COMMITS_MAX:]
    shas = {c["sha"] for c in commits}
    found = {}
    for c in commits:
        for pr in get(f"/repos/{REPO}/commits/{c['sha']}/pulls"):
            # A stacked pull request shares commits with the one below it;
            # it has landed only when its own last commit (or its squash) has.
            if pr["number"] in found:
                continue
            if pr["head"]["sha"] in shas or pr.get("merge_commit_sha") in shas:
                found[pr["number"]] = pr
    return sorted(found.values(), key=lambda p: p["number"])


def changes_nothing_shipped(pr):
    """True when none of the pull request's files is something users get."""
    try:
        files = get(f"/repos/{REPO}/pulls/{pr['number']}/files?per_page={FILES_PER_PAGE}")
    except urllib.error.HTTPError as e:
        # Can't tell: fall back to the wording rules rather than hide a real change.
        print(f"discord-updates: can't list files of #{pr['number']} ({e.code})", file=sys.stderr)
        return False
    if len(files) >= FILES_PER_PAGE:
        return False  # a big change; the first page doesn't show all of it
    return not any(SHIPPED_PATHS.match(f["filename"]) and not TEST_PATHS.search(f["filename"])
                   for f in files)


def wording(pr, words, names):
    num = str(pr["number"])
    if changes_nothing_shipped(pr):
        print(f"discord-updates: left off #{num}, it changes nothing users get", file=sys.stderr)
        return None
    if num in words:
        text = words[num]
    else:
        m = BODY_LINE.search(pr.get("body") or "")
        text = m.group(1) if m else None
        if not text:
            title = pr["title"].strip()
            if INTERNAL.search(title):
                return None
            text = REF_PAREN.sub("", title).strip()
    if not text or text.lower() == "skip":
        return None
    if names.search(text):
        print(f"discord-updates: left off #{num}, it names another application", file=sys.stderr)
        return None
    return text[0].upper() + text[1:]


def lines(prs, words, names):
    out, issues = [], []
    for pr in prs:
        text = wording(pr, words, names)
        if not text:
            continue
        out.append(f"- {text} ([#{pr['number']}]({pr['html_url']}))")
        for n in CLOSES.findall(pr.get("body") or ""):
            if n not in issues and n != str(pr["number"]):
                issues.append(n)
    return out, issues


def messages(title, intro, colour, items, issues, url=None):
    text = "\n".join(items)
    if issues:
        refs = ", ".join(f"[#{n}](https://github.com/{REPO}/issues/{n})" for n in issues)
        text += f"\n\n**Fixes issues:** {refs}"
    parts = changelog.chunks(text)
    out = []
    for n, part in enumerate(parts):
        embed = {"description": part, "color": colour}
        if n == 0:
            embed["title"] = title
            if url:
                embed["url"] = url
        if len(parts) > 1:
            embed["footer"] = {"text": f"{n + 1}/{len(parts)}"}
        msg = {"embeds": [embed], "allowed_mentions": {"parse": []}}
        if n == 0 and intro:
            msg["content"] = intro
        out.append(msg)
    return out


def build_commit(body):
    """The commit a test build's notes say it came from (scripts/test-build.sh's
    hidden "operandi-build" line), preferring macOS like the website does."""
    m = re.search(r"operandi-build ([^>]*)-->", body or "")
    info = dict(kv.split("=", 1) for kv in m.group(1).split() if "=" in kv) if m else {}
    return info.get("mac") or info.get("windows") or info.get("linux") or ""


def event_commits():
    """Old and new test-build commits from an edited release's event: GitHub
    sends the notes from before the edit, and test-build.sh rewrites the notes
    on every upload. A brand-new release has no "before", so nothing is posted."""
    with open(os.environ["GITHUB_EVENT_PATH"], encoding="utf-8") as f:
        event = json.load(f)
    old = build_commit(event.get("changes", {}).get("body", {}).get("from"))
    new = build_commit(event.get("release", {}).get("body"))
    return old, new


def main(argv):
    args = [a for a in argv if not a.startswith("--")]
    dry = "--dry-run" in argv
    if args == ["test-build-event"]:
        args = ["test-build", *event_commits()]
    if len(args) != 3 or args[0] not in ("push", "test-build"):
        sys.exit(__doc__)
    mode, old, new = args
    if not old.strip("0") or not new or old == new:
        print("discord-updates: nothing new to compare; nothing posted")
        return
    prs = landed_prs(old, new)
    items, issues = lines(prs, overrides(), names_pattern())
    if not items:
        print(f"discord-updates: {len(prs)} pull request(s), none for testers; nothing posted")
        return
    count = f"{len(items)} change{'s' if len(items) != 1 else ''}"
    if mode == "push":
        msgs = messages(f"Just landed on main: {count}", None, COLOUR_MAIN, items, issues,
                        f"https://github.com/{REPO}/compare/{old[:12]}...{new[:12]}")
        msgs[-1]["embeds"][-1].setdefault("footer", {"text": ""})
        foot = msgs[-1]["embeds"][-1]["footer"]
        foot["text"] = (foot["text"] + "  " if foot["text"] else "") + "Not in a test build yet."
    else:
        url = os.environ.get("RELEASE_URL") or f"https://github.com/{REPO}/releases/tag/test-build"
        msgs = messages(f"New test build: {count}",
                        f"**A new test build is up.** Download it here: {url}",
                        COLOUR_BUILD, items, issues, url)
    if dry:
        print(json.dumps(msgs, indent=2, ensure_ascii=False))
        return
    webhook = os.environ.get("DISCORD_WEBHOOK_URL", "")
    if not webhook:
        sys.exit("DISCORD_WEBHOOK_URL isn't set. Nothing was posted.")
    send(webhook, msgs)
    print(f"Posted {len(items)} change(s) to Discord in {len(msgs)} message(s).")
    if mode == "test-build":
        extras = extra_webhooks()
        for n, extra in enumerate(extras, 1):
            try:
                send(extra, msgs)
            except SystemExit as e:  # changelog.post exits on a refusal
                # Never print the URL: it is a secret.
                print(f"::warning::Extra test-build webhook {n} of {len(extras)} failed: {e}")
            else:
                print(f"Posted the test build to extra webhook {n} of {len(extras)}.")


def send(webhook, msgs):
    for msg in msgs:
        changelog.post(webhook, msg)
        time.sleep(1)


def extra_webhooks():
    """Webhooks that get only the "New test build" post (other servers)."""
    raw = os.environ.get("DISCORD_TESTBUILD_WEBHOOKS", "")
    return [w for w in re.split(r"[\s,]+", raw) if w]


if __name__ == "__main__":
    main(sys.argv[1:])
