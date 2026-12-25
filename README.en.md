<img src="docs/images/logo.png" alt="" width="96" />

# StreamerPal

[简体中文](README.md) | English

A streaming companion for Bilibili: capture, sound mixing, going live, chat and read-aloud in one app, without a separate OBS. Free and open source. Formerly called Danmate. The interface is in Simplified and Traditional Chinese.

![Go live](docs/images/go-live.png)

## Features

- **Go live (Windows):** pick a window or a whole screen, add sound from your game, microphone, voice chat or virtual sound card, set a title and category, and stream. The room cover can be cropped and replaced here too. Up to 1080p at 60 fps, encoded on the graphics card when possible, with a bitrate that drops by itself when the network gets worse.
- **Several sources:** put windows, screens, images and text into one picture, along with a chat box, gift alerts and a goal bar. Drag them in the preview to move and resize them; they snap into line, every step can be undone, and positions are saved.
- **Scenes:** make one scene for playing and one for breaks, and change between them with one click while live. Neither the stream nor the sound is interrupted.
- **Follow chat:** chat, gifts, Super Chats, guard purchases and follows in one window, with session numbers and a follower goal.
- **Hear chat:** read aloud for free with your computer's voices or, on Windows, with a Chinese voice that runs on your own computer (MeloTTS), or bring your own key for MiniMax, Azure, ElevenLabs or an OpenAI-compatible service. Write your own thank-you sentences; with MiniMax you can also set the emotion, sound effects and a pronunciation dictionary.
- **Overlay:** chat and gift alerts float over your game, and the mouse passes through once locked.
- **Data stays on your computer:** login and keys live in the system keychain; StreamerPal has no server and collects nothing.

The macOS version cannot stream yet; chat, read-aloud and the overlay all work.

![Live room](docs/images/room.png)

![Read-aloud](docs/images/voice.png)

![Overlay](docs/images/overlay.png)

## Download and install

Get the latest version from the [Releases page](https://github.com/jo9900/streamerpal/releases/latest): the `.dmg` for macOS, the `.exe` for Windows (the `.zip` holds the same `.exe`).

The installers are not code-signed yet, so the system stops them the first time:

- **macOS:** open the dmg and drag StreamerPal into Applications. If it refuses to open, go to System Settings › Privacy & Security, scroll down and choose "Open Anyway". If it is reported as damaged, run `xattr -cr /Applications/StreamerPal.app` in Terminal and open it again.
- **Windows:** run the installer. On "Windows protected your PC", choose "More info", then "Run anyway". WebView2 is required: Windows 11 has it, and on Windows 10 the installer downloads it when missing.

Upgrading from Danmate keeps your settings and login. The Windows installer removes the old Danmate by itself; on macOS, delete Danmate from Applications after installing.

## Getting started

1. Open StreamerPal, read the notes on the "开播" (go live) page and log in to your Bilibili account with the QR code.
2. Press "选择画面" (choose picture) and pick your game window, then "添加声音" (add sound) for everything the audience should hear.
3. Enter a title, choose a category and press "开始直播" (go live). Chat connects by itself.
4. To hear chat, pick a voice on the "朗读" (read-aloud) page, press "试听" (preview), and "保存并使用" (save and use) when you like it.
5. To see chat while you play, press "显示悬浮窗" (show overlay) on the "悬浮窗" (overlay) page, drag it into place and lock it.

On macOS, log in and then press "连接弹幕" (connect chat) on the "直播间" (live room) page.

## Build from source

You need [Node.js](https://nodejs.org/) 22 or newer and a [Rust](https://www.rust-lang.org/tools/install) toolchain.

```
npm install
npm run tauri dev      # run in development mode
npm run bundle         # build the installer, local voice included
npm test               # front-end tests; run cargo test in src-tauri for the Rust tests
```

Built with Tauri 2, React and TypeScript.

## Support

If StreamerPal helps you, [a Star ⭐ on this repository](https://github.com/jo9900/streamerpal) is the simplest way to say so. Problems and ideas are welcome in [Issues](https://github.com/jo9900/streamerpal/issues).

## More from Jetstream Labs

- [Rill](https://github.com/jo9900/Rill): mix app and microphone audio into one virtual microphone on Windows.
- [Auvra](https://auvra.jetstreamlabs.app/): a virtual audio device for Mac that turns any combination of app audio, microphones and system sound into one device, with effects, scenes, automation and recording built in.

## Notes

StreamerPal is a third-party tool developed by Jetstream Labs and is not affiliated with Bilibili. Login, chat and going live use unofficial interfaces, and your account could be penalised for it; read the notes in the app first. Paid voice services bill you directly.

## License

Copyright 2026 Jetstream Labs. Apache License 2.0; see [LICENSE](LICENSE) and [NOTICE](NOTICE).
