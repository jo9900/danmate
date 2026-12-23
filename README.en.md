# Danmate

[简体中文](README.md) | English

A desktop danmaku companion for Bilibili live streamers, on macOS and Windows. OBS does the capture and the streaming; Danmate handles going live, following chat, reading it aloud, and an overlay that floats over your game. The interface is in Simplified and Traditional Chinese.

![Live room: chat, gifts, Super Chats and session numbers](docs/images/room.png)

## What it does

**A whole stream in one window**
- Chat, gifts, Super Chats, guard purchases, follows and viewers entering appear as they happen, with a filter per kind.
- Gifts and guard purchases are listed separately, so chat cannot push them out of sight.
- Chat count, gift count and new follows for the session are always visible, and a follower goal shows your progress.

**Chat read aloud**
- Reads with the voices built into your computer: free, no account needed.
- For better voices, bring your own key: MiniMax, Azure Speech, ElevenLabs and OpenAI-compatible services are supported.
- Gifts, Super Chats and guard purchases are read first; emoji-only, repeated and very long messages are skipped; you can block words and mute users.
- When a voice service fails, the built-in voice takes over, so reading never stalls.
- Voices you used are remembered and can carry a note, so switching back takes one click.

![Read-aloud: pick a voice service and decide what is read](docs/images/voice.png)

**An overlay over your game**
- Chat box, gift alerts and goal bar stay on top, so one screen is enough to play and follow chat.
- Lock it and the mouse passes straight through; its place and size are remembered.
- The same widgets work as browser sources in OBS, so viewers see them too.
- Opacity and font size are adjustable, and viewers entering get a one-line notice that merges when the room is busy.

![Overlay: choose widgets, adjust the style, or put them in OBS](docs/images/overlay.png)

**Go live without opening the website**
- Log in with a QR code, pick an area, type a title, then start and stop with one click.
- With OBS connected, the server address and stream key are filled in and the stream starts by itself.
- When Bilibili asks for face verification, you scan the code inside the app and the start continues once it is done.

**Yours stays yours**
- Your login and your API keys are kept only in the system keychain on your computer.
- Danmate has no server of its own and collects no usage data.

## Notes

Danmate is an independent third-party tool and is not affiliated with Bilibili. Going live uses interfaces Bilibili does not officially open to third parties; the app explains the risk before you turn it on. Paid voice services bill you directly.

## License

Copyright 2026 Jetstream Labs. Apache License 2.0; see [LICENSE](LICENSE) and [NOTICE](NOTICE).
