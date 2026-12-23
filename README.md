# Danmate 弹幕搭子

简体中文 | [English](README.en.md)

给用 OBS 的 B 站主播的弹幕搭子，支持 macOS 和 Windows。画面和推流交给 OBS，弹幕、朗读和悬浮窗交给 Danmate。免费，开源。

![直播间](docs/images/room.png)

## 功能

- **看弹幕：** 弹幕、礼物、醒目留言、上舰、关注集中在一个窗口，本场数据和粉丝目标一眼可见。
- **读弹幕：** 用电脑自带的声音免费朗读，也可以填自己的 Key 用 MiniMax、Azure、ElevenLabs 或 OpenAI 兼容接口。
- **悬浮窗：** 弹幕和礼物提醒浮在游戏上面，锁定后鼠标直接穿过；同样的组件可以放进 OBS。
- **数据只在本机：** 登录信息和 Key 存在系统钥匙串里，Danmate 没有服务器，不收集数据。

![朗读](docs/images/voice.png)

![悬浮窗](docs/images/overlay.png)

## 下载和安装

到 [Releases 页面](https://github.com/jo9900/danmate/releases/latest) 下载最新版：macOS 下载 `.dmg`，Windows 下载 `.exe`（或解压 `.zip` 得到同一个 `.exe`）。

安装包目前没有代码签名，第一次打开会被系统拦一下：

- **macOS：** 打开 dmg，把 Danmate 拖进"应用程序"。双击打开时如果提示无法打开，到"系统设置 › 隐私与安全性"里拉到下面，点"仍要打开"。如果提示"已损坏"，在"终端"里运行 `xattr -cr /Applications/Danmate.app` 后再打开。
- **Windows：** 运行安装程序。出现"Windows 已保护你的电脑"时，点"更多信息"，再点"仍要运行"。需要 WebView2，Windows 11 自带，Windows 10 缺少时安装程序会自动下载。

## 开始使用

1. 打开 Danmate，按提示扫码登录 B 站账号，然后在"直播间"页点"连接弹幕"。
2. 到"朗读"页选一个声音，点"试听"，满意就"保存并使用"。
3. 到"悬浮窗"页点"显示悬浮窗"，拖到合适的位置后锁定。想让观众也看到，点"复制 OBS 地址"，在 OBS 里添加一个"浏览器"来源。

## 从源码构建

需要 [Node.js](https://nodejs.org/) 22 或更新版本，以及 [Rust](https://www.rust-lang.org/tools/install) 工具链。

```
npm install
npm run tauri dev      # 开发模式运行
npm run tauri build    # 打包安装程序
npm test               # 前端测试；Rust 测试在 src-tauri 目录下运行 cargo test
```

技术栈是 Tauri 2、React 和 TypeScript。界面有简体中文和繁體中文。

## 支持一下

觉得好用的话，欢迎[点个 Star ⭐](https://github.com/jo9900/danmate)，这是对作者最直接的鼓励。遇到问题或有想法，请到 [Issues](https://github.com/jo9900/danmate/issues) 反馈。

## Jetstream Labs 的其他作品

- [Rill](https://github.com/jo9900/Rill)：在 Windows 上把应用声音和麦克风混成一个虚拟麦克风。
- [Auvra](https://auvra.jetstreamlabs.app/)：Mac 上的虚拟音频设备，把应用声音、麦克风和系统声音任意组合成一个设备，自带效果、场景、自动化和录音。

## 说明

Danmate 是 Jetstream Labs 开发的第三方工具，和哔哩哔哩没有隶属或合作关系。部分功能使用非官方接口，使用前应用里会说明风险。付费语音服务的费用由服务商直接向你收取。

## License

Copyright 2026 Jetstream Labs. Apache License 2.0; see [LICENSE](LICENSE) and [NOTICE](NOTICE).
