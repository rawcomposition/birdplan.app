import React from "react";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "lib/utils";
import Icon from "components/Icon";
import {
  DropdownMenu,
  DropdownMenuTrigger,
  DropdownMenuContent,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
} from "components/ui/dropdown-menu";

const buttonStyle =
  "border bg-card font-medium text-secondary-foreground hover:bg-muted/50 data-popup-open:bg-muted/50";

const triggerVariants = cva("group/trigger inline-flex items-center whitespace-nowrap", {
  variants: {
    variant: {
      pill: cn("rounded-full", buttonStyle),
      toolbar: cn("rounded-lg", buttonStyle),
      heading: "h-7 gap-1.5 px-1 text-base font-bold text-foreground",
    },
    compact: { true: "", false: "" },
  },
  compoundVariants: [
    { variant: ["pill", "toolbar"], compact: false, class: "h-9 gap-1.5 px-3 text-sm" },
    { variant: ["pill", "toolbar"], compact: true, class: "h-6 gap-1 px-2.5 text-xs" },
  ],
  defaultVariants: { variant: "pill", compact: false },
});

export type SelectDropdownVariant = VariantProps<typeof triggerVariants>["variant"];

export type SelectOption<T extends string> = {
  value: T;
  label: string;
};

type Props<T extends string> = {
  value: T;
  onChange: (value: T) => void;
  options: SelectOption<T>[];
  label?: string;
  compact?: boolean;
  variant?: SelectDropdownVariant;
  align?: "left" | "right";
  className?: string;
  children?: React.ReactNode;
};

export default function SelectDropdown<T extends string>({
  value,
  onChange,
  options,
  label,
  compact,
  variant,
  align = "right",
  className,
  children,
}: Props<T>) {
  const current = options.find((o) => o.value === value) ?? options[0];

  return (
    <DropdownMenu>
      <DropdownMenuTrigger className={cn(triggerVariants({ variant, compact }), className)}>
        {label && <span className="font-normal text-muted-foreground">{label}</span>}
        <span className={cn(label && "font-semibold text-foreground")}>{current?.label}</span>
        <Icon
          name="angleDown"
          className={cn(
            "text-muted-foreground",
            compact ? "text-[9px]" : "text-[10px]",
            variant === "heading" &&
              "transition-colors group-hover/trigger:text-foreground group-data-popup-open/trigger:text-foreground"
          )}
        />
      </DropdownMenuTrigger>
      <DropdownMenuContent align={align === "right" ? "end" : "start"} className="min-w-[200px]">
        <DropdownMenuRadioGroup value={value} onValueChange={(next) => onChange(next as T)}>
          {options.map((option) => (
            <DropdownMenuRadioItem key={option.value} value={option.value} closeOnClick>
              {option.label}
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
        {children && (
          <>
            <DropdownMenuSeparator />
            {children}
          </>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
