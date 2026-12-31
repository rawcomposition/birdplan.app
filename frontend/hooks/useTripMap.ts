import { flushSync } from "react-dom";
import { useMap } from "react-map-gl/mapbox";

export const TRIP_MAP_ID = "tripMap";
const FLY_TO_ZOOM = 13;
const FLOATING_CARD_WIDTH = 480;

type Location = { lat: number; lng: number };

const getCardWidth = () => (window.matchMedia("(min-width: 640px)").matches ? FLOATING_CARD_WIDTH : 0);

export default function useTripMap() {
  const { [TRIP_MAP_ID]: map } = useMap();

  const flyTo = ({ lat, lng }: Location) =>
    map?.flyTo({
      center: [lng, lat],
      zoom: Math.max(map.getZoom(), FLY_TO_ZOOM),
      offset: [-getCardWidth() / 2, 0],
    });

  const reveal = ({ lat, lng }: Location) => {
    if (!map) return;
    const cardWidth = getCardWidth();
    const { x, y } = map.project([lng, lat]);
    const { clientWidth, clientHeight } = map.getContainer();
    if (x >= 0 && y >= 0 && x <= clientWidth - cardWidth && y <= clientHeight) return;
    map.easeTo({ center: [lng, lat], offset: [-cardWidth / 2, 0] });
  };

  const keepInPlace = (moveLeftEdge: () => void) => {
    const prevWidth = map?.getContainer().clientWidth ?? 0;
    flushSync(moveLeftEdge);
    if (!map) return;
    map.resize();
    if (map.isMoving()) return;
    map.panBy([(prevWidth - map.getContainer().clientWidth) / 2, 0], { animate: false });
  };

  return { isReady: !!map, flyTo, reveal, keepInPlace };
}
