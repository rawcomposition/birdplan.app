import React from "react";
import { useModal } from "stores/modals";

export default function useCloseOnOutsideClick() {
  const { closeAll } = useModal();
  return (e: React.MouseEvent<HTMLElement>) => {
    const target = e.target as HTMLElement;
    if (!e.currentTarget.contains(target)) return;
    if (
      !target.closest("button") &&
      !target.closest("a") &&
      !target.closest('[role="button"]') &&
      !target.closest(".mapboxgl-canvas")
    ) {
      closeAll();
    }
  };
}
