---
title: "Design Mode like Claude Code Desktop: auto dev server, agent sees the page, compact picks"
status: done (code, uncommitted)
created: 2026-12-03
repos: drover-web, drover-desktop (electron), herd
---

# Design Mode like Claude Code Desktop

User: "not smart enough, not like Claude Desktop; and what about apps started by terminal commands at runtime?"
Chosen order: A, then B, then C, a report after each.

## What Claude Code Desktop does (docs, 2026-12-03)
- Dev servers: detected and kept in `.claude/launch.json` (name, runtimeExecutable, runtimeArgs, port, cwd, env,
  autoPort, url, autoVerify); started by Claude; "Dev servers" menu in the Browser pane header to start / stop.
- Auto-verify (on by default): after editing, Claude "takes screenshots, inspects the DOM, clicks elements, fills
  forms, and fixes issues it finds"; reads console logs and server logs.
- Element select (Cmd+Shift+S): "pass feedback directly to Claude". The data sent is NOT documented.
- Sources: https://code.claude.com/docs/en/desktop , https://claude.com/resources/articles/preview-review-and-merge-with-claude-code
  (middle of the desktop page, "Configure preview servers", read only as a summary).

## Drover gap
Agents run `npm run dev` themselves in terminals; Drover must learn the server from terminal output and follow it.
Agents cannot see the page. A pick pastes a long block of text.

## Phases
| # | Phase | Repos | Status |
|---|-------|-------|--------|
| A | [Auto dev server: follow terminal output, Dev servers menu from launch.json / package.json](phase-a-auto-dev-server.md) | web | done (code, uncommitted) |
| B | [Agent sees the page: `dr browser screenshot/console/dom/click/type/open`](phase-b-agent-browser-commands.md) | electron, herd, web | done (code, uncommitted) |
| C | [Compact picks: one line in the prompt, details in a file](phase-c-compact-picks.md) | herd, web | done (code, uncommitted) |

## Decisions (mine, not from the docs)
- A is client-side (web UI reads terminal output it already has); no daemon change.
- B needs the Electron window (it owns the real page); without it the commands say so.
- C writes pick files under the state folder (not into the repo, so git stays clean).
