// Drives the installed app like a streamer would: fills two scenes with windows, pictures, texts and
// widgets, starts the app again, adds sounds, goes live to a server on this machine, changes scenes, loses
// the network, and stops. Only the calls
// to Bilibili are answered here instead of by the app.
//
//   node app-check.mjs <path to StreamerPal.exe> <output folder> <minutes of the long broadcast>
import { execFile, spawn } from "node:child_process";
import { createWriteStream, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import net from "node:net";
import { resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { promisify } from "node:util";
import { chromium } from "playwright-core";
import { checkRoom, startAfterFaceCheck } from "./room-check.mjs";

const [app, out, longMinutes] = process.argv.slice(2);
// Also in app-check.ps1.
const DEBUG_PORT = 9222;
const SERVER_PORT = 19350;
const LINE_PORT = 19360;
const KEY = "local-check-key";
const results = [];

/** Never blocks, because the network line below runs in this process too. */
async function powershell(script) {
  const { stdout } = await promisify(execFile)("powershell", ["-NoProfile", "-Command", script]);
  return stdout;
}

function report(name, value) {
  results.push({ name, value });
  console.log(`RESULT ${name} ${JSON.stringify(value)}`);
}

function expect(name, isTrue, detail) {
  report(name, { ok: Boolean(isTrue), ...(detail === undefined ? {} : { detail }) });
}

/** Receives one broadcast into a file. FFmpeg serves a single connection, then ends. */
function startServer(name) {
  const process = spawn("ffmpeg", [
    "-v", "warning", "-y", "-listen", "1", "-i", `rtmp://127.0.0.1:${SERVER_PORT}/live/${KEY}`,
    "-c", "copy", `${out}/${name}.flv`,
  ]);
  process.stderr.pipe(createWriteStream(`${out}/${name}-server.log`));
  const isDone = new Promise((done) => process.on("exit", done));
  return { finish: () => Promise.race([isDone, sleep(8000).then(() => process.kill())]) };
}

/** Sits between the app and the server, to slow the line down or cut it. */
const line = {
  sockets: new Set(),
  isDown: false,
  bytesPerSecond: Infinity,
  cut() {
    this.isDown = true;
    for (const socket of this.sockets) socket.destroy();
  },
};
net
  .createServer((client) => {
    if (line.isDown) return client.destroy();
    const server = net.connect(SERVER_PORT, "127.0.0.1");
    for (const socket of [client, server]) {
      line.sockets.add(socket);
      socket.on("error", () => undefined);
      socket.on("close", () => {
        line.sockets.delete(socket);
        client.destroy();
        server.end();
      });
    }
    server.pipe(client);
    client.on("data", async (bytes) => {
      if (line.bytesPerSecond !== Infinity) {
        client.pause();
        await sleep((bytes.length / line.bytesPerSecond) * 1000);
        client.resume();
      }
      server.write(bytes);
    });
  })
  .listen(LINE_PORT, "127.0.0.1");

/** Runs in the page before the app: answers the commands that would reach Bilibili. */
function answerForBilibili({ linePort, key, image }) {
  const area = { areaId: 236, areaName: "主机游戏", parentAreaId: 6, parentAreaName: "单机游戏" };
  const room = { roomId: 23456789, title: "", ...area, isLive: false, userName: "测试主播", followerCount: 4321 };
  const wait = (ms) => new Promise((done) => setTimeout(done, ms));
  // What Bilibili answers next; the check changes it.
  window.bilibili = {
    cover: null, coverFailure: null, coverDelayMs: 0, uploads: [], startFailure: null, starts: 0, isFaceChecked: false,
  };
  const answers = {
    login_status: () => ({ loggedIn: true, uid: "10086" }),
    room_info: () => room,
    area_list: () => [{ id: 6, name: "单机游戏", areas: [{ id: 236, name: "主机游戏" }] }],
    cover_info: () => {
      if (!window.bilibili.cover) throw { code: "network", message: "no answer" };
      return window.bilibili.cover;
    },
    cover_update: async ({ image: picture }) => {
      const { uploads, coverDelayMs, coverFailure, cover } = window.bilibili;
      uploads.push(picture);
      await wait(coverDelayMs);
      if (coverFailure) throw coverFailure;
      return cover;
    },
    live_face_auth_done: () => window.bilibili.isFaceChecked,
    live_start: () => {
      window.bilibili.starts += 1;
      if (window.bilibili.startFailure) throw window.bilibili.startFailure;
      room.isLive = true;
      return { server: `rtmp://127.0.0.1:${linePort}/live`, key };
    },
    live_stop: () => {
      room.isLive = false;
      return null;
    },
    live_update_title: () => null,
    danmaku_connect: () => null,
    danmaku_disconnect: () => null,
    // The system's file dialog cannot be used from here.
    "plugin:dialog|open": () => image,
  };
  const realFetch = window.fetch;
  window.fetch = (input, init) => {
    const path = /^https?:\/\/ipc\.localhost\/([^/?]+)$/.exec(String(input))?.[1];
    const command = path && decodeURIComponent(path);
    const answer = command && Object.hasOwn(answers, command) ? answers[command] : null;
    if (!answer) return realFetch(input, init);
    const respond = (value, outcome) =>
      new Response(JSON.stringify(value), { headers: { "Content-Type": "application/json", "Tauri-Response": outcome } });
    const run = async () => answer(typeof init?.body === "string" ? JSON.parse(init.body) : {});
    return run().then((value) => respond(value, "ok"), (failure) => respond(failure, "error"));
  };
  // Counts what the preview really paints.
  window.paintedPreviews = 0;
  const { drawImage } = CanvasRenderingContext2D.prototype;
  CanvasRenderingContext2D.prototype.drawImage = function (...values) {
    window.paintedPreviews += 1;
    return drawImage.apply(this, values);
  };
}

async function appProcesses() {
  const script = `
    $all = Get-CimInstance Win32_Process
    $root = ($all | Where-Object Name -eq 'streamerpal.exe' | Select-Object -First 1).ProcessId
    $ids = @($root)
    do { $n = $ids.Count; $ids = @($ids + ($all | Where-Object { $ids -contains $_.ParentProcessId }).ProcessId | Select-Object -Unique) } while ($ids.Count -gt $n)
    Get-Process -Id $ids -ErrorAction SilentlyContinue | ForEach-Object {
      [pscustomobject]@{ own = $_.Id -eq $root; cpu = $_.TotalProcessorTime.TotalSeconds; mb = [math]::Round($_.PrivateMemorySize64 / 1MB); handles = $_.HandleCount }
    } | ConvertTo-Json -Compress`;
  const list = [JSON.parse(await powershell(script))].flat();
  const own = list.find((process) => process.own);
  return {
    at: performance.now() / 1000,
    cpu: list.reduce((sum, process) => sum + process.cpu, 0),
    ownCpu: own.cpu,
    ownMb: own.mb,
    allMb: list.reduce((sum, process) => sum + process.mb, 0),
    ownHandles: own.handles,
  };
}

const SHOW_MINIMIZED = 6;
const SHOW_RESTORED = 9;
async function showWindow(title, how) {
  const script = `
    Add-Type -Namespace Check -Name Window -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int how); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(IntPtr kind, string title);'
    [Check.Window]::ShowWindow([Check.Window]::FindWindow([IntPtr]::Zero, '${title}'), ${how})`;
  await powershell(script);
}
const showCheckPage = (how) => showWindow("StreamerPal check page", how);

function load(before, after) {
  const cores = Number(process.env.NUMBER_OF_PROCESSORS);
  const percent = (a, b) => Number((((b - a) / (after.at - before.at) / cores) * 100).toFixed(1));
  return { all: percent(before.cpu, after.cpu), withoutPage: percent(before.ownCpu, after.ownCpu), cores };
}

async function connect() {
  for (let attempt = 0; attempt < 60; attempt += 1) {
    const browser = await chromium.connectOverCDP(`http://127.0.0.1:${DEBUG_PORT}`).catch(() => null);
    const page = browser?.contexts()[0]?.pages().find((candidate) => candidate.url().includes("tauri.localhost"));
    if (page) return page;
    await browser?.close();
    await sleep(500);
  }
  console.log(await fetch(`http://127.0.0.1:${DEBUG_PORT}/json/list`).then((answer) => answer.text(), String));
  const script = `
    Get-CimInstance Win32_Process | Where-Object Name -match 'streamerpal|webview' | Select-Object ProcessId, Name, CommandLine | Format-List
    Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Level = 1, 2 } -MaxEvents 5 -ErrorAction SilentlyContinue | Format-List TimeCreated, Message
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $size = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = New-Object System.Drawing.Bitmap $size.Width, $size.Height
    [System.Drawing.Graphics]::FromImage($picture).CopyFromScreen(0, 0, 0, 0, $picture.Size)
    $picture.Save('${resolve(out).replaceAll("\\", "/")}/desktop.png')`;
  console.log(await powershell(script));
  throw new Error("the app did not open its window");
}

/** What the version before scenes saved: chat at the left, no goal. */
function writeFormerSettings() {
  const place = (x, y, width, height, isOn) => ({ isOn, x, y, width, height });
  const layout = {
    fontSize: 26,
    chat: place(0.05, 0.3, 0.26, 0.5, true),
    alerts: place(0.3, 0.05, 0.4, 0.24, true),
    goal: place(0.02, 0.86, 0.4, 0.12, false),
  };
  const folder = `${process.env.APPDATA}/com.jo9900.danmate`;
  mkdirSync(folder, { recursive: true });
  writeFileSync(`${folder}/settings.json`, JSON.stringify({ "broadcast.layout": layout }));
}

const pageErrors = [];
async function openApp() {
  spawn(app, [], { stdio: "ignore" });
  const opened = await connect();
  opened.on("pageerror", (error) => pageErrors.push(String(error)));
  opened.on("console", (message) => message.type() === "error" && pageErrors.push(message.text()));
  opened.setDefaultTimeout(20_000);
  const image = resolve("src-tauri/icons/icon.png");
  await opened.addInitScript(answerForBilibili, { linePort: LINE_PORT, key: KEY, image });
  await opened.evaluate(() => localStorage.setItem("danmate.language", "zh-CN"));
  await opened.reload();
  return opened;
}
async function closeApp() {
  await powershell("taskkill /IM streamerpal.exe; Start-Sleep 3; taskkill /F /IM streamerpal.exe 2>$null; Start-Sleep 2; exit 0");
}

writeFormerSettings();
let page = await openApp();

let shots = 0;
const shot = async (name) => {
  shots += 1;
  await page.screenshot({ path: `${out}/ui-${String(shots).padStart(2, "0")}-${name}.png` });
};
const button = (name) => page.getByRole("button", { name, exact: true });
const status = () => page.evaluate(() => window.__TAURI_INTERNALS__.invoke("broadcast_status"));
/** Waits for a status; returns it with how long it took, or null. */
async function until(test, seconds) {
  const start = performance.now();
  while (performance.now() - start < seconds * 1000) {
    const now = await status();
    if (now && test(now)) return { ...now, afterMs: Math.round(performance.now() - start) };
    await sleep(100);
  }
  return null;
}
/** The page reads the meters too, so one reading alone can miss a sound. */
async function loudestPeaks() {
  const peaks = {};
  for (let reading = 0; reading < 40; reading += 1) {
    (await status()).sounds.forEach(({ state, peak }, index) => {
      peaks[index] = { state, peak: Math.max(peaks[index]?.peak ?? 0, peak) };
    });
    await sleep(50);
  }
  return peaks;
}
const summary = ({ encoder, outlet, mixPeak, soundBreaks, parts }) => ({ parts, mixPeak, soundBreaks, encoder, outlet });

/** The check page is the first thing in the picture. */
const pageIs = (state) => (now) => now.parts[0]?.state === state;
const allShow = (count) => (now) => now.parts.length === count && now.parts.every((part) => part.state === "showing");
const frame = (kind) => page.locator(`[data-item="${kind}"]`);
/** Frames as shares of the picture, in percent. */
async function places() {
  return page.evaluate(() => {
    const picture = document.querySelector("[data-picture]").getBoundingClientRect();
    const percent = (part, whole) => Math.round((part / whole) * 1000) / 10;
    return [...document.querySelectorAll("[data-item]")].map((element) => {
      const box = element.getBoundingClientRect();
      return [
        element.dataset.item,
        percent(box.x - picture.x, picture.width),
        percent(box.y - picture.y, picture.height),
        percent(box.width, picture.width),
        percent(box.height, picture.height),
      ];
    });
  });
}
async function drag(target, dx, dy) {
  const box = await target.boundingBox();
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + dx, y + dy, { steps: 6 });
  await page.mouse.up();
}
async function previewsPerSecond() {
  const before = await page.evaluate(() => window.paintedPreviews);
  await sleep(4000);
  return ((await page.evaluate(() => window.paintedPreviews)) - before) / 4;
}

let failure = null;
try {
  await button("开播").click();
  await page.getByText("这个场景还没有画面").waitFor();
  await shot("first-time");
  expect("start is locked without a picture", await button("开始直播").isDisabled());

  const former = Object.fromEntries((await places()).map(([kind, ...place]) => [kind, place]));
  expect("the layout from before is the first scene", former.chat?.[0] === 5 && former.alerts && !former.goal, former);

  await button("选择画面").click();
  await page.getByRole("button", { name: /StreamerPal check page/ }).waitFor();
  await shot("pick-picture");
  await page.getByRole("button", { name: /StreamerPal check page/ }).click();
  report("picture showing", (await until(pageIs("showing"), 10))?.afterMs ?? "never");
  await sleep(1000);
  const preview = await page.evaluate(() => {
    const canvas = document.querySelector("[data-picture] canvas");
    return { pixels: canvas.width, shown: Math.round(canvas.getBoundingClientRect().width * devicePixelRatio) };
  });
  expect("the preview has every pixel it is shown with", Math.abs(preview.pixels - preview.shown) < 4, preview);
  report("previews a second", await previewsPerSecond());

  await frame("chat").click();
  const from = (await places()).find(([kind]) => kind === "chat");
  await drag(frame("chat"), 60, -20);
  const to = (await places()).find(([kind]) => kind === "chat");
  expect("a widget can be dragged", to[1] - from[1] > 3 && from[2] - to[2] > 1, { from, to });
  for (let index = 0; index < 3; index += 1) {
    await button("发一条测试提醒").click();
    await sleep(400);
  }
  await sleep(600);
  await shot("widgets");

  await button("添加来源").click();
  await button("图片").click();
  await frame("image").waitFor();
  await drag(frame("image"), -120, 60);
  await button("添加来源").click();
  await button("文字").click();
  await page.getByRole("textbox", { name: "文字内容" }).fill("今晚打到通关 Good evening");
  await until(allShow(3), 10);
  await sleep(500);
  await drag(page.locator("[data-corner=se]"), 60, 30);
  await drag(frame("text"), -40, 90);
  await sleep(600);
  await shot("image-and-text");

  await button("管理场景").click();
  await button("新建场景").click();
  await page.getByRole("textbox", { name: "场景名称" }).nth(1).fill("马上回来");
  await page.keyboard.press("Enter");
  await shot("scenes");
  await button("关闭").click();
  await button("马上回来").click();
  await page.getByText("这个场景还没有画面").waitFor();
  await button("选择画面").click();
  await page.getByRole("button", { name: /^屏幕 1/ }).click();
  await button("添加来源").click();
  await page.getByRole("button", { name: /StreamerPal check page/ }).click();
  report("second scene showing after ms", (await until(allShow(2), 10))?.afterMs ?? "never");
  await sleep(1000);
  await shot("second-scene");
  const second = await places();
  await button("场景 1").click();
  await until(allShow(3), 10);
  await sleep(600);
  const first = await places();

  await closeApp();
  page = await openApp();
  await button("开播").click();
  report("after starting again all is showing after ms", (await until(allShow(3), 20))?.afterMs ?? "never");
  await sleep(1000);
  const firstAgain = await places();
  await shot("started-again");
  await button("马上回来").click();
  await until(allShow(2), 10);
  await sleep(600);
  const secondAgain = await places();
  const isSame = (one, other) => JSON.stringify(one) === JSON.stringify(other);
  expect("everything is where it was after starting again", isSame(first, firstAgain) && isSame(second, secondAgain), {
    first, firstAgain, second, secondAgain,
  });
  await button("场景 1").click();

  await page.getByRole("tab", { name: "声音" }).click();
  await button("添加声音").click();
  await page.getByText("正在出声的程序").waitFor();
  await sleep(1500);
  await shot("add-sound");
  await page.getByRole("button", { name: /msedge\.exe/ }).first().click();
  await page.getByRole("button", { name: /CABLE Output/ }).first().click();
  await button("关闭").click();
  await sleep(2500);
  await shot("picture-and-sound");
  expect("warns about the virtual sound card", await page.getByText("观众会听到两遍").isVisible());
  report("loudest peaks before live", await loudestPeaks());
  await page.getByRole("button", { name: /^静音 CABLE/ }).click();

  await page.getByPlaceholder("给这场直播起个标题").fill("本机测试");
  await page.getByRole("switch", { name: /开播后打开悬浮窗/ }).click().catch(() => undefined);
  await button("720p").click();
  await button("30 帧").click();
  await shot("ready");
  await checkRoom({ page, out, button, shot, expect });

  let server = startServer("app-main");
  await sleep(1000);
  await startAfterFaceCheck({ page, button });
  const live = await until((now) => now.outlet?.state === "live", 20);
  report("live after ms", live?.afterMs ?? "never");
  await sleep(10_000);
  const before = await appProcesses();
  await sleep(20_000);
  report("load while the page is open, percent of all cores", load(before, await appProcesses()));
  report("while live", summary(await status()));
  await shot("live");
  const text = await page.evaluate(() => document.body.innerText);
  expect("the stream key is not on the page", !text.includes(KEY) && !text.includes("rtmp://"));

  report("previews a second while live", await previewsPerSecond());

  const beforeChanges = await status();
  const changes = [];
  for (let change = 0; change < 10; change += 1) {
    const isSecond = change % 2 === 0;
    await button(isSecond ? "马上回来" : "场景 1").click();
    changes.push((await until(allShow(isSecond ? 2 : 3), 5))?.afterMs ?? "never");
    if (change === 0) {
      await sleep(500);
      await shot("second-scene-live");
    }
    await sleep(1500);
  }
  const afterChanges = await status();
  const grown = (read) => read(afterChanges) - read(beforeChanges);
  const breaks = {
    reconnects: grown((now) => now.outlet.reconnects),
    skipped: grown((now) => now.outlet.skipped),
    soundBreaks: grown((now) => now.soundBreaks),
  };
  expect("changing scenes ten times breaks nothing", Object.values(breaks).every((count) => count === 0), {
    ...breaks, changes, dropped: grown((now) => now.encoder.dropped), worstDelayMs: afterChanges.outlet.worstDelayMs,
  });

  await page.getByRole("tab", { name: "画面" }).click();
  await frame("text").click();
  await page.keyboard.press("Delete");
  await page.getByText(/^正在直播，删除/).waitFor();
  await shot("asks-before-deleting");
  await button("保留").click();
  expect("deleting asks first while live", (await frame("text").count()) === 1);
  await frame("text").click();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Control+z");
  const undone = (await places()).find(([kind]) => kind === "text");
  expect("undo puts it back", isSame(undone, first.find(([kind]) => kind === "text")), undone);

  await showWindow("StreamerPal", SHOW_MINIMIZED);
  await sleep(1000);
  const hiddenFrom = await appProcesses();
  const hiddenPreviews = await previewsPerSecond();
  await sleep(6000);
  expect("no preview while minimized", hiddenPreviews === 0, hiddenPreviews);
  report("load while minimized, percent of all cores", load(hiddenFrom, await appProcesses()));
  await showWindow("StreamerPal", SHOW_RESTORED);
  await sleep(1000);

  await showCheckPage(SHOW_MINIMIZED);
  report("noticed the minimized window after ms", (await until(pageIs("minimized"), 10))?.afterMs ?? "never");
  await sleep(600);
  await shot("window-minimized");
  await showCheckPage(SHOW_RESTORED);
  report("picture back after ms", (await until(pageIs("showing"), 10))?.afterMs ?? "never");

  line.cut();
  report("noticed the cut after ms", (await until((now) => now.outlet?.state === "reconnecting", 15))?.afterMs ?? "never");
  await sleep(600);
  await shot("reconnecting");
  await server.finish();
  server = startServer("app-again");
  await sleep(2000);
  line.isDown = false;
  report("live again after ms", (await until((now) => now.outlet?.state === "live", 30))?.afterMs ?? "never");

  await sleep(5000);
  // The check page needs about 0.9 Mbps.
  line.bytesPerSecond = 87_500;
  const lowered = await until((now) => now.outlet?.targetKbps < 3000, 60);
  expect("bitrate goes down on a 0.7 Mbps line", lowered, lowered?.afterMs);
  await sleep(30_000);
  report("after 30 s on that line", (await status()).outlet);
  await shot("slow-network");
  line.bytesPerSecond = Infinity;
  report("bitrate recovered after ms", (await until((now) => now.outlet?.targetKbps >= 2900, 240))?.afterMs ?? "never");

  await button("直播间").click();
  const start = await appProcesses();
  const samples = [];
  for (let minute = 0; minute < Number(longMinutes); minute += 1) {
    await sleep(60_000);
    const { ownMb, allMb, ownHandles } = await appProcesses();
    const { outlet, soundBreaks, encoder } = await status();
    samples.push({ ownMb, allMb, ownHandles, delayMs: outlet.delayMs, worstMs: outlet.worstDelayMs, dropped: encoder.dropped, skipped: outlet.skipped, soundBreaks });
  }
  report("long broadcast, one line a minute", samples);
  report("load with another page open, percent of all cores", load(start, await appProcesses()));

  await button("开播").click();
  // Like a game that takes the whole processor.
  const quiet = await status();
  const busy = Array.from({ length: Number(process.env.NUMBER_OF_PROCESSORS) }, () => spawn(process.execPath, ["-e", "for (;;) {}"]));
  await sleep(30_000);
  const loaded = await status();
  for (const program of busy) program.kill();
  report("30 s with a busy processor", {
    pictures: loaded.encoder.encoded - quiet.encoder.encoded,
    dropped: loaded.encoder.dropped - quiet.encoder.dropped,
    soundBreaks: loaded.soundBreaks - quiet.soundBreaks,
    delayMs: loaded.outlet.delayMs,
    worstMs: loaded.outlet.worstDelayMs,
  });

  await powershell("Get-Process msedge | Where-Object MainWindowTitle -like '*StreamerPal check page*' | ForEach-Object { $_.CloseMainWindow() }");
  const gone = await until(pageIs("gone"), 15);
  expect("noticed the closed window", gone, gone?.afterMs);
  await sleep(2500);
  await shot("window-closed");
  report("sounds after the program ended", (await status()).sounds);

  await button("下播").click();
  await button("确定下播").click();
  await button("开始直播").waitFor();
  await sleep(1000);
  expect("nothing is sent after stopping", (await status())?.outlet == null);
  await shot("stopped");
  await server.finish();
} catch (error) {
  failure = error;
  await shot("failure").catch(() => undefined);
  report("last status", await status().catch(() => null));
  console.log(await page.evaluate(() => document.body.innerText).catch(() => ""));
}
await page.evaluate((path) => window.__TAURI_INTERNALS__.invoke("logs_export", { path }), `${resolve(out)}/streamerpal.log`).catch(() => undefined);
expect("the stream key is not in the log", !readFileSync(`${out}/streamerpal.log`, "utf8").includes(KEY));
report("page errors", pageErrors);
writeFileSync(`${out}/app-results.json`, JSON.stringify(results, null, 2));
if (failure) console.error(failure);
process.exit(failure || results.some(({ value }) => value?.ok === false) ? 1 : 0);
