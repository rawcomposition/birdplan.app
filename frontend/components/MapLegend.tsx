import React from "react";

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
  children: React.ReactNode;
};

export default function MapLegend({ children }: Props) {
  return (
    <div
      ref={reserveLogoSpace}
      className="absolute bottom-3 left-3 z-10 hidden max-w-[calc(100%-5rem)] flex-wrap items-center gap-x-3 gap-y-1 rounded-lg border border-input bg-card px-3 py-2 text-xs text-secondary-foreground shadow-md md:flex"
    >
      {children}
    </div>
  );
}
