import MinStepper from "components/MinStepper";
import { HotspotFilters } from "stores/hotspotFilterPreferences";

const FIELDS: { key: keyof HotspotFilters; label: string; steps: number[] }[] = [
  { key: "minChecklists", label: "Minimum checklists", steps: [0, 1, 5, 10, 25, 50, 100, 250, 500, 1000] },
  { key: "minSpecies", label: "Minimum species", steps: [0, 25, 50, 100, 150, 200, 250, 300, 400] },
];

type Props = {
  filters: HotspotFilters;
  onChange: (filters: Partial<HotspotFilters>) => void;
};

export default function HotspotFilterFields({ filters, onChange }: Props) {
  return (
    <div className="flex flex-col gap-4">
      {FIELDS.map(({ key, label, steps }) => (
        <div key={key}>
          <div className="mb-2 text-xs font-semibold uppercase tracking-wide text-muted-foreground">{label}</div>
          <MinStepper value={filters[key]} onChange={(value) => onChange({ [key]: value })} steps={steps} min={0} />
        </div>
      ))}
    </div>
  );
}
