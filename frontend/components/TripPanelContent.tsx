import React from "react";
import PanelToolbar from "components/PanelToolbar";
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
      <PanelToolbar>{toolbar}</PanelToolbar>
      {content}
    </div>
  );
}
