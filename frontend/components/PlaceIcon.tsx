import { cn } from "lib/utils";

type Props = {
  image: string;
  className?: string;
};

export default function PlaceIcon({ image, className }: Props) {
  return <img src={`/markers/${image}.png`} alt="" className={cn("size-4.5 shrink-0", className)} />;
}
