import { describe, expect, it } from "vitest";
import zhCN from "../i18n/locales/zh-CN/common.json";
import zhTW from "../i18n/locales/zh-TW/common.json";
import { toCommandError } from "../services/commandError";
import { errorMessageKey, KNOWN_ERROR_CODES } from "./errorMessage";

/** Error codes listed in docs/architecture.md, sections A and B, plus the shared ones. */
const CONTRACT_CODES = [
  "network",
  "notLoggedIn",
  "loginExpired",
  "needFaceAuth",
  "areaNotAllowed",
  "rateLimited",
  "unexpected",
  "obsUnreachable",
  "obsAuthFailed",
  "obsNotConnected",
  "keychain",
];

const LOCALES: Record<string, Record<string, string>> = { "zh-CN": zhCN.errors, "zh-TW": zhTW.errors };

describe("error messages", () => {
  it("knows every code in the contract", () => {
    expect([...KNOWN_ERROR_CODES].sort()).toEqual([...CONTRACT_CODES].sort());
  });

  it.each(Object.keys(LOCALES))("has a message of its own for every code in %s", (language) => {
    const messages = LOCALES[language];
    for (const code of CONTRACT_CODES) {
      expect(messages[code], `${language} errors.${code}`).toBeTruthy();
    }
    expect(new Set(CONTRACT_CODES.map((code) => messages[code])).size).toBe(CONTRACT_CODES.length);
  });

  it("maps a known code to its own key and anything else to the fallback", () => {
    expect(errorMessageKey("rateLimited")).toBe("errors.rateLimited");
    expect(errorMessageKey("somethingNew")).toBe("errors.unexpected");
  });
});

describe("toCommandError", () => {
  it("passes a backend error through", () => {
    expect(toCommandError({ code: "needFaceAuth", detail: "https://example.invalid/verify" })).toEqual({
      code: "needFaceAuth",
      detail: "https://example.invalid/verify",
    });
    expect(toCommandError({ code: "network" })).toEqual({ code: "network" });
  });

  it("turns anything else into an unexpected error", () => {
    expect(toCommandError("boom")).toEqual({ code: "unexpected", detail: "boom" });
    expect(toCommandError(new Error("no ipc"))).toEqual({ code: "unexpected", detail: "no ipc" });
    expect(toCommandError(undefined)).toEqual({ code: "unexpected" });
    expect(toCommandError({ code: 42 })).toEqual({ code: "unexpected" });
  });
});
