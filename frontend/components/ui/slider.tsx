import { Slider as SliderPrimitive } from "@base-ui/react/slider";

import { cn } from "lib/utils";

type Props = Omit<SliderPrimitive.Root.Props<number>, "children" | "aria-label"> & {
  "aria-label": string;
};

function Slider({ className, "aria-label": ariaLabel, ...props }: Props) {
  return (
    <SliderPrimitive.Root data-slot="slider" thumbAlignment="edge" className={cn("w-full", className)} {...props}>
      <SliderPrimitive.Control className="relative flex h-5 w-full touch-none items-center select-none data-disabled:opacity-50">
        <SliderPrimitive.Track
          data-slot="slider-track"
          className="relative h-1.5 w-full grow rounded-full bg-muted-foreground/30 select-none"
        >
          <SliderPrimitive.Indicator data-slot="slider-range" className="h-full rounded-full bg-primary select-none" />
          <SliderPrimitive.Thumb
            data-slot="slider-thumb"
            aria-label={ariaLabel}
            className="relative block size-5 shrink-0 rounded-full border border-border bg-white shadow-sm ring-ring/50 transition-shadow select-none after:absolute after:-inset-2 has-focus-visible:ring-3"
          />
        </SliderPrimitive.Track>
      </SliderPrimitive.Control>
    </SliderPrimitive.Root>
  );
}

export { Slider };
