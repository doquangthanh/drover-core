# Design: one look for the UI

Drover has one UI: the **web UI** (`drover-web`, React). The browser, the phone and the Electron window
(`drover-desktop`) all show it. Its colours and its feature list live here as **data**.

| What | Where it lives | How the UI gets it |
|------|----------------|--------------------|
| Colours of every theme, terminal colours, sizes (`layout`) | `design/tokens.json` | generated: `node design/gen-tokens.mjs` |
| What the UI can do | `design/features.json` | read by `node design/check-parity.mjs` |

## Change a colour or add a theme

1. Edit `design/tokens.json` (a theme needs every key of `ui`, a `term.ansi` list of 16 colours, a `cursor` and a `selection`).
2. `node design/gen-tokens.mjs` writes, in drover-web: `frontend/src/styles/themes.generated.css` and
   `frontend/src/core/theme-data.generated.ts`.
3. Give the theme a code-editor theme in `frontend/src/files/editor-modes.ts` (`THEME_FILE`) and, if Ace has none,
   a palette in the Ace theme generator. `tokens-parity.test.ts` fails until this is done.
4. Commit the generated files with the change to `tokens.json`.

Never edit a `*.generated.*` file by hand. `node design/gen-tokens.mjs --check` fails when one is stale (CI runs it
with `--require` so a missing checkout is an error, not a skip). A change to `tokens.json` lands on drover-core `main`
first; then regenerate in drover-web, or its CI fails.

## Build a new UI feature

1. Add a line to `features.json` in the same change: `web` is `done`, `planned` or `n/a` (`n/a` needs a `reason`).
2. Put everything that is not drawing in the daemon (RPC) or the protocol crate when other clients (CLI, TUI) need it.
3. Take sizes and colours from `tokens.json` (`layout` for sizes).
4. `node design/check-parity.mjs` must pass.

## Checks that run

| Check | Command | Fails when |
|-------|---------|------------|
| Generated colours are current | CI of drover-web: checks out drover-core `main`, runs `gen-tokens.mjs --check --require --only web` | a generated file differs from `tokens.json` |
| Web test | `npm test` in `drover-web/frontend` (`tokens-parity.test.ts`) | generated file stale, or a theme has no terminal or editor palette |
| Feature table | `node design/check-parity.mjs` | a feature has no valid status |
