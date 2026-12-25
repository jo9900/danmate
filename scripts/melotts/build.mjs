// Builds the MeloTTS speech program and puts it where the installer build looks for it.
//
//   node scripts/melotts/build.mjs
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
const source = `${root}tools/melotts-bridge`;
const target = `${root}src-tauri/binaries`;

const host = /^host: (.+)$/m.exec(execFileSync("rustc", ["-vV"], { encoding: "utf8" }))[1];
const extension = host.includes("windows") ? ".exe" : "";

// Run inside its folder: the build settings there keep it free of extra Windows libraries.
execFileSync("cargo", ["build", "--release", "--locked"], { cwd: source, stdio: "inherit" });
mkdirSync(target, { recursive: true });
copyFileSync(`${source}/target/release/melotts-bridge${extension}`, `${target}/melotts-bridge-${host}${extension}`);
