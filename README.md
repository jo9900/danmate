<img src="docs/images/logo.png" alt="" width="96" />

# 直播搭子 StreamerPal

简体中文 | [English](README.en.md)

给 B 站主播的直播搭子：抓画面、混声音、开播、看弹幕、读弹幕都在一个软件里，不用另开 OBS。免费，开源。原名 Danmate。

![开播](docs/images/go-live.png)

## 功能

- **开播（Windows）：** 选好窗口或整个屏幕，加上游戏、麦克风、语音软件或虚拟声卡的声音，填好标题和分区就能直播，直播封面也能在这里裁剪和更换。最高 1080p 60 帧，优先用显卡编码，网络变差时自动降低码率。
- **多个来源：** 一个画面里可以放多个窗口、屏幕、图片和文字，还有弹幕框、礼物提醒和目标进度条。在预览里拖动就能调位置和大小，会自动对齐，可以撤销，位置自动保存。
- **场景：** 把“游戏中”“马上回来”各做成一个场景，直播时点一下就切换，不断流，声音也不断。
- **看弹幕：** 弹幕、礼物、醒目留言、上舰、关注集中在一个窗口，本场数据和粉丝目标一眼可见。
- **读弹幕：** 用电脑自带的声音免费朗读；Windows 版还可以下载一个在本机合成的中文女声（MeloTTS），也不花钱。也可以填自己的 Key 用 MiniMax、Azure、ElevenLabs 或 OpenAI 兼容接口。感谢的句子可以自己写；用 MiniMax 时还能调语气、音效和读音词典。
- **悬浮窗：** 弹幕和礼物提醒浮在游戏上面，锁定后鼠标直接穿过。
- **数据只在本机：** 登录信息和 Key 存在系统钥匙串里，StreamerPal 没有服务器，不收集数据。

macOS 版目前没有推流，看弹幕、朗读和悬浮窗都可以用。

![直播间](docs/images/room.png)

![朗读](docs/images/voice.png)

![悬浮窗](docs/images/overlay.png)

## 下载和安装

到 [Releases 页面](https://github.com/jo9900/streamerpal/releases/latest) 下载最新版：macOS 下载 `.dmg`，Windows 下载 `.exe`（或解压 `.zip` 得到同一个 `.exe`）。

安装包目前没有代码签名，第一次打开会被系统拦一下：

- **macOS：** 打开 dmg，把 StreamerPal 拖进"应用程序"。双击打开时如果提示无法打开，到"系统设置 › 隐私与安全性"里拉到下面，点"仍要打开"。如果提示"已损坏"，在"终端"里运行 `xattr -cr /Applications/StreamerPal.app` 后再打开。
- **Windows：** 运行安装程序。出现"Windows 已保护你的电脑"时，点"更多信息"，再点"仍要运行"。需要 WebView2，Windows 11 自带，Windows 10 缺少时安装程序会自动下载。

从旧版 Danmate 升级时，设置和登录都会保留。Windows 安装程序会自动卸载旧的 Danmate；macOS 请在装好后自己把"应用程序"里的 Danmate 删掉。

## 开始使用

1. 打开 StreamerPal，到"开播"页看完说明，扫码登录 B 站账号。
2. 点"选择画面"选游戏窗口，再点"添加声音"把要播出去的声音加进来。
3. 填好标题，选好分区，点"开始直播"。弹幕会自动接上。
4. 想听弹幕，到"朗读"页选一个声音，点"试听"，满意就"保存并使用"。
5. 想边玩边看弹幕，到"悬浮窗"页点"显示悬浮窗"，拖到合适的位置后锁定。

在 macOS 上登录后，到"直播间"页点"连接弹幕"。

## 从源码构建

需要 [Node.js](https://nodejs.org/) 22 或更新版本，以及 [Rust](https://www.rust-lang.org/tools/install) 工具链。

```
npm install
npm run tauri dev      # 开发模式运行
npm run bundle         # 打包安装程序，带上本地朗读
npm test               # 前端测试；Rust 测试在 src-tauri 目录下运行 cargo test
```

技术栈是 Tauri 2、React 和 TypeScript。界面有简体中文和繁體中文。

## 支持一下

觉得好用的话，欢迎[点个 Star ⭐](https://github.com/jo9900/streamerpal)，这是对作者最直接的鼓励。遇到问题或有想法，请到 [Issues](https://github.com/jo9900/streamerpal/issues) 反馈。

## Jetstream Labs 的其他作品

- [Rill](https://github.com/jo9900/Rill)：在 Windows 上把应用声音和麦克风混成一个虚拟麦克风。
- [Auvra](https://auvra.jetstreamlabs.app/)：Mac 上的虚拟音频设备，把应用声音、麦克风和系统声音任意组合成一个设备，自带效果、场景、自动化和录音。

## 说明

StreamerPal 是 Jetstream Labs 开发的第三方工具，和哔哩哔哩没有隶属或合作关系。登录、弹幕和开播使用非官方接口，账号有被处罚的可能，使用前请看应用里的说明。付费语音服务的费用由服务商直接向你收取。

## License

Copyright 2026 Jetstream Labs. Apache License 2.0; see [LICENSE](LICENSE) and [NOTICE](NOTICE).
