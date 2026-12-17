import { create } from "zustand";
import { cn } from "lib/utils";

type TripMapState = {
  hoveredId?: string;
  selectedId?: string;
  setHoveredId: (id?: string) => void;
  setSelectedId: (id?: string) => void;
};

const getScrollParent = (el: HTMLElement) => {
  let parent = el.parentElement;
  while (parent && !/(auto|scroll)/.test(getComputedStyle(parent).overflowY)) parent = parent.parentElement;
  return parent;
};

const scrollToListItem = (id: string) => {
  const el = document.querySelector<HTMLElement>(`[data-map-list-id="${CSS.escape(id)}"]`);
  if (!el) return;
  const rect = el.getBoundingClientRect();
  const container = getScrollParent(el)?.getBoundingClientRect() ?? { top: 0, bottom: window.innerHeight };
  const top = rect.top - parseFloat(getComputedStyle(el).scrollMarginTop);
  if (top >= container.top && rect.bottom <= container.bottom) return;
  el.scrollIntoView({ block: "center", behavior: "instant" });
};

export const useTripMapStore = create<TripMapState>((set, get) => ({
  setHoveredId: (hoveredId) => {
    if (get().hoveredId !== hoveredId) set({ hoveredId });
  },
  setSelectedId: (selectedId) => {
    set({ selectedId });
    if (selectedId) scrollToListItem(selectedId);
  },
}));

export const useMapListItem = (id: string) => {
  const isHovered = useTripMapStore((s) => s.hoveredId === id);
  const isSelected = useTripMapStore((s) => s.selectedId === id);
  const setHoveredId = useTripMapStore((s) => s.setHoveredId);
  return {
    highlightClassName: cn(
      isHovered && "bg-primary/5",
      isSelected && "bg-primary/10 hover:bg-primary/10",
    ),
    listItemProps: {
      "data-map-list-id": id,
      onMouseEnter: () => setHoveredId(id),
      onMouseLeave: () => setHoveredId(undefined),
    },
  };
};
