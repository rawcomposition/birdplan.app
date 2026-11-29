import React from "react";
import { Header, Body } from "components/Modal";
import { Hotspot as HotspotT } from "@birdplan/shared";
import ObsList from "components/ObsList";
import DirectionsButton from "components/DirectionsButton";
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem } from "components/ui/dropdown-menu";
import KebabMenuTrigger from "components/KebabMenuTrigger";
import { useTrip } from "hooks/useTrip";
import { useModal } from "stores/modals";
import { Button } from "components/ui/button";
import Icon from "components/Icon";
import ItineraryDays from "components/ItineraryDays";
import { MarkerIconT } from "lib/icons";

const DEFAULT_ICON: MarkerIconT = "bins";

type Props = {
  hotspot: HotspotT;
  speciesCode: string;
};

export default function PersonalLocation({ hotspot, speciesCode }: Props) {
  const { trip, canEdit, setSelectedMarkerId } = useTrip();
  const { stack } = useModal();
  const { id, name, lat, lng } = hotspot;
  const savedMarker = trip?.markers?.find((it) => it.lat === lat && it.lng === lng);
  const isSaved = !!savedMarker;

  const handleSave = () =>
    savedMarker
      ? stack("viewMarker", { markerId: savedMarker.id, preserveSelection: true })
      : stack("addMarker", { name, lat, lng, icon: DEFAULT_ICON });

  React.useEffect(() => {
    setSelectedMarkerId(id);
    return () => setSelectedMarkerId(undefined);
  }, [id]);

  return (
    <>
      <Header>
        {savedMarker?.name || name}
        <br />
        <span className="text-xs text-gray-500">Personal Location</span>
      </Header>
      <Body className="relative min-h-[240px]">
        <div className="flex gap-2 mb-2">
          {canEdit && (
            <Button
              variant="outline-white"
              size="sm"
              onClick={handleSave}
              aria-pressed={isSaved}
              className={isSaved ? "border-yellow-300 bg-yellow-50 text-yellow-800 hover:bg-yellow-50" : undefined}
            >
              <Icon
                name={isSaved ? "star" : "starOutline"}
                className={isSaved ? "text-yellow-500" : "text-gray-400"}
              />
              {isSaved ? "Saved" : "Save"}
            </Button>
          )}
          <DirectionsButton lat={lat} lng={lng} />
          <DropdownMenu>
            <KebabMenuTrigger />
            <DropdownMenuContent align="end" className="w-[170px]">
              <DropdownMenuItem
                render={
                  <a
                    href={`https://www.google.com/maps/search/?api=1&query=${lat},${lng}`}
                    target="_blank"
                    rel="noreferrer"
                  />
                }
              >
                View on Google Maps
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
        {savedMarker && <ItineraryDays locationId={savedMarker.id} type="marker" className="mt-4 mb-4" />}
        {speciesCode && <ObsList hotspotId={id} speciesCode={speciesCode} />}
      </Body>
    </>
  );
}
