import type { AreaGroup } from "../services/bilibili";

/** A second-level area together with the group it belongs to. */
export interface AreaChoice {
  id: number;
  name: string;
  parentId: number;
  parentName: string;
}

export const MAX_RECENT_AREAS = 5;
const DEFAULT_SEARCH_LIMIT = 40;

export function flattenAreas(groups: readonly AreaGroup[]): AreaChoice[] {
  return groups.flatMap((group) =>
    group.areas.map((area) => ({ id: area.id, name: area.name, parentId: group.id, parentName: group.name })),
  );
}

function matchesQuery(area: AreaChoice, query: string): boolean {
  if (query.length === 0) return true;
  return area.name.toLowerCase().includes(query) || area.parentName.toLowerCase().includes(query);
}

/** Areas matching the query, recently used ones first, the rest in list order. */
export function searchAreas(
  areas: readonly AreaChoice[],
  query: string,
  recents: readonly AreaChoice[],
  limit: number = DEFAULT_SEARCH_LIMIT,
): AreaChoice[] {
  const normalizedQuery = query.trim().toLowerCase();
  const matches = areas.filter((area) => matchesQuery(area, normalizedQuery));
  const recentIds = recents.map((area) => area.id);
  const recentMatches = recentIds.flatMap((id) => matches.filter((area) => area.id === id));
  const otherMatches = matches.filter((area) => !recentIds.includes(area.id));
  return [...recentMatches, ...otherMatches].slice(0, limit);
}

/** Puts the area at the front of the recently used list, without duplicates. */
export function rememberArea(
  recents: readonly AreaChoice[],
  area: AreaChoice,
  max: number = MAX_RECENT_AREAS,
): AreaChoice[] {
  return [area, ...recents.filter((recent) => recent.id !== area.id)].slice(0, max);
}

export function findArea(areas: readonly AreaChoice[], id: number): AreaChoice | null {
  return areas.find((area) => area.id === id) ?? null;
}
