import { create } from "zustand";
import { cn } from "lib/utils";

export const PANEL_SNAP = { peek: "4.5rem", half: 0.55, full: 1 } as const;
export type PanelSnapPoint = (typeof PANEL_SNAP)[keyof typeof PANEL_SNAP];
export const DESKTOP_PANEL_QUERY = "(min-width: 768px), print";

type TripMapState = {
  hoveredId?: string;
  selectedId?: string;
  panelSnapPoint: PanelSnapPoint;
  setHoveredId: (id?: string) => void;
  setSelectedId: (id?: string) => void;
  setPanelSnapPoint: (snapPoint: PanelSnapPoint) => void;
};

const getScrollParent = (el: HTMLElement) => {
  let parent = el.parentElement;
  while (parent && !/(auto|scroll)/.test(getComputedStyle(parent).overflowY)) parent = parent.parentElement;
  return parent;
};

const scrollToListItem = (id: string) => {
  const items = [...document.querySelectorAll<HTMLElement>(`[data-map-list-id="${CSS.escape(id)}"]`)];
  const scroller = items[0] && getScrollParent(items[0]);
  if (!scroller) return;
  const container = scroller.getBoundingClientRect();
  const isInView = (el: HTMLElement) => {
    const rect = el.getBoundingClientRect();
    const top = rect.top - parseFloat(getComputedStyle(el).scrollMarginTop);
    return top >= container.top && rect.bottom <= container.bottom;
  };
  if (items.some(isInView)) return;
  const rect = items[0].getBoundingClientRect();
  scroller.scrollTop += rect.top + rect.height / 2 - (container.top + container.height / 2);
};

export const useTripMapStore = create<TripMapState>((set, get) => ({
  panelSnapPoint: PANEL_SNAP.half,
  setPanelSnapPoint: (panelSnapPoint) => set({ panelSnapPoint }),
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
