# Danmate design notes (2026-12-22)

Written from scratch. No code, assets or icons from any other danmaku tool are used.

## What it is

A free desktop app under the Apache License 2.0 for Bilibili streamers on macOS and Windows.
Users pay their own text-to-speech provider directly with their own API key.
The app has no server of its own and takes no payments; the About screen links to the repository for a star.

## Screens

1. **Live room (main window)** — message list with type filters (chat, gift,
   Super Chat, guard, enter), a read-aloud panel (now reading, pause, skip,
   upcoming queue) and per-session counters.
2. **Connect** — paste the streamer identity code from the Bilibili live
   center. No Bilibili login, no cookie storage. Clear error when the code is
   stale. After connecting, offer "enter live room" or "set up voice".
3. **Read aloud settings** — provider list (MiniMax, Azure Speech, ElevenLabs,
   OpenAI-compatible endpoint, system voice). Each provider has its own form.
   MiniMax has a site switch: mainland (api.minimaxi.com) or international
   (api.minimax.io); accounts and keys are not interchangeable. Group ID is
   optional. "Test and save" plays a sample and makes the provider active.
   Below: what to read, queue overflow behaviour, skip rules, spend cap.
4. **Overlay** — always-on-top translucent window. Unlocked: drag and resize.
   Locked: click-through, no border. Opacity and font size sliders. Global
   shortcuts on both platforms. A local URL for an OBS browser source.
5. **About** — star link, update status, data
   handling, non-affiliation statement, links.

## Rules that matter

- Secrets (identity code, API keys) live only in the OS keychain
  (macOS Keychain, Windows Credential Manager).
- If the active provider fails or runs out of credit, fall back to the system
  voice so reading never stops mid-stream.
- When more than 5 messages are queued, read only the newest; gifts and Super
  Chats take priority.
- Hovering the message list pauses auto-scroll.

## Go live (added 2026-12-22, decided by the owner)

The first version includes going live. There is no official API for it, so it
uses the same unofficial web interfaces other third-party tools use. It is
implemented independently; no code from other projects.

Navigation becomes: Go live · Live room · Read aloud · Overlay · Settings.

Flow:

1. **Enable** — the Go live screen starts locked. It explains in plain words
   that this is not an official method and the account may be penalised. The
   user ticks a confirmation and enables it. People who only want chat and
   read-aloud never see a login.
2. **Log in** — QR code shown in-app, scanned with the Bilibili mobile app.
   States: waiting, scanned (confirm on phone), expired (refresh), done.
   The login is stored only in the OS keychain. "Log out" deletes it.
3. **Prepare** — title (remembers the last one), category picker (search,
   recent categories first), then one "Go live" button.
4. **Live** — server address and stream key, each with a copy button. The key
   is masked by default with a "show" toggle and re-masks when the window loses
   focus. Elapsed time. "Change title" works while live. "End stream" asks for
   confirmation.
5. **Errors** — login expired (back to step 2, title and category kept), face
   verification required (show the QR or link Bilibili returns), category not
   allowed, rate limited. Each says what to do next.

The message source is replaceable behind one interface (connect, disconnect,
message events), so chat can come either from the official Live Open Platform
(identity code) or from the same login used to go live. When the user is
logged in, the Connect step is skipped.

## Open questions

- Danmaku source: the official Bilibili Live Open Platform welcomes individual
  developers, but every request must be signed with an app secret that cannot
  ship inside an open-source client. Options: a tiny signing relay run by the
  author, or each user registers their own developer key. Needs a decision
  after registering on the platform.
- Which message source is the default: official platform (needs a signing
  relay or per-user developer keys) or the go-live login (no extra setup, but
  chat then also depends on unofficial interfaces).
- Visual style is not chosen yet.
- Tech stack is not chosen yet.
