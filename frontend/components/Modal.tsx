import React from "react";

// components
import ModalWrapper from "components/ModalWrapper";
import { DialogDescription, DialogTitle } from "components/ui/dialog";
import clsx from "clsx";

// stores
import { ModalId, ModalEntry, ModalPosition, MODAL_POSITIONS, useModal, useModalStore } from "stores/modals";

// modals
import Hotspot from "modals/Hotspot";
import ExploreHotspot from "modals/ExploreHotspot";
import PersonalLocation from "modals/PersonalLocation";
import Marker from "modals/Marker";
import AddHotspot from "modals/AddHotspot";
import AddPlace from "modals/AddPlace";
import DeleteAccount from "modals/DeleteAccount";
import CropPhoto from "modals/CropPhoto";
import OpenBirding from "modals/OpenBirding";
import AddParticipant from "modals/AddParticipant";
import InviteAsEditor from "modals/InviteAsEditor";
import ManageLifelist from "modals/ManageLifelist";
import ManageHotspotLists from "modals/ManageHotspotLists";
import AddToTrip from "modals/AddToTrip";
import HotspotListForm from "modals/HotspotListForm";
import GenerateMagicLink from "modals/GenerateMagicLink";
import Share from "modals/Share";
import CustomArea from "modals/CustomArea";

type ModalConfig = {
  Component: React.ComponentType<any>;
  maxHeight?: number | string;
  maxWidth?: number | string;
  persistent?: boolean;
};

const modals: Record<ModalId, ModalConfig> = {
  hotspot: { Component: Hotspot },
  exploreHotspot: { Component: ExploreHotspot },
  personalLocation: { Component: PersonalLocation },
  addMarker: { Component: Marker },
  addPlace: { Component: AddPlace },
  addHotspot: { Component: AddHotspot },
  viewMarker: { Component: Marker },
  deleteAccount: { Component: DeleteAccount, maxHeight: "90vh" },
  cropPhoto: { Component: CropPhoto, maxWidth: 400, maxHeight: "90vh" },
  openBirding: { Component: OpenBirding },
  addParticipant: { Component: AddParticipant },
  inviteAsEditor: { Component: InviteAsEditor },
  manageLifelist: { Component: ManageLifelist },
  manageHotspotLists: { Component: ManageHotspotLists },
  addToTrip: { Component: AddToTrip, maxWidth: 440 },
  hotspotListForm: { Component: HotspotListForm, maxWidth: 400 },
  generateMagicLink: { Component: GenerateMagicLink },
  share: { Component: Share },
  customArea: { Component: CustomArea, maxWidth: 1080, maxHeight: "90vh", persistent: true },
};

const PositionContext = React.createContext<ModalPosition | null>(null);

const useModalPosition = (): ModalPosition | null => {
  const contextPosition = React.useContext(PositionContext);
  const { position } = useModal();
  return contextPosition ?? position;
};

const ModalRoot = () => {
  const entries = useModalStore((s) => s.entries);
  return <ModalLayer entries={entries} index={0} />;
};

const ModalLayer = ({ entries, index }: { entries: ModalEntry[]; index: number }) => {
  const entry = entries[index];
  return entry ? <ModalLayerContent key={entry.key} entries={entries} index={index} entry={entry} /> : null;
};

const ModalLayerContent = ({
  entries,
  index,
  entry,
}: {
  entries: ModalEntry[];
  index: number;
  entry: ModalEntry;
}) => {
  const close = useModalStore((s) => s.close);
  const [mounted, setMounted] = React.useState(false);
  React.useEffect(() => {
    const frame = requestAnimationFrame(() => setMounted(true));
    return () => cancelAnimationFrame(frame);
  }, []);

  const { Component, maxHeight, maxWidth, persistent } = modals[entry.modalId];
  const position = MODAL_POSITIONS[entry.modalId];

  return (
    <PositionContext.Provider value={position}>
      <ModalWrapper
        position={position}
        maxHeight={maxHeight}
        maxWidth={maxWidth}
        persistent={persistent}
        open={mounted && !entry.closing}
        onClose={close}
      >
        <Component key={entry.contentKey} {...entry.modalProps} />
        <ModalLayer entries={entries} index={index + 1} />
      </ModalWrapper>
    </PositionContext.Provider>
  );
};

const Footer = ({ children, align = "end" }: { children: React.ReactNode; align?: "end" | "between" }) => {
  const position: ModalPosition | null = useModalPosition();
  return (
    <footer
      className={clsx(
        "flex items-center gap-2",
        align === "between" ? "justify-between" : "justify-end",
        position === "center" ? "px-6 sm:px-7 pt-3 pb-6 bg-white" : "p-4 border-t bg-white"
      )}
    >
      {children}
    </footer>
  );
};

const Header = ({ children, subtitle }: { children: React.ReactNode; subtitle?: React.ReactNode }) => {
  const position: ModalPosition | null = useModalPosition();
  const padding = position === "center" ? "pl-6 sm:pl-7 pr-14" : "pl-4 sm:pl-6 pr-14";
  const title = position === "center" ? "pt-7 text-xl font-bold" : "pt-4 text-lg font-semibold";
  return (
    <>
      <DialogTitle className={clsx(padding, title, "tracking-tight text-gray-900")}>{children}</DialogTitle>
      {subtitle && <DialogDescription className={clsx(padding, "mt-0.5")}>{subtitle}</DialogDescription>}
    </>
  );
};

const Body = ({
  children,
  className,
  noPadding,
}: {
  children: React.ReactNode;
  className?: string;
  noPadding?: boolean;
}) => {
  const position: ModalPosition | null = useModalPosition();
  const padding = position === "center" ? "px-6 sm:px-7 pt-4" : "px-4 sm:px-6 pt-4";
  const scroll = position === "center" && "overflow-auto grow";
  return <div className={clsx(!noPadding && padding, className, scroll)}>{children}</div>;
};

export { ModalRoot, Footer, Header, Body };
