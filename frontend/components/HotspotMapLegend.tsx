import MapLegend from "components/MapLegend";
import { markerColors } from "lib/helpers";

export default function HotspotMapLegend() {
  return (
    <MapLegend>
      <span className="font-semibold text-foreground">Species</span>
      <span className="flex items-center gap-1.5">
        0
        <span className="flex h-2.5 overflow-hidden rounded-full border border-black/20">
          {markerColors.map((color) => (
            <span key={color} className="w-2.5" style={{ backgroundColor: color }} />
          ))}
        </span>
        400+
      </span>
      <span className="flex items-center gap-1.5">
        <img src="/markers/saved-hotspot-0.png" alt="" className="size-3.5" />
        Saved
      </span>
    </MapLegend>
  );
}
