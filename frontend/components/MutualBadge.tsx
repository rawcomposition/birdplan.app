import { cn } from "lib/utils";
import Icon from "components/Icon";
import { Tooltip, TooltipTrigger, TooltipContent } from "components/ui/tooltip";

const TOOLTIP = "Mutual target — everyone in your group still needs this species";

type Props = {
  size?: "xs" | "sm" | "md";
  variant?: "badge" | "icon";
  className?: string;
};

export default function MutualBadge({ size = "sm", variant = "badge", className }: Props) {
  const iconOnly = variant === "icon";
  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <span
            aria-label="Mutual target"
            className={cn(
              "inline-flex shrink-0 cursor-default items-center justify-center",
              iconOnly
                ? cn("text-success", size === "md" ? "text-[15px]" : "text-[13px]")
                : cn(
                    "rounded-full bg-success text-white shadow-xs ring-1 ring-success/20",
                    { xs: "size-4 text-[9px]", sm: "size-5 text-[11px]", md: "size-6 text-[12px]" }[size]
                  ),
              className
            )}
          >
            <Icon name="userFriends" />
          </span>
        }
      />
      <TooltipContent className="max-w-[16rem] text-center">{TOOLTIP}</TooltipContent>
    </Tooltip>
  );
}
