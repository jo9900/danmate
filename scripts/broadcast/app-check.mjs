// Drives the installed app like a streamer would: picks a window, adds sounds, places the
// widgets, goes live to a server on this machine, loses the network, and stops. Only the calls
// to Bilibili are answered here instead of by the app.
//
//   node app-check.mjs <path to StreamerPal.exe> <output folder> <minutes of the long broadcast>
import { execFile, spawn } from "node:child_process";
import { createWriteStream, readFileSync, writeFileSync } from "node:fs";
import net from "node:net";
import { resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { promisify } from "node:util";
import { chromium } from "playwright-core";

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
function answerForBilibili({ linePort, key }) {
  const area = { areaId: 236, areaName: "主机游戏", parentAreaId: 6, parentAreaName: "单机游戏" };
  const room = { roomId: 23456789, title: "", ...area, isLive: false, userName: "测试主播", followerCount: 4321 };
  const answers = {
    login_status: () => ({ loggedIn: true, uid: "10086" }),
    room_info: () => room,
    area_list: () => [{ id: 6, name: "单机游戏", areas: [{ id: 236, name: "主机游戏" }] }],
    live_start: () => {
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
  };
  const realFetch = window.fetch;
  window.fetch = (input, init) => {
    const command = /^https?:\/\/ipc\.localhost\/(\w+)$/.exec(String(input))?.[1];
    const answer = command && Object.hasOwn(answers, command) ? answers[command] : null;
    if (!answer) return realFetch(input, init);
    const headers = { "Content-Type": "application/json", "Tauri-Response": "ok" };
    return Promise.resolve(new Response(JSON.stringify(answer()), { headers }));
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
async function showCheckPage(how) {
  const script = `
    Add-Type -Namespace Check -Name Window -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int how);'
    Get-Process msedge | Where-Object MainWindowTitle -like '*StreamerPal check page*' | ForEach-Object { [Check.Window]::ShowWindow($_.MainWindowHandle, ${how}) }`;
  await powershell(script);
}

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

spawn(app, [], { stdio: "ignore" });
const page = await connect();
const pageErrors = [];
page.on("pageerror", (error) => pageErrors.push(String(error)));
page.on("console", (message) => message.type() === "error" && pageErrors.push(message.text()));
page.setDefaultTimeout(20_000);
await page.addInitScript(answerForBilibili, { linePort: LINE_PORT, key: KEY });
await page.evaluate(() => localStorage.setItem("danmate.language", "zh-CN"));
await page.reload();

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
const summary = ({ encoder, outlet, mixPeak, soundBreaks, picture }) => ({ picture, mixPeak, soundBreaks, encoder, outlet });

let failure = null;
try {
  await button("开播").click();
  await page.getByText("还没有选要直播的画面").waitFor();
  await shot("first-time");
  expect("start is locked without a picture", await button("开始直播").isDisabled());

  await button("选择画面").click();
  await page.getByRole("button", { name: /StreamerPal check page/ }).waitFor();
  await shot("pick-picture");
  await page.getByRole("button", { name: /StreamerPal check page/ }).click();
  report("picture showing", (await until((now) => now.picture === "showing", 10))?.afterMs ?? "never");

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

  await page.getByRole("tab", { name: "画面上的弹幕和提醒" }).click();
  const frame = page.getByRole("group", { name: /^弹幕框/ });
  const from = await frame.boundingBox();
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(from.x + from.width / 2 - 60, from.y + from.height / 2 - 20, { steps: 6 });
  await page.mouse.up();
  const to = await frame.boundingBox();
  expect("a widget can be dragged", Math.abs(from.x - 60 - to.x) < 4, { from: Math.round(from.x), to: Math.round(to.x) });
  for (let index = 0; index < 3; index += 1) {
    await button("发一条测试提醒").click();
    await sleep(400);
  }
  await sleep(600);
  await shot("widgets");
  await page.getByRole("tab", { name: "声音" }).click();

  await page.getByPlaceholder("给这场直播起个标题").fill("本机测试");
  await page.getByRole("switch", { name: /开播后打开悬浮窗/ }).click().catch(() => undefined);
  await button("720p").click();
  await button("30 帧").click();
  await shot("ready");

  let server = startServer("app-main");
  await sleep(1000);
  await button("开始直播").click();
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

  await showCheckPage(SHOW_MINIMIZED);
  report("noticed the minimized window after ms", (await until((now) => now.picture === "minimized", 10))?.afterMs ?? "never");
  await sleep(600);
  await shot("window-minimized");
  await showCheckPage(SHOW_RESTORED);
  report("picture back after ms", (await until((now) => now.picture === "showing", 10))?.afterMs ?? "never");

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
  const gone = await until((now) => now.picture === "gone", 15);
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
