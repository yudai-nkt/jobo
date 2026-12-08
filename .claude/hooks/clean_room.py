#!/usr/bin/env python3
"""PreToolUse hook: keeps the source code of copyleft keyboard firmware out
of this session (CLAUDE.md, "Clean room").

Reads the hook event on stdin. Exits 2, with the reason on stderr, when a
tool call would fetch or read such source; exits 0 otherwise. The blocked
names and the documentation hosts that stay readable are listed in
clean-room.toml next to this file.

It checks the words of a call that can name a location: a URL, a path, an
`owner/repo`, or a repository name such as `qmk_firmware`. A name in
prose, such as `QMK` in a commit message, is not a location.
"""

import json
import shlex
import sys
import tomllib
from pathlib import Path
from urllib.parse import urlsplit

CONFIG = Path(__file__).with_name("clean-room.toml")

# Which fields of each tool's input name a location.
FIELDS = {
    "WebFetch": ["url"],
    "Read": ["file_path"],
    "Grep": ["path", "glob"],
    "Glob": ["path", "pattern"],
}


def load_config() -> tuple[list[str], list[str]]:
    with CONFIG.open("rb") as f:
        config = tomllib.load(f)
    blocked = [n.lower() for n in config["blocked"]]
    hosts = [h.lower() for h in config["documentation_hosts"]]
    return blocked, hosts


def on_documentation_host(word: str, hosts: list[str]) -> bool:
    url = word if "://" in word else "https://" + word
    host = (urlsplit(url).hostname or "").lower()
    return any(host == h or host.endswith("." + h) for h in hosts)


def offending_word(word: str, blocked: list[str], hosts: list[str]) -> bool:
    """Whether one word names a location of blocked source."""
    # Quotes, brackets and sentence punctuation around a word are not part
    # of the location it names.
    w = word.strip("'\"`()[]{}<>,;").rstrip(".:!?").lower()
    if not any(name in w for name in blocked):
        return False
    if "://" in w or w.startswith(("github.com", "raw.githubusercontent.com", "gitlab.com")):
        return not on_documentation_host(w, hosts)
    if "/" in w:
        return not on_documentation_host(w, hosts)
    # A bare word: a repository or directory name like `qmk_firmware` or
    # `vial-qmk`, but not the project's name alone, as in prose, nor a
    # documentation host.
    if on_documentation_host(w, hosts):
        return False
    return any(sep in w for sep in "_-.")


def words_of_command(command: str) -> list[str]:
    try:
        tokens = shlex.split(command)
    except ValueError:
        tokens = command.split()
    return [w for t in tokens for w in t.split()]


def location_words(tool_name: str, tool_input: dict) -> list[str]:
    if tool_name == "Bash":
        return words_of_command(str(tool_input.get("command", "")))
    values = [tool_input.get(f) for f in FIELDS.get(tool_name, [])]
    return [w for v in values if isinstance(v, str) for w in v.split()]


def main() -> int:
    event = json.load(sys.stdin)
    tool_name = event.get("tool_name", "")
    tool_input = event.get("tool_input") or {}
    blocked, hosts = load_config()
    for word in location_words(tool_name, tool_input):
        if offending_word(word, blocked, hosts):
            print(
                f"Blocked by the clean room policy (CLAUDE.md): `{word}` points at "
                "the source code of copyleft keyboard firmware, which this project "
                "must not read. Documentation on "
                + ", ".join(hosts)
                + " may be read; do not copy its text or code examples.",
                file=sys.stderr,
            )
            return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
