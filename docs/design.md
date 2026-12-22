# Danmate design notes (2026-12-22)

Written from scratch. No code, assets or icons from any other danmaku tool are used.

## What it is

A free, MIT-licensed desktop app for Bilibili streamers on macOS and Windows.
Users pay their own text-to-speech provider directly with their own API key.
The app has no server of its own. A sponsor QR code sits on the About screen.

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
5. **About and sponsor** — sponsor QR placeholder, update status, data
   handling, non-affiliation statement, links.

## Rules that matter

- Secrets (identity code, API keys) live only in the OS keychain
  (macOS Keychain, Windows Credential Manager).
- If the active provider fails or runs out of credit, fall back to the system
  voice so reading never stops mid-stream.
- When more than 5 messages are queued, read only the newest; gifts and Super
  Chats take priority.
- Hovering the message list pauses auto-scroll.

## Open questions

- Danmaku source: the official Bilibili Live Open Platform welcomes individual
  developers, but every request must be signed with an app secret that cannot
  ship inside an open-source client. Options: a tiny signing relay run by the
  author, or each user registers their own developer key. Needs a decision
  after registering on the platform.
- Going live and fetching the stream key are left out of the first version:
  there is no official API for them, and the unofficial route is what carries
  the account-ban risk.
- Tech stack is not chosen yet.
