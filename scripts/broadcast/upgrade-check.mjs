// Leaves settings behind in the former version, or looks for them in the new one:
//   node upgrade-check.mjs <write|read>
import { chromium } from "playwright-core";

const KEY = "ttsUpgradeCheck";
const ACCOUNT = "tts.upgradeCheck";

async function connect() {
  for (let attempt = 0; attempt < 60; attempt += 1) {
    const browser = await chromium.connectOverCDP("http://127.0.0.1:9222").catch(() => null);
    const page = browser?.contexts()[0]?.pages().find((candidate) => candidate.url().includes("tauri.localhost"));
    if (page) return page;
    await browser?.close();
    await new Promise((resolve) => setTimeout(resolve, 500));
  }
  throw new Error("the app did not open its window");
}

const page = await connect();
if (process.argv[2] === "write") {
  await page.evaluate(
    async ([key, account]) => {
      const { invoke } = window.__TAURI_INTERNALS__;
      const rid = await invoke("plugin:store|load", { path: "settings.json", options: {} });
      await invoke("plugin:store|set", { rid, key, value: "kept" });
      await invoke("plugin:store|save", { rid });
      await invoke("secret_set", { account, value: "not-a-real-key" });
      localStorage.setItem("danmate.language", "zh-TW");
    },
    [KEY, ACCOUNT],
  );
  // The browser part writes its own storage a little later.
  await new Promise((resolve) => setTimeout(resolve, 8000));
} else {
  const found = await page.evaluate(
    async ([key, account]) => {
      const { invoke } = window.__TAURI_INTERNALS__;
      const rid = await invoke("plugin:store|load", { path: "settings.json", options: {} });
      const [value] = await invoke("plugin:store|get", { rid, key });
      const hasSecret = await invoke("secret_has", { account });
      return { value, hasSecret, language: localStorage.getItem("danmate.language"), title: document.title };
    },
    [KEY, ACCOUNT],
  );
  await page.screenshot({ path: "artifacts/after-upgrade.png" });
  console.log("RESULT upgrade", JSON.stringify(found));
  if (found.value !== "kept" || !found.hasSecret || found.language !== "zh-TW") process.exit(1);
}
process.exit(0);
