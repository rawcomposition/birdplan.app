import React from "react";
import { flushSync } from "react-dom";
import TextareaAutosize from "react-textarea-autosize";
import { Pencil } from "lucide-react";
import LinkedText from "components/LinkedText";
import { Button } from "components/ui/button";
import { cn } from "lib/utils";

type Props = {
  value?: string;
  onSave: (value: string) => void;
  canEdit?: boolean;
  placeholder?: string;
  variant?: "plain" | "boxed";
  className?: string;
};

const getCaretOffset = (container: HTMLElement) => {
  const selection = window.getSelection();
  if (!selection?.focusNode || !container.contains(selection.focusNode)) return undefined;
  const range = document.createRange();
  range.setStart(container, 0);
  range.setEnd(selection.focusNode, selection.focusOffset);
  return range.toString().length;
};

export default function InlineNotes({
  value = "",
  onSave,
  canEdit,
  placeholder = "Add notes",
  variant = "plain",
  className,
}: Props) {
  const textareaRef = React.useRef<HTMLTextAreaElement>(null);
  const textRef = React.useRef<HTMLParagraphElement>(null);
  const [isEditing, setIsEditing] = React.useState(false);
  const [notes, setNotes] = React.useState(value);
  const [prevValue, setPrevValue] = React.useState(value);

  if (!isEditing && value !== prevValue) {
    setPrevValue(value);
    setNotes(value);
  }

  if (!canEdit) {
    if (!value) return null;
    return (
      <p className={cn("whitespace-pre-wrap wrap-anywhere text-sm text-secondary-foreground", className)}>
        <LinkedText text={value} />
      </p>
    );
  }

  const startEditing = (caretOffset = notes.length) => {
    flushSync(() => setIsEditing(true));
    textareaRef.current?.focus();
    textareaRef.current?.setSelectionRange(caretOffset, caretOffset);
  };

  const handleTextClick = (e: React.MouseEvent<HTMLElement>) => {
    const isLink = (e.target as HTMLElement).closest("a");
    const isSelectingText = window.getSelection()?.isCollapsed === false;
    if (isLink || isSelectingText) return;
    startEditing(textRef.current ? getCaretOffset(textRef.current) : undefined);
  };

  const handleBlur = () => {
    setIsEditing(false);
    if (notes !== prevValue) onSave(notes);
  };

  const classes = cn(
    "w-full text-base text-secondary-foreground transition-colors hover:bg-muted/50 sm:text-sm",
    variant === "boxed" && "rounded-md border border-border px-3 py-2",
    className
  );

  if (isEditing || !notes) {
    return (
      <TextareaAutosize
        ref={textareaRef}
        placeholder={placeholder}
        aria-label={placeholder}
        value={notes}
        onChange={(e) => setNotes(e.target.value)}
        onFocus={() => setIsEditing(true)}
        onBlur={handleBlur}
        minRows={1}
        maxRows={15}
        className={cn(
          "block resize-none bg-transparent outline-none placeholder:text-muted-foreground focus:bg-card",
          variant === "boxed"
            ? "focus:border-ring focus:ring-3 focus:ring-ring/15"
            : "focus:ring-2 focus:ring-inset focus:ring-ring/50",
          !notes && "print:hidden",
          classes
        )}
      />
    );
  }

  return (
    <div className={cn("flex cursor-text items-start gap-2", classes)} onClick={handleTextClick}>
      <p ref={textRef} className="min-w-0 flex-1 whitespace-pre-wrap wrap-anywhere">
        <LinkedText text={notes} />
      </p>
      <Button
        variant="ghost"
        size="icon"
        aria-label="Edit notes"
        className="-my-1.5 -mr-2 shrink-0 print:hidden"
        onClick={(e) => {
          e.stopPropagation();
          startEditing();
        }}
      >
        <Pencil className="size-3.5 text-muted-foreground" />
      </Button>
    </div>
  );
}
