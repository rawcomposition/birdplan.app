import { DropdownMenu, DropdownMenuContent, DropdownMenuItem } from "components/ui/dropdown-menu";
import Icon from "components/Icon";
import KebabMenuTrigger from "components/KebabMenuTrigger";
import { ArrowLeft, Check, ExternalLink } from "lucide-react";
import { Button } from "components/ui/button";
import MutualBadge from "components/MutualBadge";
import SeenBadge from "components/SeenBadge";
import useTripLifelist from "hooks/useTripLifelist";
import { useTrip } from "hooks/useTrip";
import { useQueryClient } from "@tanstack/react-query";
import useMutation from "hooks/useMutation";
import useTripMutation from "hooks/useTripMutation";
import type { User } from "@birdplan/shared";

type Props = {
  name: string;
  scientificName?: string;
  code: string;
  mutual: boolean;
};

export default function SpeciesHeader({ name, scientificName, code, mutual }: Props) {
  const { trip, canEdit } = useTrip();
  const queryClient = useQueryClient();
  const { myLifelist } = useTripLifelist(trip);

  const canMutate = canEdit && !!code;
  const isCustomList = trip?.viewer?.listMode === "custom";
  const isStarred = !!trip?.targetStars?.includes(code);
  const isSeen = myLifelist.includes(code);

  const worldSeenMutation = useMutation({
    url: `/profile/lifelist/add`,
    method: "POST",
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["/auth/me"] });
      queryClient.invalidateQueries({ queryKey: [`/trips/${trip?._id}`] });
    },
    onMutate: async (data: any) => {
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
    onError: (_e: any, _d: any, ctx: any) => queryClient.setQueryData(["/auth/me"], ctx?.prevData),
  });

  const customSeenMutation = useTripMutation<{ code: string }>({
    url: `/trips/${trip?._id}/participants/${trip?.viewer?.participantId}/seen`,
    method: "POST",
    updateCache: (old, input) => ({
      ...old,
      viewerLifelist: [...(old.viewerLifelist || []), input.code],
    }),
  });

  const addStarMutation = useTripMutation<{ code: string }>({
    url: `/trips/${trip?._id}/targets/add-star`,
    method: "PATCH",
    updateCache: (old, input) => ({
      ...old,
      targetStars: [...(old.targetStars ?? []), input.code],
    }),
  });

  const removeStarMutation = useTripMutation<{ code: string }>({
    url: `/trips/${trip?._id}/targets/remove-star`,
    method: "PATCH",
    updateCache: (old, input) => ({
      ...old,
      targetStars: (old.targetStars || []).filter((it) => it !== input.code),
    }),
  });

  const handleToggleStar = () => {
    if (!canMutate) return;
    if (isStarred) removeStarMutation.mutate({ code });
    else addStarMutation.mutate({ code });
  };

  const handleMarkSeen = () => {
    if (!canMutate || isSeen) return;
    const listLabel = isCustomList ? "your custom list for this trip" : "your life list";
    if (!confirm(`Are you sure you want to add ${name} to ${listLabel}?`)) return;
    if (isCustomList) customSeenMutation.mutate({ code });
    else worldSeenMutation.mutate({ code });
  };

  return (
    <div className="flex items-center gap-2">
      <Button
        variant="nav"
        size="icon-toolbar"
        href={`/${trip?._id}/targets`}
        aria-label="Back to targets"
        title="Back to targets"
        className="shrink-0"
      >
        <ArrowLeft className="size-5" />
      </Button>
      <div className="min-w-0 flex-1">
        <h1 className="text-base font-bold leading-tight text-foreground">
          {name}
          {isSeen && (
            <SeenBadge
              label={isCustomList ? "On your trip list" : "On your life list"}
              className="ml-1.5 align-text-bottom"
            />
          )}
        </h1>
        <div className="flex flex-wrap items-center gap-x-2 text-xs text-muted-foreground">
          {scientificName && <span className="italic">{scientificName}</span>}
          {mutual && <MutualBadge variant="icon" />}
        </div>
      </div>
      <div className="flex shrink-0 items-center gap-2">
        <Button
          variant="outline-white"
          size="icon-toolbar"
          onClick={handleToggleStar}
          disabled={!canMutate}
          aria-pressed={isStarred}
          aria-label="Star species"
          title={isStarred ? "Remove star" : "Star species"}
        >
          <Icon
            name={isStarred ? "star" : "starOutline"}
            className={isStarred ? "text-star" : "text-muted-foreground"}
          />
        </Button>
        <DropdownMenu>
          <KebabMenuTrigger size="icon-toolbar" aria-label="More actions" title="Options" />
          <DropdownMenuContent align="end" className="w-auto min-w-[220px]">
            <DropdownMenuItem onClick={handleMarkSeen} disabled={!canMutate || isSeen}>
              <Check />
              {isSeen ? "Marked as seen" : "Mark as seen"}
            </DropdownMenuItem>
            <DropdownMenuItem
              render={<a href={`https://ebird.org/species/${code}`} target="_blank" rel="noopener noreferrer" />}
            >
              <ExternalLink />
              Species Profile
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
      </div>
    </div>
  );
}
