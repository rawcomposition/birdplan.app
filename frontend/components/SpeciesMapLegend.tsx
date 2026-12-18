import LastSeenDot from "components/LastSeenDot";
import MapLegend from "components/MapLegend";
import type { LastSeenAge } from "lib/helpers";

const items: { age: LastSeenAge; label: string }[] = [
  { age: "week", label: "7 days" },
  { age: "month", label: "30 days" },
  { age: "older", label: "Older" },
];

type Props = {
  showPersonal: boolean;
};

export default function SpeciesMapLegend({ showPersonal }: Props) {
  return (
    <MapLegend>
      <span className="font-semibold text-foreground">Last seen</span>
      {items.map(({ age, label }) => (
        <span key={age} className="flex items-center gap-1.5">
          <LastSeenDot age={age} className="size-2.5" />
          {label}
        </span>
      ))}
      {showPersonal && (
        <span className="flex items-center gap-1.5">
          <span className="flex items-center gap-0.5">
            <LastSeenDot age="week" />
            <LastSeenDot age="month" />
          </span>
          Personal location
        </span>
      )}
    </MapLegend>
  );
}
