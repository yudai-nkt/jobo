# Jobo formatting guide

> Not normative. The language is defined by the
> [specification](../spec/README.md); its concrete syntax is in
> [ch. 11](../spec/11-concrete-syntax.md).

This guide describes the layout the official formatter produces. A
program laid out otherwise means the same; nothing here is checked by
the compiler.

- Indent by two spaces per level of braces; no tabs.
- One item per line inside braces, except that a block, `match` or wait
  whose items all fit on one line within 100 columns may stay on one
  line (`match await { release(self) => (); };`).
- One space around binary operators, `=>`, `=` and `:=`; none inside
  parentheses or before `,`, `;` and `:`; one space after `,` and `:`.
- The `=>` of consecutive branches of one `match` are aligned when the
  patterns are short.
- Grid, layout and key rows: one row per line; cells are aligned in
  columns, padded with spaces to the widest cell of each column; a cell
  wider than the others does not reflow the row. The formatter never
  joins or splits rows.
- Long argument lists break after `(` and after each `,`, with the
  arguments indented one level and `)` on the line of the last
  argument.
- Imports first, one per line, in the order written; one blank line
  between the imports and the declarations, and between declarations.
- A doc comment stays directly above its declaration; a trailing `//`
  comment stays at the end of its line.
