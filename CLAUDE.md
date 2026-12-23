# Danmate

Desktop danmaku companion for Bilibili live streamers. macOS and Windows.
OBS does capture and streaming; Danmate does go-live, chat, read-aloud and overlay widgets.

## Stack

Tauri 2 (Rust, `src-tauri/`) + React 19 + TypeScript strict + Vite (`src/`).

## Rules

- Written from scratch. Never copy code or assets from other danmaku tools.
- UI text lives in `src/i18n/locales/<lang>/<namespace>.json` (`zh-CN` and `zh-TW`), used as `useTranslation("<namespace>")`. Add every key to both; a test checks they match. No Chinese in code or comments. The one exception is the word table in `src-tauri/widgets/widget.js`.
- Dark theme only. Colors and radii come from CSS variables in `src/theme/tokens.css`; do not hardcode them in components.
- Styling uses CSS modules next to the component. No inline styles.
- Destructive actions use the `danger` button variant, never `primary` (the accent is close to red).
- Secrets (login, API keys, OBS password) go in the OS keychain, never in config files or localStorage.
- Anything that uses Bilibili's non-public web interfaces lives in `src-tauri/src/unofficial/` behind the `unofficial` cargo feature (on by default).
- Tauri commands return stable error codes (`network`, `keychain`, `unexpected`); the front end maps them to translated text.
- Front end calls Tauri through thin wrappers in `src/services/`, never `invoke` directly in components.
- Module boundaries and the command contract: `docs/architecture.md`. Design notes: `docs/design.md`.
- State lives in zustand stores under `src/stores/`; the read-aloud feature is only imported through `src/features/voice/index.ts`.
- Every live event goes through `events::EventBus`; never emit `live-event` directly.
- Device cookies Bilibili sets (`buvid3`, `buvid4`, `b_nut`, `LIVE_BUVID`) are kept with the login and sent back on every request, like a browser; never invent, rotate or drop them, and never work around an identity check Bilibili asks for.
- Requests to Bilibili are rationed: anything that retries must back off, cache what does not change, and stop after repeated failures (see `unofficial/danmaku.rs`).
- Log through `logs::{info,warn,error}` and register any secret with `logs::register_secret` before it can reach a log line.
- Dev-only URL switches: `?page=<id>`, `?demo=1|offline|login|faceAuth`, `&lang=zh-TW`. They do not exist in production builds.

## Branches

- `release` is the default branch and holds what testers get. Never delete it.
- Development happens on `dev`; installers for testers are built from the branch being tested with the `Build installers` workflow.
- A version is published by merging `dev` into `release`, tagging `v<version>` there and attaching the dmg, the exe and a zip of the exe to a GitHub Release of that tag.

## Commands

- `npm run dev` — front end only, in a browser at localhost:1420
- `npm run tauri dev` — desktop app (needs `cargo` on PATH: `/opt/homebrew/opt/rustup/bin` on the dev Mac)
- `npm run build` — type check and build the front end
- `cargo test` in `src-tauri/` — Rust tests (mock HTTP and WebSocket servers, no real accounts)
- `npm test` — front-end unit tests
- `cargo run --example widgets_preview` in `src-tauri/` — widget pages with made-up events
- `npm run tauri build -- --target universal-apple-darwin` — macOS installer; Windows installer comes from the `Build installers` workflow
