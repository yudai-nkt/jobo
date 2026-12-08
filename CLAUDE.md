# Jobo — guidance for coding agents

## Clean room

Jobo's runtime is linked into every user's firmware, a single binary. If
code under a copyleft license entered Jobo, every firmware built with Jobo
would be bound by that license. Jobo is therefore written from its own
specification (`docs/spec/`), never from copyleft keyboard firmware.

- **Never read the source code** of QMK, TMK, Vial or kanata (GPL or
  LGPL): not on GitHub or any other code host, not in a local checkout,
  not through a raw-file URL, an API or a clone. This includes the
  documentation files inside their source repositories.
- **Never read ChibiOS at all**, source or site: its RT and NIL kernels
  are GPL-3.0, and its reference documentation embeds source listings.
  Jobo's scheduling comes from its specification (ch. 5) and the
  synchronous-language literature, not from an RTOS kernel.
- **Documentation on its own host may be read**, for behavior and ideas
  (currently docs.qmk.fm). Never copy its text, or its code examples, into
  this repository, not even reworded closely. Describe behavior in Jobo's
  own terms.
- Permissively licensed projects (ZMK, RMK, Embassy, KMonad, keyberon:
  MIT or Apache-2.0) may be read. Code taken from them keeps its license
  notice.
- Search results are allowed; do not open a result that points at the
  source code above.
- Subagents follow the same rules; say so when dispatching one.

This is enforced in two places:

- `.claude/hooks/clean_room.py`, a `PreToolUse` hook on WebFetch, Bash,
  Read, Grep and Glob, blocks calls that point at that source. The names
  it blocks and the documentation hosts it allows are in
  `.claude/hooks/clean-room.toml`; add a project there when it should be
  covered. The hook catches mistakes; it cannot catch everything, so the
  rules above are what bind.
- `deny.toml` makes `cargo-deny` reject any dependency without a
  permissive license, Jobo's own crates included. CI runs it, along
  with the hook's tests.

Jobo itself is licensed under MIT OR Apache-2.0 (`LICENSE-MIT`,
`LICENSE-APACHE`).
