import React from "react";
import TextareaAutosize from "react-textarea-autosize";
import { cn } from "lib/utils";

type Props = {
  value?: string;
  onSave: (value: string) => void;
  canEdit?: boolean;
  placeholder?: string;
  className?: string;
};

export default function InlineNotes({ value = "", onSave, canEdit, placeholder = "Add notes", className }: Props) {
  const [notes, setNotes] = React.useState(value);
  const [prevValue, setPrevValue] = React.useState(value);

  if (value !== prevValue) {
    setPrevValue(value);
    setNotes(value);
  }

  if (!canEdit) {
    if (!value) return null;
    return <p className={cn("whitespace-pre-wrap text-sm text-secondary-foreground", className)}>{value}</p>;
  }

  return (
    <TextareaAutosize
      placeholder={placeholder}
      aria-label={placeholder}
      value={notes}
      onChange={(e) => setNotes(e.target.value)}
      onBlur={() => notes !== value && onSave(notes)}
      minRows={1}
      maxRows={15}
      className={cn(
        "block w-full resize-none bg-transparent text-base text-secondary-foreground outline-none transition-colors placeholder:text-muted-foreground hover:bg-muted/50 focus:bg-card focus:ring-2 focus:ring-inset focus:ring-ring/50 sm:text-sm",
        !notes && "print:hidden",
        className
      )}
    />
  );
}
