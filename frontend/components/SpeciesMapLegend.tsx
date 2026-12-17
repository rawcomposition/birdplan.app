import LastSeenDot from "components/LastSeenDot";
import type { LastSeenAge } from "lib/helpers";

const items: { age: LastSeenAge; label: string }[] = [
  { age: "week", label: "7 days" },
  { age: "month", label: "30 days" },
  { age: "older", label: "Older" },
];

const reserveLogoSpace = (legend: HTMLDivElement | null) => {
  const container = legend?.parentElement;
  if (!legend || !container) return;
  const observer = new ResizeObserver(() => {
    container.style.setProperty("--map-legend-height", `${legend.offsetHeight}px`);
  });
  observer.observe(legend);
  return () => {
    observer.disconnect();
    container.style.removeProperty("--map-legend-height");
  };
};

type Props = {
  showPersonal: boolean;
};

export default function SpeciesMapLegend({ showPersonal }: Props) {
  return (
    <div
      ref={reserveLogoSpace}
      className="absolute top-3 left-3 z-10 flex max-w-[calc(100%-5rem)] flex-wrap items-center gap-x-3 gap-y-1 rounded-lg border border-input bg-card px-3 py-2 text-xs text-secondary-foreground shadow-md sm:left-16 md:top-auto md:bottom-3 md:left-3"
    >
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
    </div>
  );
}
