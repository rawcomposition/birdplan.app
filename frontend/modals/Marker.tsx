import React from "react";
import { Header, Body } from "components/Modal";
import { Button } from "components/ui/button";
import Field from "components/Field";
import { Input } from "components/ui/input";
import { useModal } from "stores/modals";
import { useTrip } from "hooks/useTrip";
import { nanoId } from "lib/helpers";
import { MarkerIconT, markerIcons } from "lib/icons";
import PlaceIcon from "components/PlaceIcon";
import clsx from "clsx";
import toast from "react-hot-toast";
import useTripMutation from "hooks/useTripMutation";
import { CustomMarker, MarkerUpdateInput } from "@birdplan/shared";
import DirectionsButton from "components/DirectionsButton";
import InputNotes from "components/InputNotes";
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem } from "components/ui/dropdown-menu";
import KebabMenuTrigger from "components/KebabMenuTrigger";
import { getGooglePlaceUrl, getPlaceImage } from "lib/helpers";
import EmptyState from "components/EmptyState";
import ItineraryDays from "components/ItineraryDays";
import useTripMap from "hooks/useTripMap";

type Props = {
  markerId?: string;
  lat?: number;
  lng?: number;
  name?: string;
  icon?: MarkerIconT;
  preserveSelection?: boolean;
};

