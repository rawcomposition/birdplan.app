import { Link } from "react-router-dom";
import Icon from "components/Icon";
import MonthlyFrequencyChart from "components/MonthlyFrequencyChart";
import SpeciesThumb from "components/SpeciesThumb";
import MutualBadge from "components/MutualBadge";
import { dateTimeToRelative } from "lib/helpers";
import type { Target } from "@birdplan/shared";
import type { RecentSpecies } from "lib/types";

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

  const lastSeen = lastReport?.date
    ? dateTimeToRelative(lastReport.date, regionCode, true)
    : loadingRecent
      ? "Loading last seen…"
      : "> 30 days ago";

  const handleToggleStar = () => {
    if (isStarred) removeStar({ code });
    else addStar({ code });
  };

  return (
    <div className="relative flex items-center gap-2.5 border-b border-border/70 px-4 py-1.5 transition-colors hover:bg-primary/5">
      <SpeciesThumb img={img} name={name} className="w-11 shrink-0 rounded-md" />
      <div className="min-w-0 flex-1">
        <Link
          to={`/${tripId}/targets/${code}`}
          className="flex min-w-0 items-center gap-1.5 text-sm font-medium text-foreground after:absolute after:inset-0"
        >
          <span className="truncate">{name}</span>
          {isMutual && <MutualBadge variant="icon" className="relative z-10 cursor-pointer" />}
        </Link>
        {showLastSeen && <p className="truncate text-xs text-muted-foreground">Last seen {lastSeen}</p>}
      </div>
      {monthly && (
        <MonthlyFrequencyChart
          monthly={monthly}
          startMonth={startMonth}
          endMonth={endMonth}
          variant="mini"
          className="hidden w-16 shrink-0 xs:block"
        />
      )}
      <span className="w-11 shrink-0 text-right text-sm font-bold tabular-nums text-foreground">{frequency}%</span>
      <button
        type="button"
        onClick={handleToggleStar}
        disabled={!canEdit}
        aria-label={isStarred ? "Remove star" : "Add star"}
        className="relative flex size-7 shrink-0 items-center justify-center"
      >
        <Icon name={isStarred ? "star" : "starOutline"} className={isStarred ? "text-star" : "text-muted-foreground"} />
      </button>
    </div>
  );
}
