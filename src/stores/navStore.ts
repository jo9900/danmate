import { create } from "zustand";
import { PAGE_IDS, type PageId } from "../components/NavRail";

const DEFAULT_PAGE: PageId = "room";

function isPageId(value: string | null): value is PageId {
  return PAGE_IDS.some((page) => page === value);
}

/** Development builds can open on any page with `?page=<id>`, for screenshots. */
function initialPage(): PageId {
  if (!import.meta.env.DEV) return DEFAULT_PAGE;
  const requested = new URLSearchParams(window.location.search).get("page");
  return isPageId(requested) ? requested : DEFAULT_PAGE;
}

interface NavStore {
  page: PageId;
  setPage: (page: PageId) => void;
}

export const useNavStore = create<NavStore>((set) => ({
  page: initialPage(),
  setPage: (page) => set({ page }),
}));
