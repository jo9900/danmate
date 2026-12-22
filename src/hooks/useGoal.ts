import { useLiveStore } from "../stores/liveStore";
import { useSessionStore } from "../stores/sessionStore";
import { SETTING_KEYS } from "../stores/settingKeys";
import { currentFollowers } from "../utils/goal";
import { useSetting } from "./useSetting";

interface UseGoalResult {
  /** Follower target; null when no goal is set. */
  target: number | null;
  current: number;
  newFollows: number;
  isLoaded: boolean;
  setTarget: (target: number | null) => void;
}

export function useGoal(): UseGoalResult {
  const [target, setTarget, isLoaded] = useSetting<number | null>(SETTING_KEYS.goalTarget, null);
  const newFollows = useLiveStore((state) => state.counters.follows);
  const followerCount = useSessionStore((state) => state.room?.followerCount ?? 0);
  const followsAtRoomFetch = useSessionStore((state) => state.followsAtRoomFetch);
  const current = currentFollowers(followerCount, newFollows, followsAtRoomFetch);
  return { target, current, newFollows, isLoaded, setTarget };
}
