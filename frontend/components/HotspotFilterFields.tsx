import FilterField from "components/FilterField";
import MinStepper from "components/MinStepper";
import { HotspotFilters } from "stores/hotspotFilterPreferences";

const FIELDS: { key: keyof HotspotFilters; label: string; steps: number[] }[] = [
  { key: "minChecklists", label: "Minimum checklists", steps: [0, 1, 5, 10, 25, 50, 100, 250, 500, 1000] },
  { key: "minSpecies", label: "Minimum species", steps: [0, 25, 50, 100, 150, 200, 250, 300, 400] },
];

type Props = {
  filters: HotspotFilters;
  onChange: (filters: Partial<HotspotFilters>) => void;
  keys?: (keyof HotspotFilters)[];
};

export default function HotspotFilterFields({ filters, onChange, keys }: Props) {
  return (
    <div className="flex flex-col gap-4">
      {FIELDS.filter(({ key }) => !keys || keys.includes(key)).map(({ key, label, steps }) => (
        <FilterField key={key} label={label}>
          <MinStepper value={filters[key]} onChange={(value) => onChange({ [key]: value })} steps={steps} min={0} />
        </FilterField>
      ))}
    </div>
  );
}
