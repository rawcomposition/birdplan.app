import { Link } from "react-router-dom";
import Icon from "components/Icon";
import MiniFrequencyChart from "components/MiniFrequencyChart";
import SpeciesThumb from "components/SpeciesThumb";
import MutualBadge from "components/MutualBadge";
import { dateTimeToRelative, getDaysSince } from "lib/helpers";
import { cn } from "lib/utils";
import type { Target } from "@birdplan/shared";
import type { RecentSpecies } from "lib/types";

const RECENT_DAYS = 7;

type PropsT = Target & {
  samples?: number[];
  isMutual?: boolean;
  tripId?: string;
  regionCode: string;
  startMonth?: number;
  endMonth?: number;
  canEdit?: boolean;
  isStarred?: boolean;
  img?: { url: string; by?: string };
  lastReport?: RecentSpecies;
  loadingRecent?: boolean;
  showLastSeen?: boolean;
  addStar: (input: { code: string }) => void;
  removeStar: (input: { code: string }) => void;
};

export default function TargetRow({
  code,
  name,
  frequency,
  obs,
  samples,
  isMutual,
  tripId,
  regionCode,
  startMonth,
  endMonth,
  canEdit,
  isStarred,
  img,
  lastReport,
  loadingRecent,
  showLastSeen = true,
  addStar,
  removeStar,
}: PropsT) {
  const monthly =
    obs && samples ? obs.map((o, i) => (samples[i] > 0 ? Math.round((o / samples[i]) * 1000) / 10 : 0)) : null;

  const speciesUrl = `/${tripId}/targets/${code}`;
  const lastSeenDate = lastReport?.date;
  const isLoadingLastSeen = !lastSeenDate && loadingRecent;
  const lastSeen = lastSeenDate ? dateTimeToRelative(lastSeenDate, regionCode, true).toLowerCase() : "> 30 days ago";
  const isRecent = !!lastSeenDate && getDaysSince(lastSeenDate, regionCode) <= RECENT_DAYS;
  const mutualBadge = isMutual && <MutualBadge variant="icon" className="relative z-10 cursor-pointer" />;

  const handleToggleStar = () => {
    if (isStarred) removeStar({ code });
    else addStar({ code });
  };

  return (
    <div className="relative flex min-h-13 items-center gap-2.5 border-b border-border/70 py-1.5 pl-4 pr-2.5 transition-colors hover:bg-primary/5">
      <SpeciesThumb img={img} name={name} className="w-11 shrink-0 rounded-md" />
      <div className="min-w-0 flex-1">
        <Link
          to={speciesUrl}
          className="flex min-w-0 items-center gap-1.5 text-sm font-medium text-foreground after:absolute after:inset-0"
        >
          <span className="truncate">{name}</span>
          {!showLastSeen && mutualBadge}
        </Link>
        {showLastSeen && (
          <div className="flex items-center gap-1.5 text-xs text-muted-foreground">
            {!isLoadingLastSeen && (
              <span
                className={cn(
                  "size-1.5 shrink-0 rounded-full",
                  lastSeenDate ? (isRecent ? "bg-success" : "bg-warning") : "bg-muted-foreground/50"
                )}
              />
            )}
            <span className="truncate">{isLoadingLastSeen ? "Loading last seen…" : `Seen ${lastSeen}`}</span>
            {mutualBadge}
          </div>
        )}
      </div>
      <div className="flex shrink-0 items-center">
        {monthly && (
          <Link to={speciesUrl} tabIndex={-1} aria-hidden className="relative mr-1.5 hidden xs:block">
            <MiniFrequencyChart monthly={monthly} startMonth={startMonth} endMonth={endMonth} />
          </Link>
        )}
        <span className="w-11 text-center text-sm font-bold tabular-nums text-foreground">{frequency}%</span>
        <button
          type="button"
          onClick={handleToggleStar}
          disabled={!canEdit}
          aria-label={isStarred ? "Remove star" : "Add star"}
          className="relative flex size-7 items-center justify-center"
        >
          <Icon
            name={isStarred ? "star" : "starOutline"}
            className={isStarred ? "text-star" : "text-muted-foreground"}
          />
        </button>
      </div>
    </div>
  );
}
