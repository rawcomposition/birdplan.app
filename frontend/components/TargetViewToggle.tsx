import { TripDetail } from "@birdplan/shared";
import SelectDropdown, { type SelectDropdownVariant } from "components/SelectDropdown";
import useTargetView from "hooks/useTargetView";

type Props = {
  trip?: TripDetail | null;
  compact?: boolean;
  variant?: SelectDropdownVariant;
  align?: "left" | "right";
  className?: string;
};

export default function TargetViewToggle({ trip, compact, variant, align, className }: Props) {
  const { canChoose, view, setView } = useTargetView(trip);

  if (!canChoose) return null;

  return (
    <SelectDropdown
      className={className}
      compact={compact}
      variant={variant}
      align={align}
      value={view}
      onChange={setView}
      options={[
        { value: "group", label: "Group targets" },
        { value: "personal", label: "Personal targets" },
      ]}
    />
  );
}
