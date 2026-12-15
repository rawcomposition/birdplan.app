import { useTrip } from "hooks/useTrip";
import { useUser } from "hooks/useUser";
import useTargetView from "hooks/useTargetView";
import { useModal } from "stores/modals";
import OptionsMenu from "components/OptionsMenu";
import { DropdownMenuTrigger } from "components/ui/dropdown-menu";
import { Button } from "components/ui/button";
import { cn } from "lib/utils";
import { Feather, Users, Settings, Download, Send } from "lucide-react";

type Props = {
  className?: string;
};

export default function TripManageMenu({ className }: Props) {
  const { trip, canEdit, participants } = useTrip();
  const { user } = useUser();
  const { view } = useTargetView(trip);
  const { open } = useModal();

  if (!canEdit) return null;

  const viewer = trip?.viewer;
  const viewerMode = viewer?.listMode === "custom" ? "Custom" : "World";

  const items = [
    {
      name: `Life List (${viewerMode})`,
      onClick: viewer ? () => open("manageLifelist", { participantId: viewer.participantId }) : undefined,
      href: viewer ? undefined : `/${trip?._id}/participants`,
      icon: <Feather />,
    },
    {
      name: `Participants${participants ? ` (${participants.length})` : ""}`,
      href: `/${trip?._id}/participants`,
      icon: <Users />,
    },
    {
      name: "Trip Settings",
      href: `/${trip?._id}/settings`,
      icon: <Settings />,
    },
    {
      name: "Export KML",
      href: `${import.meta.env.VITE_API_URL}/trips/${trip?._id}/export?userId=${user?._id}&targets=${view}`,
      icon: <Download />,
    },
    {
      name: "Send to OpenBirding",
      onClick: () => open("openBirding"),
      icon: <Send />,
    },
  ];

  return (
    <OptionsMenu items={items} className="min-w-[240px]">
      <DropdownMenuTrigger
        render={<Button variant="outline-inverse" size="sm" className={cn("rounded-lg", className)} />}
      >
        <Settings className="size-4" />
        <span className="hidden xs:inline">Manage</span>
      </DropdownMenuTrigger>
    </OptionsMenu>
  );
}
