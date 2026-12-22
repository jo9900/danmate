import { describe, expect, it } from "vitest";
import type { AreaGroup } from "../services/bilibili";
import { findArea, flattenAreas, rememberArea, searchAreas, type AreaChoice } from "./areas";

const GROUPS: AreaGroup[] = [
  { id: 1, name: "Console", areas: [{ id: 11, name: "Action" }, { id: 12, name: "Indie" }] },
  { id: 2, name: "Online", areas: [{ id: 21, name: "MOBA" }, { id: 22, name: "Other online" }] },
];
const AREAS = flattenAreas(GROUPS);
const byId = (id: number) => findArea(AREAS, id) as AreaChoice;

describe("flattenAreas", () => {
  it("attaches the group to each area", () => {
    expect(AREAS).toHaveLength(4);
    expect(AREAS[2]).toEqual({ id: 21, name: "MOBA", parentId: 2, parentName: "Online" });
  });
});

describe("searchAreas", () => {
  it("returns everything in list order for an empty query", () => {
    expect(searchAreas(AREAS, "  ", []).map((area) => area.id)).toEqual([11, 12, 21, 22]);
  });

  it("matches the area name or the group name, ignoring case", () => {
    expect(searchAreas(AREAS, "indie", []).map((area) => area.id)).toEqual([12]);
    expect(searchAreas(AREAS, "ONLINE", []).map((area) => area.id)).toEqual([21, 22]);
  });

  it("puts recently used areas first, in recency order", () => {
    const recents = [byId(22), byId(12)];
    expect(searchAreas(AREAS, "", recents).map((area) => area.id)).toEqual([22, 12, 11, 21]);
  });

  it("leaves out recent areas that do not match the query", () => {
    expect(searchAreas(AREAS, "online", [byId(12), byId(22)]).map((area) => area.id)).toEqual([22, 21]);
  });

  it("ignores recent areas that no longer exist", () => {
    const gone: AreaChoice = { id: 99, name: "Gone", parentId: 9, parentName: "Old" };
    expect(searchAreas(AREAS, "", [gone]).map((area) => area.id)).toEqual([11, 12, 21, 22]);
  });

  it("respects the limit", () => {
    expect(searchAreas(AREAS, "", [], 2)).toHaveLength(2);
  });
});

describe("rememberArea", () => {
  it("moves a used area to the front without duplicating it", () => {
    const recents = rememberArea([byId(11), byId(12)], byId(12));
    expect(recents.map((area) => area.id)).toEqual([12, 11]);
  });

  it("drops the oldest entry beyond the maximum", () => {
    const recents = rememberArea([byId(11), byId(12)], byId(21), 2);
    expect(recents.map((area) => area.id)).toEqual([21, 11]);
  });
});
