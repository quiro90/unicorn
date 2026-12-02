---
name: unicorn
description: Search code, files and the web by putting `unicorn` in front of the usual tools (rg, grep, find, cat, sed, Select-String, Get-Content, curl): same flags, results ranked by relevance, unrelated files left out, capped to a token budget.
---

Put `unicorn` in front of the usual tools: `unicorn <command> ... [--words "..."] [--weight "..."]`.
Unicorn runs the real tool with your arguments and returns its results sorted by relevance.

Code and files (same syntax and flags as always):
  unicorn rg ... · grep ... · find ... · ls ... · cat ... · head ... · tail ... · sed ...
  PowerShell: unicorn Select-String ... · Get-ChildItem ... · Get-Content ...
  Also: FILE:A-B (a range) and FILE#name (a whole definition by name).
  Writes and sends (sed -i, find -delete, curl -d) run as-is and come back unranked.
  No pipes or redirections (| wc -l, | head, >): the stage headers already give the totals.

Web:
  unicorn web "query"            search; the best pages come already summarized
  unicorn web SOURCE "query"     github, stackoverflow, wikipedia, crates, npm, pypi, arxiv, hackernews, ddg
  unicorn web URL ["question"]   only the parts of the page that answer
  unicorn curl URL · Invoke-WebRequest URL   a page comes back as `web URL`; a file is downloaded

Output, by stages:
  -- high relevance (3 of 14 matches in 6 files):
  [1] src/llama.cpp:120-131 llama_decode         the best ones, with their code
  -- low relevance:
  tests/decode.cpp:88:    llama_decode(ctx, b);   the rest, as the tool prints them
  -- omitted 4 files with no relation to --words
  -- 5 more matches in 2 files (narrow with -g, a path or --words)

**Important**
--words "..."   the key words of what you look for; Unicorn adds synonyms and ranks with them.
                Files that share nothing with them are omitted. Alone (no pattern), Unicorn
                builds the search from them.
--weight "..."  more weight to expected words or folders (src/, decode), without excluding.
                If unsure, don't use it.
Both are not case sensitive (accents don't matter either) and are removed before running the tool.
TRY: other names to search. STOP: 2 empty or 3 weak searches in a row; answer with what you have
or change the approach.
