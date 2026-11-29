import React from "react";

const positions = new Map<string, number>();

export default function useScrollRestore(key?: string) {
  const ref = React.useCallback(
    (el: HTMLElement | null) => {
      if (el && key) el.scrollTop = positions.get(key) ?? 0;
    },
    [key]
  );

  const onScroll = (e: React.UIEvent<HTMLElement>) => {
    if (key) positions.set(key, e.currentTarget.scrollTop);
  };

  return { ref, onScroll };
}
