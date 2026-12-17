import type { LastSeenAge } from "lib/helpers";
import { cn } from "lib/utils";

const colors: Record<LastSeenAge, string> = {
  week: "bg-success",
  month: "bg-warning",
  older: "bg-muted-foreground/50",
};

type Props = {
  age: LastSeenAge;
  className?: string;
};

export default function LastSeenDot({ age, className }: Props) {
  return <span className={cn("size-1.5 shrink-0 rounded-full", colors[age], className)} />;
}
