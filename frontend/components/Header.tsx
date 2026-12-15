import React from "react";
import { Link, useLocation } from "react-router-dom";
import Icon from "components/Icon";
import { Button } from "components/ui/button";
import { Share2 } from "lucide-react";
import useRealtimeStatus from "hooks/useRealtimeStatus";
import clsx from "clsx";
import { useTrip } from "hooks/useTrip";
import { useModal } from "stores/modals";
import { useUser } from "hooks/useUser";
import AccountDropdown from "components/AccountDropdown";
import BreadcrumbArrow from "components/BreadcrumbArrow";
import Logo from "components/Logo";
import TripManageMenu from "components/TripManageMenu";

export default function Header() {
  const { isOnline } = useRealtimeStatus();
  const { canEdit, trip } = useTrip();
  const { closeAll, open } = useModal();
  const { user } = useUser();

  const { pathname } = useLocation();
  const isSubPage = pathname !== "/trips";
  const tripsHref = user?._id ? "/trips" : "/";
  const navLinks = [
    { to: "/trips", label: "Trips" },
    { to: "/explore", label: "Explore" },
  ];

  const handleShare = (e: React.MouseEvent<HTMLButtonElement>) => {
    e.stopPropagation();
    open("share");
  };

  return (
    <>
      {!isOnline && (
        <div className="bg-gray-800 text-gray-100 text-xs py-1 flex items-center justify-center gap-1.5 shrink-0 print:hidden">
          <span className="size-1.5 rounded-full bg-warning" />
          You're offline
        </div>
      )}
      <header className="bg-gray-700 h-[60px] shrink-0 flex items-center print:hidden" onClick={closeAll}>
        <Link
          to={user?._id ? "/trips" : "/"}
          className={clsx("sm:w-60 flex items-center shrink-0", isSubPage && "hidden md:flex")}
        >
          <Logo className="w-[50px] mr-4 ml-6 mb-[-2px] text-gray-950 [--logo-outline:white]" />
          <h1 className="text-center text-white font-logo text-2xl">BirdPlan.app</h1>
        </Link>
        {isSubPage && (
          <Link to={tripsHref} className="md:hidden pl-3 pr-5 py-3">
            <Icon name="angleLeft" className="text-gray-300 text-2xl flex items-center" />
          </Link>
        )}
        <div className="mr-auto gap-8 items-center flex min-w-0">
          {!trip && user?._id && (
            <nav className="flex items-center gap-1">
              {navLinks.map(({ to, label }) => (
                <Link
                  key={to}
                  to={to}
                  className={clsx(
                    "relative px-3 sm:px-4 py-1.5 font-medium transition-colors after:absolute after:inset-x-3 sm:after:inset-x-4 after:bottom-0 after:h-0.5 after:rounded-full after:bg-primary after:transition-opacity",
                    pathname === to ? "text-white after:opacity-100" : "text-gray-300 hover:text-white after:opacity-0"
                  )}
                >
                  {label}
                </Link>
              ))}
            </nav>
          )}
          {trip && (
            <nav className="flex items-center min-w-0">
              <Link
                to={tripsHref}
                className="text-gray-300 hover:text-white px-5 py-1.5 hidden md:flex items-center font-medium"
              >
                Trips
              </Link>
              <BreadcrumbArrow className="hidden md:block text-gray-400" />
              <h1 className="text-white pr-5 md:pl-5 py-1.5 truncate font-medium">{trip.name}</h1>
            </nav>
          )}
        </div>
        {canEdit && (
          <div className="ml-auto mr-3 sm:mr-4 flex items-center gap-2">
            <Button type="button" variant="outline-inverse" size="sm" className="rounded-lg" onClick={handleShare}>
              <Share2 className="size-4" />
              <span className="hidden xs:inline">Share</span>
            </Button>
            {trip && <TripManageMenu />}
          </div>
        )}
        <AccountDropdown className="ml-auto md:ml-0 sm:mr-8 mr-6 flex items-center" />
      </header>
    </>
  );
}
