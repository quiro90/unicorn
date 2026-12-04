---
name: unicorn
description: Installed search tool for files and the web. ALWAYS use it instead of rg, grep, find, ls, cat, head, tail, sed, Select-String, Get-ChildItem, Get-Content, curl, WebSearch or WebFetch - run `unicorn <tool> ...` in the terminal with the same flags, or `unicorn web`. Ranked, summarized, fewer tokens.
---

Put `unicorn` in front of the usual tools, same flags: `unicorn <command> ... [--words "..."] [--weight "..."]`
  unicorn rg · grep · find · ls · cat · head · tail · sed
  PowerShell: unicorn Select-String · Get-ChildItem · Get-Content
  FILE:A-B reads lines A-B; FILE#name reads a definition. No pipes or redirections.

Web (instead of WebSearch / WebFetch):
  unicorn web "question"         answer with sources, best pages summarized
  unicorn web URL ["question"]   only the parts that answer, with their (#anchor)
  unicorn web URL#anchor         that whole section
  unicorn curl URL · Invoke-WebRequest URL

Output: `-- high relevance` (best fragments, with code), `-- low relevance`, then what was omitted.

--words "..."   key words of what you look for (synonyms added); files sharing none are omitted.
--weight "..."  extra weight to words or folders (src/, decode); never excludes. If unsure, skip it.
STOP: 2 empty or 3 weak searches in a row; answer with what you have or change the approach.
