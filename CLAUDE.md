# Danmate

Desktop danmaku companion for Bilibili live streamers. macOS and Windows.
OBS does capture and streaming; Danmate does go-live, chat, read-aloud and overlay widgets.

## Stack

Tauri 2 (Rust, `src-tauri/`) + React 19 + TypeScript strict + Vite (`src/`).

## Rules

- Written from scratch. Never copy code or assets from other danmaku tools.
- UI text lives in `src/i18n/locales/zh-CN.json` and `zh-TW.json`. Add every key to both. No Chinese in code or comments.
- Dark theme only. Colors and radii come from CSS variables in `src/theme/tokens.css`; do not hardcode them in components.
- Styling uses CSS modules next to the component. No inline styles.
- Destructive actions use the `danger` button variant, never `primary` (the accent is close to red).
- Secrets (login, API keys, OBS password) go in the OS keychain, never in config files or localStorage.
- Anything that uses Bilibili's non-public web interfaces lives in `src-tauri/src/unofficial/` behind the `unofficial` cargo feature (on by default).
- Tauri commands return stable error codes (`network`, `keychain`, `unexpected`); the front end maps them to translated text.
- Front end calls Tauri through thin wrappers in `src/services/`, never `invoke` directly in components.
- Design notes: `docs/design.md`.

## Commands

- `npm run dev` — front end only, in a browser at localhost:1420
- `npm run tauri dev` — desktop app (needs `cargo` on PATH: `/opt/homebrew/opt/rustup/bin` on the dev Mac)
- `npm run build` — type check and build the front end
- `cargo test` in `src-tauri/` — Rust unit tests
