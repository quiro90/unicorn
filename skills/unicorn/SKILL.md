---
name: unicorn
description: Installed search tool for files and the web. ALWAYS use it instead of rg, grep, find, ls, cat, head, tail, sed, Select-String, Get-ChildItem, Get-Content, curl, the Grep/Glob tools, WebSearch or WebFetch, and to explore files instead of Read - run `unicorn <tool> ...` in the terminal with the same flags, or `unicorn web`. Ranked, summarized, fewer tokens.
---

Put `unicorn` in front of the usual tools, same flags, plus [--words "..."] [--weight "..."]:
  unicorn rg · grep · git grep · find · fd · ls · tree · cat · head · tail · sed
  PowerShell: unicorn Select-String · Get-ChildItem · Get-Content · findstr
  FILE:A-B = lines A-B; FILE#name = a definition.
One command per call: no cd, pipes or redirections (output is capped).
Read tool only for files you will edit; to explore: unicorn cat FILE --words "...".

Web (instead of WebSearch / WebFetch):
  unicorn web "question"       answer with sources
  unicorn web URL ["question"] only the parts that answer (#anchor)
  unicorn web URL#anchor       that whole section
  unicorn curl URL · Invoke-WebRequest URL

Past sessions: unicorn recall "topic" (decided or pending; a hint, verify)

Output: high relevance, low relevance, then what was omitted.
--words "..."   key words (synonyms added); files with none are omitted.
--weight "..."  boosts words or folders (src/, decode); never excludes. Optional.
STOP after 2 empty or 3 weak searches in a row: answer or change approach.
