import React from "react";
import { useModal } from "stores/modals";

const INTERACTIVE_SELECTOR = 'button, a, input, textarea, select, [role="button"], .mapboxgl-canvas';

export default function useCloseOnOutsideClick() {
  const { closeAll } = useModal();
  return (e: React.MouseEvent<HTMLElement>) => {
    const target = e.target as HTMLElement;
    if (!e.currentTarget.contains(target)) return;
    if (!target.closest(INTERACTIVE_SELECTOR)) closeAll();
  };
}
