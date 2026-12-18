# Development roadmap

| Area | Status |
|---|---|
| Split into drover-core, drover-web, drover-desktop (plan `plans/261120-1700-split-into-three-repos`) | done in code; first tag v0.2.0-dev; installers and release workflows not yet proven by a full release |
| Daemon, CLI (`dr`), remote machines, desktop window | done |
| Web UI: desktop, tablet, phone layouts, themes, editor, git changes | done |
| React/TypeScript frontend migration (plan `plans/261114-1115-react-frontend-migration`, phases 1-9) | done |
| Agent control CLI: `dr prompt --wait`, `dr keys`, `dr wait-output`, alternate-screen reads, `dr rename`, layout commands, shell completion | done |
| Terminal UI client `dr tui` (plan `plans/261116-0943-textual-tui-client`): sidebar, split panes, prefix keys, restore dialog, narrow layout | done (not yet default; chat view, files, search, mouse, scrollback not included) |
| Orca-style split panes: tab groups per space (plan `plans/261202-1100-orca-style-split-panes`): core + daemon + `layout.*` RPCs released in 0.2.28; desktop client behind `[desktop_ui] tab_groups` (default off) | done in code; not yet checked on screen; web/TUI/Python-daemon RPCs not planned |
| Browser view with Design Mode (plan `plans/261130-0924-design-mode-integrated-browser`): Rust daemon loopback proxy, web Browser view + picker, native card hands off to the web UI | done in code; unit/integration tests pass; not yet checked by hand on a real dev server |
| Electron as the only app shell (plan `plans/261203-1648-electron-shell-in-drover-desktop`): replaces the Tauri and GPUI windows; phones use the daemon-served UI + PWA | phases 1-6 done in code; phase 8 done in code 2026-12-03 (Tauri and GPUI removed, Electron is the default and only window; parity checklist not run by hand); phase 7 (PWA) planned |
| UI redesign, Claude Code Desktop style (plan `plans/261203-2100-ui-redesign-claude-desktop-style`): fonts, warm themes, side panel layout, restyled views | done in code 2026-12-04 (phases 1-5); not committed |
| Design Mode like Claude Code Desktop (plan `plans/261203-2000-design-mode-like-claude-desktop`): A auto dev server, B agent sees the page, C compact picks | A nearly done (Stop from the menu not confirmed); B done in code 2026-12-04; C planned |
| Resume the exact agent session (session id from agent hooks instead of `--continue`) | planned |
| Integrations that install agent hooks so agents report state/session over OSC 7501 | planned |
| Browser access via cloud relay (plan `plans/261114-1101-public-browser-access-via-cloud-relay`) | planned: targets `frontend/src/core/connection.ts` |
| CSP header for the index page (needs hashed inline theme script) | idea |
| Commit or CI-build `web_dist` for `pip install git+...` users without Node | open question |
