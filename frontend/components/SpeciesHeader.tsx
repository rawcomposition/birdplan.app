import Icon from "components/Icon";
import { ArrowLeft } from "lucide-react";
import { Button } from "components/ui/button";
import MutualBadge from "components/MutualBadge";
import SeenBadge from "components/SeenBadge";
import SpeciesMenu from "components/SpeciesMenu";
import useTripLifelist from "hooks/useTripLifelist";
import { useTrip } from "hooks/useTrip";
import useTripMutation from "hooks/useTripMutation";

type Props = {
  name: string;
  scientificName?: string;
  code: string;
  mutual: boolean;
};

export default function SpeciesHeader({ name, scientificName, code, mutual }: Props) {
  const { trip, canEdit } = useTrip();
  const { myLifelist } = useTripLifelist(trip);

  const canMutate = canEdit && !!code;
  const isCustomList = trip?.viewer?.listMode === "custom";
  const isStarred = !!trip?.targetStars?.includes(code);
  const isSeen = myLifelist.includes(code);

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
        <SpeciesMenu name={name} code={code} size="icon-toolbar" />
      </div>
    </div>
  );
}
