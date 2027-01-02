import { create } from "zustand";
import { KeyValue } from "lib/types";

export type ModalPosition = "right" | "center";

export type ModalId =
  | "hotspot"
  | "exploreHotspot"
  | "personalLocation"
  | "addMarker"
  | "addHotspot"
  | "viewMarker"
  | "addPlace"
  | "deleteAccount"
  | "cropPhoto"
  | "openBirding"
  | "addParticipant"
  | "inviteAsEditor"
  | "manageLifelist"
  | "manageHotspotLists"
  | "addToTrip"
  | "hotspotListForm"
  | "generateMagicLink"
  | "share"
  | "customArea";

export const MODAL_POSITIONS: Record<ModalId, ModalPosition> = {
  hotspot: "right",
  exploreHotspot: "right",
  personalLocation: "right",
  addMarker: "right",
  addPlace: "right",
  addHotspot: "right",
  viewMarker: "right",
  deleteAccount: "center",
  cropPhoto: "center",
  openBirding: "center",
  addParticipant: "center",
  inviteAsEditor: "center",
  manageLifelist: "center",
  manageHotspotLists: "center",
  addToTrip: "center",
  hotspotListForm: "center",
  generateMagicLink: "center",
  share: "center",
  customArea: "center",
};

export type ModalEntry = {
  key: number;
  contentKey: number;
  modalId: ModalId;
  modalProps: KeyValue;
  closing: boolean;
};

type ModalState = {
  entries: ModalEntry[];
  open: (id: ModalId, props?: KeyValue) => void;
  stack: (id: ModalId, props?: KeyValue) => void;
  close: () => void;
  closeAll: () => void;
};

const CLOSE_DELAY = 500;
let nextKey = 0;

const createEntry = (modalId: ModalId, props?: KeyValue): ModalEntry => {
  const key = nextKey++;
  return { key, contentKey: key, modalId, modalProps: props || {}, closing: false };
};

const topEntry = (entries: ModalEntry[]) => entries.filter((it) => !it.closing).at(-1);

export const useModalStore = create<ModalState>((set, get) => ({
  entries: [],
  open: (id, props) =>
    set((s) => {
      const root = s.entries[0];
      const entry = createEntry(id, props);
      return { entries: [root && !root.closing ? { ...entry, key: root.key } : entry] };
    }),
  stack: (id, props) => set((s) => ({ entries: [...s.entries.filter((it) => !it.closing), createEntry(id, props)] })),
  close: () => {
    const top = topEntry(get().entries);
    if (!top) return;
    set((s) => ({ entries: s.entries.map((it) => (it.key === top.key ? { ...it, closing: true } : it)) }));
    setTimeout(() => set((s) => ({ entries: s.entries.filter((it) => it.key !== top.key) })), CLOSE_DELAY);
  },
  closeAll: () => {
    const keys = get().entries.map((it) => it.key);
    if (keys.length === 0) return;
    set((s) => ({ entries: s.entries.map((it) => ({ ...it, closing: true })) }));
    setTimeout(() => set((s) => ({ entries: s.entries.filter((it) => !keys.includes(it.key)) })), CLOSE_DELAY);
  },
}));

export const useModal = () => {
  const entries = useModalStore((s) => s.entries);
  const open = useModalStore((s) => s.open);
  const stack = useModalStore((s) => s.stack);
  const close = useModalStore((s) => s.close);
  const closeAll = useModalStore((s) => s.closeAll);
  const modalId = topEntry(entries)?.modalId ?? null;
  const position = modalId ? MODAL_POSITIONS[modalId] : null;
  return { open, stack, close, closeAll, modalId, position };
};
