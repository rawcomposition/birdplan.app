import React from "react";
import { Outlet } from "react-router-dom";
import { Drawer } from "@base-ui/react/drawer";
import TripNav from "components/TripNav";
import ErrorBoundary from "components/ErrorBoundary";
import { useTrip } from "hooks/useTrip";
import useCloseOnOutsideClick from "hooks/useCloseOnOutsideClick";
import useMediaQuery from "hooks/useMediaQuery";
import { DESKTOP_PANEL_QUERY, PANEL_SNAP, PanelSnapPoint, useTripMapStore } from "stores/tripMap";
import { cn } from "lib/utils";

const snapPoints = Object.values(PANEL_SNAP);

export default function TripPanel() {
  const isDesktop = useMediaQuery(DESKTOP_PANEL_QUERY);
  const handleContainerClick = useCloseOnOutsideClick();

  const content = (
    <>
      <TripNav />
      <div className="relative flex-1 min-h-0 print:min-h-0" onClick={handleContainerClick}>
        <ErrorBoundary>
          <Outlet />
        </ErrorBoundary>
      </div>
    </>
  );

  return isDesktop ? <DesktopPanel>{content}</DesktopPanel> : <MobilePanel>{content}</MobilePanel>;
}

function DesktopPanel({ children }: { children: React.ReactNode }) {
  const { isPanelOpen } = useTrip();

  return (
    <aside
      className={cn(
        "flex w-[420px] shrink-0 flex-col overflow-hidden border-r border-border bg-card",
        !isPanelOpen && "hidden",
        "print:flex print:h-auto print:w-full print:overflow-visible print:border-none"
      )}
    >
      {children}
    </aside>
  );
}

function MobilePanel({ children }: { children: React.ReactNode }) {
  const [container, setContainer] = React.useState<HTMLDivElement | null>(null);
  const snapPoint = useTripMapStore((s) => s.panelSnapPoint);
  const setSnapPoint = useTripMapStore((s) => s.setPanelSnapPoint);
  const pointerStartY = React.useRef(0);

  const toggleSnapPoint = (e: React.MouseEvent) => {
    if (Math.abs(e.clientY - pointerStartY.current) > 5) return;
    setSnapPoint(snapPoint === PANEL_SNAP.half ? PANEL_SNAP.full : PANEL_SNAP.half);
  };

  return (
    <div ref={setContainer} className="pointer-events-none absolute inset-0 z-20">
      {container && (
        <Drawer.Root
          open
          modal={false}
          disablePointerDismissal
          snapPoints={snapPoints}
          snapToSequentialPoints
          snapPoint={snapPoint}
          onSnapPointChange={(value) => value !== null && setSnapPoint(value as PanelSnapPoint)}
          onOpenChange={(_, details) => details.cancel()}
        >
          <Drawer.Portal container={container} className="pointer-events-auto">
            <Drawer.Viewport className="pointer-events-none absolute inset-0 overflow-hidden">
              <Drawer.Popup
                initialFocus={false}
                className="pointer-events-auto absolute inset-x-0 bottom-0 flex h-[calc(100%-0.5rem)] touch-none flex-col overflow-hidden rounded-t-2xl bg-card pb-[max(0px,calc(var(--drawer-snap-point-offset)+var(--drawer-swipe-movement-y)))] shadow-left outline-none transition-transform duration-300 ease-[cubic-bezier(0.32,0.72,0,1)] [transform:translateY(calc(var(--drawer-snap-point-offset)+var(--drawer-swipe-movement-y)))] data-swiping:duration-0 data-swiping:select-none data-starting-style:[transform:translateY(100%)]"
              >
                <Drawer.Title className="sr-only">Trip panel</Drawer.Title>
                <div
                  aria-hidden
                  onPointerDown={(e) => (pointerStartY.current = e.clientY)}
                  onClick={toggleSnapPoint}
                  className="flex shrink-0 cursor-grab touch-none justify-center pt-3 pb-2 select-none active:cursor-grabbing"
                >
                  <span className="h-1 w-10 rounded-full bg-input" />
                </div>
                <Drawer.Content className="flex min-h-0 flex-1 touch-auto flex-col">{children}</Drawer.Content>
              </Drawer.Popup>
            </Drawer.Viewport>
          </Drawer.Portal>
        </Drawer.Root>
      )}
    </div>
  );
}
