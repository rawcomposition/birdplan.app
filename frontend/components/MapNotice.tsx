import React from "react";
import { Button } from "components/ui/button";
import { XIcon } from "lucide-react";

type Props = {
  children: React.ReactNode;
  onDismiss: () => void;
  dismissLabel: string;
};

export default function MapNotice({ children, onDismiss, dismissLabel }: Props) {
  return (
    <div className="pointer-events-none absolute inset-x-3 top-3 z-10 flex justify-center pr-13 sm:pl-13">
      <div className="pointer-events-auto flex h-10 min-w-0 items-center gap-1 rounded-full border border-input bg-card pr-0.75 pl-3.5 text-sm text-secondary-foreground shadow-md md:h-9 md:pr-px">
        <span className="truncate">{children}</span>
        <Button
          variant="ghost"
          size="icon"
          className="shrink-0"
          onClick={onDismiss}
          aria-label={dismissLabel}
          title={dismissLabel}
        >
          <XIcon className="size-4" />
        </Button>
      </div>
    </div>
  );
}
