import React from "react";
import { Outlet } from "react-router-dom";
import TripNav from "components/TripNav";
import ErrorBoundary from "components/ErrorBoundary";
import { useTrip } from "hooks/useTrip";
import useCloseOnOutsideClick from "hooks/useCloseOnOutsideClick";
import { cn } from "lib/utils";

export default function TripPanel() {
  const { isPanelOpen } = useTrip();
  const [isExpanded, setIsExpanded] = React.useState(false);
  const handleContainerClick = useCloseOnOutsideClick();

  return (
    <aside
      className={cn(
        "absolute inset-x-0 bottom-0 z-20 flex flex-col overflow-hidden rounded-t-2xl bg-card shadow-left transition-[height] duration-200",
        isExpanded ? "h-[calc(100%-1rem)]" : "h-[45%]",
        "md:static md:z-auto md:h-auto md:w-[420px] md:shrink-0 md:rounded-none md:border-r md:border-border md:shadow-none md:transition-none",
        !isPanelOpen && "md:hidden",
        "print:static print:h-auto print:w-full print:overflow-visible print:rounded-none print:border-none print:shadow-none",
      )}
    >
      <button
        type="button"
        aria-label={isExpanded ? "Collapse panel" : "Expand panel"}
        onClick={() => setIsExpanded((prev) => !prev)}
        className="flex shrink-0 justify-center pt-2 pb-1 md:hidden print:hidden"
      >
        <span className="h-1 w-10 rounded-full bg-input" />
      </button>
      <TripNav />
      <div className="relative flex-1 min-h-0 print:min-h-0" onClick={handleContainerClick}>
        <ErrorBoundary>
          <Outlet />
        </ErrorBoundary>
      </div>
    </aside>
  );
}
