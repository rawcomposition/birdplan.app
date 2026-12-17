import LastSeenDot from "components/LastSeenDot";
import { dateTimeToRelative, getLastSeenAge } from "lib/helpers";

type Props = {
  date?: string;
  regionCode: string;
  isLoading?: boolean;
};

export default function LastSeen({ date, regionCode, isLoading }: Props) {
  if (!date && isLoading) return <span className="truncate">Loading last seen…</span>;

  const label = date ? dateTimeToRelative(date, regionCode, true).toLowerCase() : "> 30 days ago";

  return (
    <span className="flex min-w-0 items-center gap-1.5">
      <LastSeenDot age={getLastSeenAge(date, regionCode)} />
      <span className="truncate">Seen {label}</span>
    </span>
  );
}
