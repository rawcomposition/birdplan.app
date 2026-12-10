import { useTrip } from "hooks/useTrip";
import useRegionHotspots from "hooks/useRegionHotspots";

export default function useTripHotspots(enabled = true) {
  const { trip } = useTrip();
  return useRegionHotspots(trip?.region, { enabled });
}
