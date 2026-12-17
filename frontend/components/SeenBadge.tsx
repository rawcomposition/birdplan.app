import { Check } from "lucide-react";
import { cn } from "lib/utils";
import { Tooltip, TooltipTrigger, TooltipContent } from "components/ui/tooltip";

type Props = {
  label: string;
  className?: string;
};

export default function SeenBadge({ label, className }: Props) {
  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <span
            aria-label={label}
            className={cn("inline-flex shrink-0 cursor-default items-center text-success", className)}
          >
            <Check className="size-4" strokeWidth={3} />
          </span>
        }
      />
      <TooltipContent>{label}</TooltipContent>
    </Tooltip>
  );
}
