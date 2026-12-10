---
name: unicorn
description: Installed search tool for files and the web. ALWAYS use it instead of rg, grep, find, ls, cat, head, tail, sed, Select-String, Get-ChildItem, Get-Content, curl, the Grep/Glob tools, WebSearch or WebFetch, and to explore files instead of Read - run `unicorn <tool> ...` in the terminal with the same flags, or `unicorn web`. Also reads .docx/.xlsx/.pptx and inside .zip/.7z/.tar.gz (no unzip or python). Ranked, summarized, fewer tokens.
---

Put `unicorn` in front of the usual tools, same flags, plus [--words "..."] [--weight "..."]:
  unicorn rg · grep · git grep · find · fd · ls · tree · cat · head · tail · sed
  PowerShell: unicorn Select-String · Get-ChildItem · Get-Content · findstr
  FILE:A-B = lines A-B; FILE#name = a definition.
  .docx .xlsx .pptx as Markdown; .zip .7z .tar.gz as folders (x.zip/a.rs).
One command per call: no cd, pipes or redirections.
Read tool only to edit; to explore: unicorn cat FILE --words "...".

Web (not WebSearch/WebFetch):
  unicorn web "question"  answer with sources
  unicorn web URL ["question"]  only what answers
  unicorn web URL#anchor  that section
  unicorn curl URL · Invoke-WebRequest URL

Past sessions: unicorn recall "title/1-3 words" [--since 3d] [--until 1d] (UTC; code wins; this project first)

Output: high relevance, low relevance, omitted.
--words "..."   key words (synonyms added); files with none are omitted.
--weight "..."  boosts words or folders (src/, decode); never excludes.
STOP after 2 empty or 3 weak searches: answer or change approach.
