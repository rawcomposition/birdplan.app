import React from "react";
import { cn } from "lib/utils";

type Props = React.ComponentProps<"div">;

export default function TripPanelContent({ className, ...props }: Props) {
  return (
    <div
      className={cn("h-full overflow-y-auto px-4 py-4 print:h-auto print:overflow-visible print:p-0", className)}
      {...props}
    />
  );
}
