# Danmate

[简体中文](README.md) | English

A danmaku companion for Bilibili streamers who use OBS, on macOS and Windows. OBS does the capture and the streaming; Danmate does chat, read-aloud and the overlay. Free and open source. The interface is in Simplified and Traditional Chinese.

![Live room](docs/images/room.png)

## Features

- **Follow chat:** chat, gifts, Super Chats, guard purchases and follows in one window, with session numbers and a follower goal.
- **Hear chat:** read aloud for free with your computer's voices, or bring your own key for MiniMax, Azure, ElevenLabs or an OpenAI-compatible service.
- **Overlay:** chat and gift alerts float over your game, and the mouse passes through once locked; the same widgets work in OBS.
- **Data stays on your computer:** login and keys live in the system keychain; Danmate has no server and collects nothing.

![Read-aloud](docs/images/voice.png)

![Overlay](docs/images/overlay.png)

## Download and install

Get the latest version from the [Releases page](https://github.com/jo9900/danmate/releases/latest): the `.dmg` for macOS, the `.exe` for Windows (the `.zip` holds the same `.exe`).

The installers are not code-signed yet, so the system stops them the first time:

- **macOS:** open the dmg and drag Danmate into Applications. If it refuses to open, go to System Settings › Privacy & Security, scroll down and choose "Open Anyway". If it is reported as damaged, run `xattr -cr /Applications/Danmate.app` in Terminal and open it again.
- **Windows:** run the installer. On "Windows protected your PC", choose "More info", then "Run anyway". WebView2 is required: Windows 11 has it, and on Windows 10 the installer downloads it when missing.

## Getting started

1. Open Danmate, log in to your Bilibili account with the QR code when asked, then press "连接弹幕" (connect chat) on the live room page.
2. On the read-aloud page pick a voice, press "试听" (preview), and "保存并使用" (save and use) when you like it.
3. On the overlay page press "显示悬浮窗" (show overlay), drag it into place and lock it. To show it to viewers, press "复制 OBS 地址" (copy OBS address) and add a Browser source in OBS.

## Build from source

You need [Node.js](https://nodejs.org/) 22 or newer and a [Rust](https://www.rust-lang.org/tools/install) toolchain.

```
npm install
npm run tauri dev      # run in development mode
npm run tauri build    # build the installer
npm test               # front-end tests; run cargo test in src-tauri for the Rust tests
```

Built with Tauri 2, React and TypeScript.

## Support

If Danmate helps you, [a Star ⭐ on this repository](https://github.com/jo9900/danmate) is the simplest way to say so. Problems and ideas are welcome in [Issues](https://github.com/jo9900/danmate/issues).

## More from Jetstream Labs

- [Rill](https://github.com/jo9900/Rill): mix app and microphone audio into one virtual microphone on Windows.
- [Auvra](https://auvra.jetstreamlabs.app/): a virtual audio device for Mac that turns any combination of app audio, microphones and system sound into one device, with effects, scenes, automation and recording built in.

## Notes

Danmate is a third-party tool developed by Jetstream Labs and is not affiliated with Bilibili. Some features use unofficial interfaces; the app explains the risk before you turn them on. Paid voice services bill you directly.

## License

Copyright 2026 Jetstream Labs. Apache License 2.0; see [LICENSE](LICENSE) and [NOTICE](NOTICE).