export default function Marker({
  markerId,
  lat: defaultLat,
  lng: defaultLng,
  name: defaultName,
  icon: defaultIcon,
  preserveSelection,
}: Props) {
  const { close } = useModal();
  const { trip, canEdit, setSelectedMarkerId, refetch } = useTrip();
  const tripMap = useTripMap();

  const marker = markerId ? trip?.markers?.find((m) => m.id === markerId) : undefined;
  const isEditing = !!marker;
  const [isEditMode, setIsEditMode] = React.useState(!isEditing);
  const [icon, setIcon] = React.useState<MarkerIconT | undefined>((marker?.icon as MarkerIconT) || defaultIcon);
  const [name, setName] = React.useState(marker?.name || defaultName || "");
  const [lat, setLat] = React.useState<number>(marker?.lat || defaultLat || 0);
  const [lng, setLng] = React.useState<number>(marker?.lng || defaultLng || 0);

  const addMarkerMutation = useTripMutation<CustomMarker>({
    url: `/trips/${trip?._id}/markers`,
    method: "POST",
    updateCache: (old, input) => ({
      ...old,
      markers: [...(old.markers || []), input],
    }),
  });

  const updateMarkerMutation = useTripMutation<MarkerUpdateInput>({
    url: `/trips/${trip?._id}/markers/${marker?.id}`,
    method: "PATCH",
    updateCache: (old, input) => ({
      ...old,
      markers: old.markers.map((it) =>
        it.id === marker?.id ? { ...it, name: input.name, lat: input.lat, lng: input.lng, icon: input.icon } : it
      ),
    }),
  });

  const removeMutation = useTripMutation({
    url: `/trips/${trip?._id}/markers/${marker?.id}`,
    method: "DELETE",
    updateCache: (old) => ({
      ...old,
      markers: old.markers.filter((it) => it.id !== marker?.id),
    }),
  });

  const saveNotesMutation = useTripMutation<{ notes: string }>({
    url: `/trips/${trip?._id}/markers/${marker?.id}/notes`,
    method: "PATCH",
    updateCache: (old, input) => ({
      ...old,
      markers: old.markers.map((it) => (it.id === marker?.id ? { ...it, notes: input.notes } : it)),
    }),
  });

  const handleSave = () => {
    if (!icon) return toast.error("Please choose an icon");

    if (isEditing) {
      updateMarkerMutation.mutate({ name, lat, lng, icon });
      setIsEditMode(false);
    } else {
      addMarkerMutation.mutate({ lat, lng, name, icon, id: nanoId(6) });
      close();
    }
  };

  const handleCancel = () => {
    if (isEditing && marker) {
      setIcon(marker.icon as MarkerIconT);
      setName(marker.name);
      setLat(marker.lat);
      setLng(marker.lng);
      setIsEditMode(false);
    } else {
      close();
    }
  };

  const handleRemoveMarker = () => {
    if (!confirm("Are you sure you want to remove this marker?")) return;
    removeMutation.mutate({});
    close();
  };

  React.useEffect(() => {
    if (markerId && !preserveSelection) {
      setSelectedMarkerId(markerId);
      return () => setSelectedMarkerId(undefined);
    }
  }, [markerId, preserveSelection, setSelectedMarkerId]);

  const googleUrl = marker && getGooglePlaceUrl(marker.lat, marker.lng, marker.placeId);

  if (markerId && !marker) {
    return (
      <>
        <Header>Marker Not Found</Header>
        <Body>
          <EmptyState
            title="The marker could not be found in this trip."
            action={
              <Button variant="outline" onClick={() => refetch()}>
                Try again
              </Button>
            }
          />
        </Body>
      </>
    );
  }

  if (isEditing && !isEditMode) {
    return (
      <>
        <Header>
          <PlaceIcon image={getPlaceImage(marker.icon)} className="mr-2 -ml-1 inline-block size-7" />
          {marker.name}
        </Header>
        <Body className="relative min-h-[200px]" noPadding>
          <div className="px-4 sm:px-6 pt-4">
            <div className="flex gap-2 mb-2">
              <DirectionsButton lat={marker.lat} lng={marker.lng} markerId={marker.id} googleUrl={googleUrl} />
              <DropdownMenu>
                <KebabMenuTrigger />
                <DropdownMenuContent align="start" className="w-[180px]">
                  {tripMap.isReady && (
                    <DropdownMenuItem onClick={() => tripMap.flyTo(marker)}>View on Map</DropdownMenuItem>
                  )}
                  <DropdownMenuItem render={<a href={googleUrl} target="_blank" rel="noreferrer" />}>
                    View on Google Maps
                  </DropdownMenuItem>
                  {canEdit && (
                    <>
                      <DropdownMenuItem onClick={() => setIsEditMode(true)}>Edit Marker</DropdownMenuItem>
                      <DropdownMenuItem variant="destructive" onClick={handleRemoveMarker}>
                        Remove from trip
                      </DropdownMenuItem>
                    </>
                  )}
                </DropdownMenuContent>
              </DropdownMenu>
            </div>
            <ItineraryDays locationId={marker.id} type="marker" className="mt-4 mb-4" />
            <InputNotes
              value={marker.notes}
              onBlur={(value) => saveNotesMutation.mutate({ notes: value })}
              key={marker.id}
            />
          </div>
        </Body>
      </>
    );
  }

  return (
    <>
      <Header>{isEditing ? "Edit Marker" : "Add Custom Marker"}</Header>
      <Body>
        <div className="flex gap-2 mb-2">
          <div className="flex flex-col gap-5 w-full">
            <Field label="Name">
              <Input size="sm"
                type="text"
                name="name"
                value={name}
                autoFocus
                onFocus={(e: React.FocusEvent<HTMLInputElement>) => e.currentTarget.select()}
                onChange={(e: React.ChangeEvent<HTMLInputElement>) => setName(e.target.value)}
              />
            </Field>
            <div className="flex gap-2">
              <Field label="Latitude">
                <Input size="sm"
                  type="string"
                  name="lat"
                  value={lat || ""}
                  onChange={(e: React.ChangeEvent<HTMLInputElement>) => {
                    const value = e.target.value;
                    if (value.includes(",")) {
                      const [lat, lng] = value.split(",");
                      setLat(Number(lat));
                      setLng(Number(lng));
                    } else {
                      setLat(Number(e.target.value));
                    }
                  }}
                />
              </Field>
              <Field label="Longitude">
                <Input size="sm"
                  type="string"
                  name="lng"
                  value={lng || ""}
                  onChange={(e: React.ChangeEvent<HTMLInputElement>) => setLng(Number(e.target.value))}
                />
              </Field>
            </div>
            <div>
              <label>Choose icon</label>
              <div className="flex gap-2 mt-2 flex-wrap">
                {Object.keys(markerIcons).map((it) => (
                  <button
                    type="button"
                    key={it}
                    onClick={() => setIcon(it as MarkerIconT)}
                    className={clsx("border-2 p-1", icon === it ? "border-primary rounded-md" : "border-transparent")}
                  >
                    <PlaceIcon image={getPlaceImage(it)} className="size-8" />
                  </button>
                ))}
              </div>
            </div>
            <div className="flex gap-2 mt-2">
              <Button type="button" variant="default" onClick={handleSave}>
                {isEditing ? "Save Changes" : "Add Marker"}
              </Button>
              <Button type="button" variant="secondary" onClick={handleCancel}>
                Cancel
              </Button>
            </div>
          </div>
        </div>
      </Body>
    </>
  );
}
