import { describe, expect, it } from "vitest";

type LocaleTree = { [key: string]: string | LocaleTree };

const modules = import.meta.glob<LocaleTree>("./locales/*/*.json", { eager: true, import: "default" });
const LANGUAGES = ["zh-CN", "zh-TW"];

function keysOf(tree: LocaleTree, prefix = ""): string[] {
  return Object.entries(tree).flatMap(([key, value]) =>
    typeof value === "string" ? [`${prefix}${key}`] : keysOf(value, `${prefix}${key}.`),
  );
}

function namespacesOf(language: string): Record<string, LocaleTree> {
  const namespaces: Record<string, LocaleTree> = {};
  for (const [path, content] of Object.entries(modules)) {
    const match = /\.\/locales\/([^/]+)\/([^/]+)\.json$/.exec(path);
    if (match && match[1] === language) namespaces[match[2]] = content;
  }
  return namespaces;
}

function placeholdersOf(text: string): string[] {
  return (text.match(/\{\{\w+\}\}/g) ?? []).sort();
}

function lookup(tree: LocaleTree, key: string): string {
  const value = key.split(".").reduce<string | LocaleTree>((node, part) => (node as LocaleTree)[part], tree);
  return value as string;
}

describe("locale files", () => {
  const [simplified, traditional] = LANGUAGES.map(namespacesOf);

  it("have the same namespaces in both languages", () => {
    expect(Object.keys(traditional).sort()).toEqual(Object.keys(simplified).sort());
  });

  it.each(Object.keys(simplified))("namespace %s has the same keys and placeholders in both languages", (namespace) => {
    const keys = keysOf(simplified[namespace]).sort();
    expect(keysOf(traditional[namespace]).sort()).toEqual(keys);
    for (const key of keys) {
      const simplifiedText = lookup(simplified[namespace], key);
      const traditionalText = lookup(traditional[namespace], key);
      expect(traditionalText.length, `${namespace}:${key}`).toBeGreaterThan(0);
      expect(placeholdersOf(traditionalText), `${namespace}:${key}`).toEqual(placeholdersOf(simplifiedText));
    }
  });
});
