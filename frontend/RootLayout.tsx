import { Outlet } from "react-router-dom";
import { MapProvider } from "react-map-gl/mapbox";
import { Toaster } from "react-hot-toast";
import { ModalRoot } from "components/Modal";
import { TooltipProvider } from "components/ui/tooltip";

export default function RootLayout() {
  return (
    <TooltipProvider>
      <MapProvider>
        <Toaster containerStyle={{ zIndex: 10001 }} />
        <Outlet />
        <ModalRoot />
      </MapProvider>
    </TooltipProvider>
  );
}
