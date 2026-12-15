import React from "react";
import { cn } from "lib/utils";

type Props = React.ComponentProps<"div"> & {
  toolbar?: React.ReactNode;
};

export default function TripPanelContent({ toolbar, className, ...props }: Props) {
  const content = (
    <div
      className={cn(
        "h-full overflow-y-auto px-4 py-4 print:h-auto print:overflow-visible print:p-0",
        toolbar && "h-auto min-h-0 flex-1",
        className
      )}
      {...props}
    />
  );

  if (!toolbar) return content;

  return (
    <div className="flex h-full flex-col print:h-auto">
      <div className="flex shrink-0 flex-col gap-2 border-b border-border bg-background px-3 py-2.5 print:hidden">
        {toolbar}
      </div>
      {content}
    </div>
  );
}
