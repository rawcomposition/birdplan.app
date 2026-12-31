import React from "react";
import { useLocation } from "react-router-dom";
import { useQueryClient } from "@tanstack/react-query";
import { Check, ExternalLink } from "lucide-react";
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem } from "components/ui/dropdown-menu";
import KebabMenuTrigger from "components/KebabMenuTrigger";
import { useTrip } from "hooks/useTrip";
import { useUser } from "hooks/useUser";
import useTripLifelist from "hooks/useTripLifelist";
import useMediaQuery from "hooks/useMediaQuery";
import useMutation from "hooks/useMutation";
import useTripMutation from "hooks/useTripMutation";
import { getTripIdFromPath } from "lib/helpers";
import type { User } from "@birdplan/shared";

type Props = {
  name: string;
  code: string;
  size: React.ComponentProps<typeof KebabMenuTrigger>["size"];
  children?: React.ReactNode;
};

export default function SpeciesMenu({ name, code, size, children }: Props) {
  const { trip, canEdit } = useTrip();
  const { user } = useUser();
  const { pathname } = useLocation();
  const queryClient = useQueryClient();
  const { myLifelist } = useTripLifelist(trip);
  const isTouch = useMediaQuery("(pointer: coarse)");

  const isTripPage = !!getTripIdFromPath(pathname);
  const canMarkSeen = !!code && (isTripPage ? canEdit : !!user);
  const isCustomList = trip?.viewer?.listMode === "custom";
  const isSeen = myLifelist.includes(code);

  const worldSeenMutation = useMutation({
    url: `/profile/lifelist/add`,
    method: "POST",
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["/auth/me"] });
      if (trip) queryClient.invalidateQueries({ queryKey: [`/trips/${trip._id}`] });
    },
    onMutate: async (data: { code: string }) => {
      await queryClient.cancelQueries({ queryKey: ["/auth/me"] });
      const prevData = queryClient.getQueryData(["/auth/me"]);
      queryClient.setQueryData<User | undefined>(["/auth/me"], (old) =>
        old
          ? {
              ...old,
              lifelist: [...(old.lifelist || []), data.code],
              exceptions: (old.exceptions || []).filter((it) => it !== data.code),
            }
          : old,
      );
      return { prevData };
    },
    onError: (_e, _d, ctx) => queryClient.setQueryData(["/auth/me"], ctx?.prevData),
  });

  const customSeenMutation = useTripMutation<{ code: string }>({
    url: `/trips/${trip?._id}/participants/${trip?.viewer?.participantId}/seen`,
    method: "POST",
    updateCache: (old, input) => ({
      ...old,
      viewerLifelist: [...(old.viewerLifelist || []), input.code],
    }),
  });

  const handleMarkSeen = () => {
    if (!canMarkSeen || isSeen) return;
    const listLabel = isCustomList ? "your custom list for this trip" : "your life list";
    if (!confirm(`Are you sure you want to add ${name} to ${listLabel}?`)) return;
    if (isCustomList) customSeenMutation.mutate({ code });
    else worldSeenMutation.mutate({ code });
  };

  return (
    <DropdownMenu>
      <KebabMenuTrigger size={size} aria-label="More actions" title="Options" />
      <DropdownMenuContent align="end" className="w-auto min-w-[220px]">
        {children}
        <DropdownMenuItem onClick={handleMarkSeen} disabled={!canMarkSeen || isSeen}>
          <Check />
          {isSeen ? "Marked as seen" : "Mark as seen"}
        </DropdownMenuItem>
        {isTouch && (
          <DropdownMenuItem render={<a href={`merlinbirdid://species/${code}`} />}>
            <ExternalLink />
            Open in Merlin
          </DropdownMenuItem>
        )}
        <DropdownMenuItem
          render={<a href={`https://ebird.org/species/${code}`} target="_blank" rel="noopener noreferrer" />}
        >
          <ExternalLink />
          eBird Species
        </DropdownMenuItem>
        <DropdownMenuItem
          render={
            <a
              href={
                trip?.bounds
                  ? `https://ebird.org/map/${code}?env.minX=${trip.bounds.minX}&env.minY=${trip.bounds.minY}&env.maxX=${trip.bounds.maxX}&env.maxY=${trip.bounds.maxY}`
                  : `https://ebird.org/map/${code}`
              }
              target="_blank"
              rel="noopener noreferrer"
            />
          }
        >
          <ExternalLink />
          eBird Map
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
