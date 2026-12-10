import { LngLat } from "@birdplan/shared";
import useRegionHotspots from "hooks/useRegionHotspots";

export default function useCustomAreaHotspotCount(region: string | null, area: LngLat[] | null) {
  const { data } = useRegionHotspots(region, { enabled: !!area, area, showLoading: false });
  return area ? data?.length : undefined;
}
