import React from "react";
import { SearchIcon } from "lucide-react";
import { Input } from "components/ui/input";
import { cn } from "lib/utils";

type Props = Omit<React.ComponentProps<"input">, "type" | "size">;

export default function SearchInput({ className, ...props }: Props) {
  return (
    <div className={cn("relative", className)}>
      <SearchIcon className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-muted-foreground" />
      <Input size="sm" type="search" className="pl-9" {...props} />
    </div>
  );
}
