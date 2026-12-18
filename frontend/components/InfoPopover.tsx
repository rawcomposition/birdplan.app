import React from "react";
import { Info } from "lucide-react";
import { Popover, PopoverContent, PopoverTrigger } from "components/ui/popover";

type Props = {
  label: string;
  children: React.ReactNode;
};

export default function InfoPopover({ label, children }: Props) {
  return (
    <Popover>
      <PopoverTrigger
        aria-label={label}
        className="rounded-full text-muted-foreground transition-colors hover:text-foreground"
      >
        <Info className="size-3.5" />
      </PopoverTrigger>
      <PopoverContent align="end" className="w-64 text-xs text-secondary-foreground">
        {children}
      </PopoverContent>
    </Popover>
  );
}
