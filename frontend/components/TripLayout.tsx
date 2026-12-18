import React from "react";
import Header from "components/Header";
import TripPanel from "components/TripPanel";
import TripMap from "components/TripMap";
import NotFound from "components/NotFound";
import { useTrip } from "hooks/useTrip";
import { useModalStore } from "stores/modals";

export default function TripLayout() {
  const { is404 } = useTrip();
  const closeAll = useModalStore((s) => s.closeAll);

  React.useEffect(() => closeAll, [closeAll]);

  if (is404) return <NotFound />;

  return (
    <div className="flex flex-col h-full print:h-auto">
      <Header />
      <main className="flex flex-1 min-h-0 relative bg-background print:min-h-0 print:block">
        <TripPanel />
        <TripMap />
      </main>
    </div>
  );
}
