import { create } from "zustand";
import { cn } from "lib/utils";

export const PANEL_SNAP = { peek: "4.5rem", half: 0.55, full: 1 } as const;
export type PanelSnapPoint = (typeof PANEL_SNAP)[keyof typeof PANEL_SNAP];
export const DESKTOP_PANEL_QUERY = "(min-width: 768px), print";

export type LatLng = { lat: number; lng: number };
type PickMode = { type: "add" } | { type: "move"; markerId: string; position?: LatLng };

type TripMapState = {
  hoveredId?: string;
  selectedId?: string;
  pickMode?: PickMode;
  panelSnapPoint: PanelSnapPoint;
  setHoveredId: (id?: string) => void;
  setSelectedId: (id?: string) => void;
  setPanelSnapPoint: (snapPoint: PanelSnapPoint) => void;
  setPickMode: (pickMode?: PickMode) => void;
  startMovingMarker: (markerId: string) => void;
};

export const getSelectedId = ({ pickMode, selectedId }: TripMapState) =>
  pickMode?.type === "move" ? pickMode.markerId : selectedId;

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
  setPickMode: (pickMode) => set({ pickMode }),
  startMovingMarker: (markerId) => set({ pickMode: { type: "move", markerId }, panelSnapPoint: PANEL_SNAP.peek }),
}));

export const useMapListItem = (id: string) => {
  const isHovered = useTripMapStore((s) => s.hoveredId === id);
  const isSelected = useTripMapStore((s) => getSelectedId(s) === id);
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
