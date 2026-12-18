import React from "react";

type Props = {
  label: string;
  children: React.ReactNode;
};

export default function FilterField({ label, children }: Props) {
  return (
    <div>
      <div className="mb-2 text-xs font-semibold uppercase tracking-wide text-muted-foreground">{label}</div>
      {children}
    </div>
  );
}
