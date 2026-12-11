import { useMatch } from "react-router-dom";
import { useTrip } from "hooks/useTrip";

export default function useMapLink(param: "hotspot" | "marker", id?: string) {
  const { trip, selectedSpecies } = useTrip();
  const isMapShown = !!useMatch("/:tripId") || !!selectedSpecies;
  if (!trip || !id || isMapShown) return undefined;
  return `/${trip._id}?${param}=${id}`;
}
