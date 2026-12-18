import { Link, useLocation } from "react-router-dom";
import { cn } from "lib/utils";
import { useTrip } from "hooks/useTrip";
import { tabsTriggerVariants } from "components/ui/tabs";
import Icon from "components/Icon";
import { IconNameT } from "lib/icons";

const links: { name: string; slug: string; icon: IconNameT }[] = [
  { name: "Places", slug: "", icon: "mapFlat" },
  { name: "Targets", slug: "targets", icon: "bullseye" },
  { name: "Itinerary", slug: "itinerary", icon: "calendar" },
];

export default function TripNav() {
  const { trip } = useTrip();
  const { pathname } = useLocation();
  const active = pathname.split("/")[2] ?? "";

  return (
    <nav className="flex shrink-0 border-b border-border px-1.5 print:hidden">
      {links.map(({ name, slug, icon }) => (
        <Link
          key={slug}
          to={`/${trip?._id}${slug ? `/${slug}` : ""}`}
          data-active={active === slug ? "" : undefined}
          className={cn(
            tabsTriggerVariants({ variant: "underline" }),
            "px-3 text-secondary-foreground hover:text-foreground data-active:text-primary-hover",
          )}
        >
          <Icon name={icon} />
          {name}
        </Link>
      ))}
    </nav>
  );
}
