export interface GoalProgress {
  /** 0 to 1. */
  ratio: number;
  remaining: number;
  isReached: boolean;
}

const MAX_GOAL_TARGET = 100_000_000;

export function goalProgress(current: number, target: number): GoalProgress {
  if (target <= 0) return { ratio: 0, remaining: 0, isReached: false };
  const safeCurrent = Math.max(0, current);
  return {
    ratio: Math.min(1, safeCurrent / target),
    remaining: Math.max(0, target - safeCurrent),
    isReached: safeCurrent >= target,
  };
}

/** Follower count now: the count at the last fetch plus follows seen since then. */
export function currentFollowers(countAtFetch: number, followsNow: number, followsAtFetch: number): number {
  return countAtFetch + Math.max(0, followsNow - followsAtFetch);
}

/** Reads a goal target typed by the user; null when it is not a positive whole number. */
export function parseGoalTarget(text: string): number | null {
  const cleaned = text.replace(/[,\s]/g, "");
  if (!/^\d+$/.test(cleaned)) return null;
  const value = Number(cleaned);
  if (value <= 0 || value > MAX_GOAL_TARGET) return null;
  return value;
}
