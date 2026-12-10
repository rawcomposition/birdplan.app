import { Pentagon, X } from "lucide-react";
import { LngLat } from "@birdplan/shared";
import Field from "components/Field";
import { Button } from "components/ui/button";
import { getAreaOutlinePoints } from "lib/customArea";
import { useModal } from "stores/modals";

type Props = {
  region: string;
  regionLabel: string;
  value: LngLat[] | null;
  hotspotCount?: number;
  onChange: (area: LngLat[] | null) => void;
};

export default function CustomAreaField({ region, regionLabel, value, hotspotCount, onChange }: Props) {
  const { open } = useModal();
  const isOutsideRegion = hotspotCount === 0;

  const openEditor = () =>
    open("customArea", { region, regionLabel, initialArea: isOutsideRegion ? null : value, onSave: onChange });

  return (
    <Field label="Custom area" isOptional>
      {value ? (
        <div className="flex items-center gap-3 rounded-[13px] border-[1.5px] border-border bg-card p-2 pr-3">
          <button
            type="button"
            onClick={openEditor}
            className="h-14 w-20 shrink-0 rounded-lg bg-primary/5 transition-colors hover:bg-primary/10"
            aria-label="Edit custom area"
          >
            <svg viewBox="0 0 80 56" className="h-full w-full" aria-hidden="true">
              <polygon
                points={getAreaOutlinePoints(value, 80, 56, 8)}
                className="fill-primary/15 stroke-primary"
                strokeWidth={1.5}
                strokeLinejoin="round"
              />
            </svg>
          </button>
          <div className="min-w-0 flex-1">
            {isOutsideRegion ? (
              <p className="text-sm font-semibold text-destructive">Outside the selected region</p>
            ) : (
              <p className="text-sm font-semibold text-foreground tabular-nums">
                {hotspotCount === undefined
                  ? "Area drawn"
                  : `${hotspotCount.toLocaleString()} ${hotspotCount === 1 ? "hotspot" : "hotspots"} inside`}
              </p>
            )}
            <p className="text-xs text-muted-foreground">
              {isOutsideRegion ? "Redraw the area or remove it." : "Hotspots and targets are limited to this area."}
            </p>
          </div>
          <Button variant="outline" size="sm" onClick={openEditor}>
            Edit
          </Button>
          <Button variant="ghost" size="icon" onClick={() => onChange(null)} aria-label="Remove custom area">
            <X className="size-4" />
          </Button>
        </div>
      ) : (
        <button
          type="button"
          onClick={openEditor}
          className="flex w-full items-center gap-3 rounded-[13px] border-[1.5px] border-dashed border-input px-4 py-3 text-left transition-colors hover:border-primary/50 hover:bg-primary/5"
        >
          <span className="flex size-9 shrink-0 items-center justify-center rounded-full bg-primary/10 text-primary">
            <Pentagon className="size-[18px]" />
          </span>
          <span className="min-w-0">
            <span className="block text-sm font-semibold text-foreground">Draw a custom area</span>
            <span className="block text-xs text-muted-foreground">
              Only birding part of {regionLabel}? Outline it to narrow down hotspots and targets.
            </span>
          </span>
        </button>
      )}
    </Field>
  );
}
