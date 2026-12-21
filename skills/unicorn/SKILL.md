---
name: unicorn
description: >-
  ALWAYS use `unicorn <tool> ...` with usual flags for local search and reading.
  For a topic or behavior, add 2+ topic words, e.g. `unicorn rg clear_cache src/ --words "user logout"`.
  Prioritize folders or terms with `--weight "src/"` or `--weight "decode"`.
  Use Unicorn instead of Grep, Glob, or Read for exploration.
  Reads Office files and archives directly.
---
Tools: rg, grep, git grep, find, fd, ls, tree, cat, head, tail, sed, Select-String, Get-ChildItem, Get-Content, findstr.
One command per call. No cd, pipes, or redirections.
Use Read only for edits. Explore with `unicorn cat FILE --words "topic words"`.
`FILE:A-B` reads lines. `FILE#name` reads a definition.
.docx/.xlsx/.pptx as Markdown. .zip/.7z/.tar.gz as folders (`backup.zip/src/main.rs`).

After 2 empty or 3 weak searches, answer or change approach.
