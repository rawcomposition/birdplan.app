import { Link, useLocation } from "react-router-dom";
import { cn } from "lib/utils";
import { useTrip } from "hooks/useTrip";
import { tabsTriggerVariants } from "components/ui/tabs";
import Icon from "components/Icon";
import { IconNameT } from "lib/icons";

const links: { name: string; slug: string; icon: IconNameT }[] = [
  { name: "Hotspots", slug: "", icon: "mapFlat" },
  { name: "Targets", slug: "targets", icon: "bullseye" },
  { name: "Itinerary", slug: "itinerary", icon: "calendar" },
];

export default function TripNav() {
  const { trip } = useTrip();
  const { pathname } = useLocation();
  const active = pathname.split("/")[2] ?? "";

  return (
    <nav className="flex shrink-0 border-b border-border px-4 print:hidden">
      {links.map(({ name, slug, icon }) => (
        <Link
          key={slug}
          to={`/${trip?._id}${slug ? `/${slug}` : ""}`}
          data-active={active === slug ? "" : undefined}
          className={cn(
            tabsTriggerVariants({ variant: "underline" }),
            "flex-1 justify-center text-secondary-foreground data-active:text-foreground",
          )}
        >
          <Icon name={icon} className="text-muted-foreground" />
          {name}
        </Link>
      ))}
    </nav>
  );
}
