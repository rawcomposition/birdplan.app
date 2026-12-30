import SelectDropdown, { type SelectDropdownVariant } from "components/SelectDropdown";
import { useTrip } from "hooks/useTrip";
import { useTargetPreferencesStore } from "stores/targetPreferences";

type Props = {
  compact?: boolean;
  variant?: SelectDropdownVariant;
  align?: "left" | "right";
  className?: string;
};

export default function TargetPeriodSelect({ compact, variant, align, className }: Props) {
  const { dateRangeLabel } = useTrip();
  const { period, setPeriod } = useTargetPreferencesStore();

  if (!dateRangeLabel) return null;

  return (
    <SelectDropdown
      className={className}
      compact={compact}
      variant={variant}
      align={align}
      value={period}
      onChange={setPeriod}
      options={[
        { value: "all", label: "All year" },
        { value: "trip", label: dateRangeLabel },
      ]}
    />
  );
}
