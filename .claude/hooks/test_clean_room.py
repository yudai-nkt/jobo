"""Tests for clean_room.py. Run: python3 -m unittest discover -s .claude/hooks"""

import json
import subprocess
import sys
import unittest
from pathlib import Path

HOOK = Path(__file__).with_name("clean_room.py")


def run(tool_name: str, tool_input: dict) -> subprocess.CompletedProcess:
    event = {"hook_event_name": "PreToolUse", "tool_name": tool_name, "tool_input": tool_input}
    return subprocess.run(
        [sys.executable, str(HOOK)],
        input=json.dumps(event),
        capture_output=True,
        text=True,
    )


class Blocked(unittest.TestCase):
    def assertBlocked(self, tool_name: str, tool_input: dict) -> None:
        r = run(tool_name, tool_input)
        self.assertEqual(r.returncode, 2, f"{tool_name} {tool_input} was allowed")
        self.assertIn("clean room", r.stderr)

    def test_source_on_github(self):
        self.assertBlocked("WebFetch", {"url": "https://github.com/qmk/qmk_firmware/blob/master/quantum/action.c", "prompt": "x"})

    def test_docs_on_github(self):
        # Documentation is read on its own host, not in the source repository.
        self.assertBlocked("WebFetch", {"url": "https://github.com/qmk/qmk_firmware/blob/master/docs/tap_hold.md", "prompt": "x"})

    def test_raw_source(self):
        self.assertBlocked("WebFetch", {"url": "https://raw.githubusercontent.com/tmk/tmk_keyboard/master/tmk_core/common/action.c", "prompt": "x"})

    def test_other_projects(self):
        self.assertBlocked("WebFetch", {"url": "https://github.com/vial-kb/vial-qmk", "prompt": "x"})
        self.assertBlocked("WebFetch", {"url": "https://github.com/jtroo/kanata/blob/main/src/kanata/mod.rs", "prompt": "x"})

    def test_chibios_source_and_site(self):
        # Its RT kernel is GPL-3.0, and its generated reference documentation
        # embeds source listings, so no ChibiOS host is a documentation host.
        self.assertBlocked("WebFetch", {"url": "https://github.com/ChibiOS/ChibiOS/blob/master/os/rt/src/chschd.c", "prompt": "x"})
        self.assertBlocked("WebFetch", {"url": "https://www.chibios.org/dokuwiki/doku.php", "prompt": "x"})
        self.assertBlocked("Bash", {"command": "svn checkout https://svn.osdn.net/svnroot/chibios/trunk"})

    def test_case_insensitive(self):
        self.assertBlocked("WebFetch", {"url": "https://GitHub.com/QMK/QMK_Firmware", "prompt": "x"})

    def test_bash_clone(self):
        self.assertBlocked("Bash", {"command": "git clone https://github.com/qmk/qmk_firmware.git"})
        self.assertBlocked("Bash", {"command": "gh repo clone qmk/qmk_firmware"})
        self.assertBlocked("Bash", {"command": "gh api repos/qmk/qmk_firmware/contents/quantum"})

    def test_bash_curl(self):
        self.assertBlocked("Bash", {"command": "curl -sL https://raw.githubusercontent.com/jtroo/kanata/main/README.md | head"})

    def test_bash_local_checkout(self):
        self.assertBlocked("Bash", {"command": "cat ~/src/qmk_firmware/quantum/action.c"})
        self.assertBlocked("Bash", {"command": "cd ../kanata && ls"})

    def test_read_local_checkout(self):
        self.assertBlocked("Read", {"file_path": "/Users/me/src/qmk_firmware/quantum/action.c"})

    def test_grep_and_glob_local_checkout(self):
        self.assertBlocked("Grep", {"pattern": "tapping", "path": "/Users/me/src/qmk_firmware"})
        self.assertBlocked("Glob", {"pattern": "**/*.c", "path": "/Users/me/src/tmk_keyboard"})
        self.assertBlocked("Glob", {"pattern": "/Users/me/src/qmk_firmware/**/*.c"})


class Allowed(unittest.TestCase):
    def assertAllowed(self, tool_name: str, tool_input: dict) -> None:
        r = run(tool_name, tool_input)
        self.assertEqual(r.returncode, 0, f"{tool_name} {tool_input} was blocked: {r.stderr}")

    def test_docs_host(self):
        self.assertAllowed("WebFetch", {"url": "https://docs.qmk.fm/tap_hold", "prompt": "x"})

    def test_bash_curl_docs_host(self):
        self.assertAllowed("Bash", {"command": "curl -sL https://docs.qmk.fm/tap_hold"})

    def test_permissive_projects(self):
        self.assertAllowed("WebFetch", {"url": "https://github.com/zmkfirmware/zmk", "prompt": "x"})
        self.assertAllowed("WebFetch", {"url": "https://github.com/embassy-rs/embassy", "prompt": "x"})

    def test_web_search(self):
        self.assertAllowed("WebSearch", {"query": "qmk tap hold docs"})

    def test_bash_word_in_text(self):
        # A name in prose, such as a commit message, is not access to the source.
        self.assertAllowed("Bash", {"command": "git commit -m 'docs: QMK docs may be read, its source may not'"})
        self.assertAllowed("Bash", {"command": "git commit -m 'chore: add ChibiOS. Also kanata: and QMK?'"})

    def test_bash_docs_host_in_text(self):
        self.assertAllowed("Bash", {"command": "echo 'Use only docs.qmk.fm, issue discussions'"})

    def test_grep_pattern_in_own_repo(self):
        self.assertAllowed("Grep", {"pattern": "qmk", "path": "/Users/me/jobo/docs"})

    def test_ordinary_tools(self):
        self.assertAllowed("Read", {"file_path": "/Users/me/jobo/Cargo.toml"})
        self.assertAllowed("Bash", {"command": "cargo test --workspace"})

    def test_unparseable_bash(self):
        # An unbalanced quote falls back to splitting on whitespace.
        self.assertAllowed("Bash", {"command": "echo 'unterminated"})
        r = run("Bash", {"command": "cat 'qmk_firmware/x.c"})
        self.assertEqual(r.returncode, 2)


if __name__ == "__main__":
    unittest.main()
