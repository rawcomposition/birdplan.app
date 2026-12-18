import React from "react";
import { SlidersHorizontal } from "lucide-react";
import FilterChip from "components/FilterChip";
import { Button } from "components/ui/button";
import { Popover, PopoverClose, PopoverContent, PopoverTitle, PopoverTrigger } from "components/ui/popover";

type Props = {
  title: string;
  isActive: boolean;
  onClear: () => void;
  className?: string;
  children: React.ReactNode;
};

export default function FilterPopover({ title, isActive, onClear, className, children }: Props) {
  return (
    <Popover>
      <PopoverTrigger
        render={<FilterChip active={isActive} aria-label={title} title="Filters" className="rounded-lg" />}
      >
        <SlidersHorizontal className="size-4" />
      </PopoverTrigger>
      <PopoverContent align="end" className={className}>
        <div className="mb-4 flex items-center justify-between">
          <PopoverTitle>{title}</PopoverTitle>
          {isActive && (
            <PopoverClose render={<Button variant="link" />} onClick={onClear}>
              Clear
            </PopoverClose>
          )}
        </div>
        {children}
      </PopoverContent>
    </Popover>
  );
}
