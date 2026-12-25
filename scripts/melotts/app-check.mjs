// Drives the installed app: downloads the local voice, tries it, uses it, and then ends the app
// and the voice in every way that happens to a user.
//
//   node app-check.mjs <path to streamerpal.exe> <output folder> <folder with the voice> <id of the program on port 9880>
import { execFile, spawn } from "node:child_process";
import { copyFileSync, mkdirSync, truncateSync, writeFileSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";
import { promisify } from "node:util";
import { chromium } from "playwright-core";

const [app, out, voiceFolder, manualId] = process.argv.slice(2);
// Also in app-check.ps1.
const DEBUG_PORT = 9222;
const results = [];

function report(name, value) {
  results.push({ name, value });
  console.log(`RESULT ${name} ${JSON.stringify(value)}`);
}

function expect(name, isTrue, detail) {
  report(name, { ok: Boolean(isTrue), ...(detail === undefined ? {} : { detail }) });
}

async function powershell(script) {
  const { stdout } = await promisify(execFile)("powershell", ["-NoProfile", "-Command", script]);
  return stdout.trim();
}

/** The speech programs the app started, without the one started by hand. */
async function voices() {
  const text = await powershell(`
    @(Get-Process melotts-bridge -ErrorAction SilentlyContinue | ForEach-Object {
      [pscustomobject]@{
        id = $_.Id; priority = "$($_.PriorityClass)"; mb = [math]::Round($_.WorkingSet64 / 1MB); window = [int]$_.MainWindowHandle
        ports = @(Get-NetTCPConnection -OwningProcess $_.Id -ErrorAction SilentlyContinue).Count
      }
    }) | ConvertTo-Json -Compress`);
  return text === "" ? [] : [JSON.parse(text)].flat();
}

async function waitFor(test, seconds) {
  const start = performance.now();
  while (performance.now() - start < seconds * 1000) {
    const found = await test();
    if (found) return { found, afterMs: Math.round(performance.now() - start) };
    await sleep(100);
  }
  return null;
}

const noVoice = (seconds) => waitFor(async () => (await voices()).length === 0, seconds);

async function openApp() {
  spawn(app, [], { stdio: "ignore", detached: true }).unref();
  const opened = await waitFor(async () => {
    const browser = await chromium.connectOverCDP(`http://127.0.0.1:${DEBUG_PORT}`).catch(() => null);
    const page = browser?.contexts()[0]?.pages().find((candidate) => candidate.url().includes("tauri.localhost"));
    if (!page) await browser?.close();
    return page;
  }, 40);
  if (!opened) throw new Error("the app did not open its window");
  opened.found.setDefaultTimeout(20_000);
  return opened.found;
}

let page = await openApp();
await page.evaluate(() => localStorage.setItem("danmate.language", "zh-CN"));
await page.reload();

let shots = 0;
const shot = async (name) => {
  shots += 1;
  await page.screenshot({ path: `${out}/melotts-${String(shots).padStart(2, "0")}-${name}.png` });
};
const button = (name) => page.getByRole("button", { name, exact: true });
const invoke = (command, args) =>
  page.evaluate(([name, values]) => window.__TAURI_INTERNALS__.invoke(name, values), [command, args]);
const state = async (wanted, seconds) => {
  const reached = await waitFor(async () => (await invoke("melotts_status")).state === wanted, seconds);
  return reached?.afterMs ?? null;
};
/** The first progress a download reports. Asks from inside the page, because the rest can arrive within a second. */
const firstProgress = () =>
  page.evaluate(async () => {
    const start = performance.now();
    while (performance.now() - start < 20_000) {
      const { received } = await window.__TAURI_INTERNALS__.invoke("melotts_status");
      if (received > 0) return received;
      await new Promise((resolve) => setTimeout(resolve, 20));
    }
    return null;
  });
/** What the read-aloud engine asks for. */
const speak = (text) =>
  page.evaluate(async (line) => {
    const start = performance.now();
    const request = { provider: "melotts", text: line, voice: "", speed: 1 };
    const answer = await window.__TAURI_INTERNALS__.invoke("tts_synthesize", { request }).then(
      (audio) => ({ bytes: audio.byteLength }),
      (error) => ({ error: error.code }),
    );
    return { ...answer, ms: Math.round(performance.now() - start) };
  }, text);
const openVoicePage = async () => {
  await button("朗读").click();
  await page.getByRole("button", { name: /MeloTTS/ }).click();
};
const useVoice = async (name) => {
  await page.getByRole("button", { name }).click();
  await button("保存并使用").click();
  await page.getByText(/^已保存，现在用/).waitFor();
};
const closeWindow = () => powershell("Get-Process streamerpal | ForEach-Object { [void]$_.CloseMainWindow() }");
const appIsGone = () => waitFor(async () => (await powershell("@(Get-Process streamerpal -ErrorAction SilentlyContinue).Count")) === "0", 15);

let failure = null;
try {
  const manualPorts = await waitFor(
    async () => (await powershell(`@(Get-NetTCPConnection -State Listen -LocalPort 9880 -OwningProcess ${manualId} -ErrorAction SilentlyContinue).Count`)) !== "0",
    30,
  );
  expect("port 9880 is taken by another program", manualPorts);

  await openVoicePage();
  expect("not downloaded at first", await page.getByText("还没下载").isVisible());
  expect("nothing runs before the download", (await voices()).length === 0);
  await shot("missing");
  await button("试听").click();
  await page.getByText("试听失败：请先下载声音").waitFor();

  const photo = `${out}/not-a-voice.zip`;
  writeFileSync(photo, "hello, this is not an archive");
  await invoke("melotts_install_from", { path: photo });
  await page.getByText(/没有 MeloTTS 的声音文件/).waitFor();
  const broken = `${process.env.RUNNER_TEMP}/broken/model`;
  mkdirSync(broken, { recursive: true });
  for (const name of ["model.onnx", "lexicon.txt", "tokens.txt", "phone.fst", "date.fst", "number.fst", "new_heteronym.fst"]) {
    copyFileSync(`${voiceFolder}/model/${name}`, `${broken}/${name}`);
  }
  truncateSync(`${broken}/model.onnx`, 170_000_000);
  await invoke("melotts_install_from", { path: `${process.env.RUNNER_TEMP}/broken` });
  await page.getByText(/没有安装/).waitFor();
  expect("damaged files are not run", (await voices()).length === 0);
  await shot("damaged");

  await button("下载").click();
  await page.getByRole("progressbar").waitFor();
  // Far enough to tell continuing from starting over, with enough left to see it continue.
  const partly = await waitFor(async () => {
    const status = await invoke("melotts_status");
    return status.received > status.total / 3 ? status.received : null;
  }, 120);
  const received = partly?.found;
  await button("先不下载了").click();
  const cancelled = await state("missing", 5);
  const continuing = firstProgress();
  await button("下载").click();
  const continued = await continuing;
  expect("a cancelled download continues where it stopped", received && continued >= received, { cancelled, received, continued });
  await shot("downloading");
  report("downloaded, installed and running after ms", await state("running", 240));
  await page.getByText("已启动，可以试听。").waitFor();

  const [first] = await voices();
  expect("runs without a window", first?.window === 0, first);
  expect("behind the game", first?.priority === "BelowNormal");
  expect("opens no port", first?.ports === 0);
  await button("试听").click();
  await page.getByText("正在试听…").waitFor();
  await page.getByText("正在试听…").waitFor({ state: "detached", timeout: 30_000 });
  expect("the preview played without an error", !(await page.getByText(/^试听失败/).isVisible()));
  await shot("preview-done");
  report("short line", await speak("主播晚上好，今天玩什么？"));
  report("40 characters", await speak("今天的直播也太好看了吧我从头看到尾一分钟都没有舍得离开明天还要接着来看主播打游戏"));
  report("only emoji", await speak("😀😀"));

  await page.getByRole("button", { name: /系统自带声音/ }).click();
  const closedAfterTrying = await noVoice(5);
  expect("ends when its settings are closed without choosing it", closedAfterTrying, closedAfterTrying?.afterMs);
  await useVoice(/MeloTTS/);
  await state("running", 30);
  await button("直播间").click();
  await sleep(1000);
  expect("keeps running on other pages once chosen", (await voices()).length === 1);

  const [before] = await voices();
  await powershell(`Stop-Process -Id ${before.id} -Force`);
  report("right after a crash", await speak("刚刚崩溃了"));
  const restarted = await waitFor(async () => (await voices()).some(({ id }) => id !== before.id), 15);
  report("running again after a crash, ms", await state("running", 30));
  expect("starts again after a crash", restarted, await speak("又回来了"));
  for (let crash = 0; crash < 3; crash += 1) {
    const victim = await waitFor(async () => (await voices())[0], 40);
    if (victim) await powershell(`Stop-Process -Id ${victim.found.id} -Force`);
    await sleep(500);
  }
  expect("gives up after repeated crashes", (await state("failed", 10)) !== null);
  await sleep(3000);
  expect("stays off after giving up", (await voices()).length === 0);
  await openVoicePage();
  await shot("failed");
  await button("重新启动").click();
  expect("can be started again by hand", (await state("running", 30)) !== null);

  await useVoice(/系统自带声音/);
  const switched = await noVoice(5);
  expect("ends when another voice is chosen", switched, switched?.afterMs);
  await useVoice(/MeloTTS/);
  await state("running", 30);

  await closeWindow();
  const closed = await appIsGone();
  const goneWithApp = await noVoice(5);
  expect("ends when the app is closed", closed && goneWithApp, { app: closed?.afterMs, voice: goneWithApp?.afterMs });

  page = await openApp();
  const automatic = await state("running", 40);
  expect("starts with the app, without opening its page", automatic !== null, automatic);
  await shot("started-with-app");

  const speaking = speak("今天的直播也太好看了吧我从头看到尾一分钟都没有舍得离开").catch(() => undefined);
  await powershell("Stop-Process -Name streamerpal -Force");
  const killed = await noVoice(5);
  expect("ends when the app is killed while it speaks", killed, killed?.afterMs);
  await speaking;

  page = await openApp();
  await sleep(300);
  await powershell("Stop-Process -Name streamerpal -Force");
  const killedEarly = await noVoice(5);
  expect("ends when the app is killed while it starts", killedEarly, killedEarly?.afterMs);

  page = await openApp();
  await state("running", 40);
  await openVoicePage();
  await button("删除声音文件").click();
  expect("the files can be removed while it runs", (await state("missing", 15)) !== null);
  expect("nothing runs after removing", (await voices()).length === 0);
  await shot("removed");
  await invoke("melotts_install_from", { path: `${voiceFolder}/MeloTTS.exe` });
  expect("installs from the program in a folder with a Chinese name", (await state("running", 60)) !== null, await speak("从文件夹安装好了"));
  await closeWindow();
  await appIsGone();
} catch (error) {
  failure = error;
  await shot("error").catch(() => undefined);
  console.log(await invoke("melotts_status").catch(String));
}

writeFileSync(`${out}/melotts-results.json`, JSON.stringify(results, null, 2));
if (failure) console.error(failure);
const failed = results.filter(({ value }) => value?.ok === false).map(({ name }) => name);
if (failed.length > 0) console.error(`FAILED: ${failed.join("; ")}`);
process.exit(failure || failed.length > 0 ? 1 : 0);
