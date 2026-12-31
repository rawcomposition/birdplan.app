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
  const openEditor = () => open("customArea", { region, regionLabel, initialArea: value, onSave: onChange });

  return (
    <Field label="Refine area" isOptional isGroup>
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
                className="fill-link/15 stroke-link"
                strokeWidth={1.5}
                strokeLinejoin="round"
              />
            </svg>
          </button>
          <div className="min-w-0 flex-1">
            <p className="text-sm font-semibold text-foreground tabular-nums">
              {hotspotCount === undefined
                ? "Area drawn"
                : `${hotspotCount.toLocaleString()} ${hotspotCount === 1 ? "hotspot" : "hotspots"} inside`}
            </p>
            <p className="hidden text-xs text-muted-foreground sm:block">
              Hotspots and targets are limited to this area.
            </p>
          </div>
          <Button variant="link" className="text-sm" onClick={openEditor}>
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
          className="flex w-full items-center gap-3 rounded-[13px] border-[1.5px] border-dashed border-input px-4 py-3 text-left transition-colors hover:border-ring hover:bg-primary/5"
        >
          <span className="flex size-9 shrink-0 items-center justify-center rounded-full bg-primary/10 text-link">
            <Pentagon className="size-4" />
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
