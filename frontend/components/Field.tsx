import React from "react";
import { Label } from "components/ui/label";
import { FieldContext } from "lib/fieldContext";
import { formLabelClass } from "lib/formStyles";

type Props = {
  label?: string;
  isOptional?: boolean;
  rightButton?: React.ReactNode;
  help?: React.ReactNode;
  className?: string;
  isGroup?: boolean;
  children: React.ReactNode;
};

export default function Field({ label, isOptional, rightButton, help, className, isGroup, children }: Props) {
  const id = React.useId();
  const labelId = `${id}-label`;
  const helpId = help ? `${id}-help` : undefined;
  const groupProps = isGroup && {
    role: "group",
    "aria-labelledby": label ? labelId : undefined,
    "aria-describedby": helpId,
  };

  const handleLabelClick = (e: React.MouseEvent<HTMLLabelElement>) => {
    const { control } = e.currentTarget;
    if (!(control instanceof HTMLButtonElement)) return;
    e.preventDefault();
    control.focus({ focusVisible: true });
  };

  return (
    <div className={className} {...groupProps}>
      {(label || rightButton) && (
        <div className="mb-2 flex items-center justify-between gap-2">
          {label ? (
            <Label
              id={labelId}
              htmlFor={isGroup ? undefined : id}
              onClick={handleLabelClick}
              className={formLabelClass}
            >
              {label}
              {isOptional && <span className="ml-1 font-medium normal-case text-gray-400">optional</span>}
            </Label>
          ) : (
            <span />
          )}
          {rightButton}
        </div>
      )}
      <FieldContext.Provider value={isGroup ? {} : { id, "aria-describedby": helpId }}>{children}</FieldContext.Provider>
      {help && (
        <p id={helpId} className="mt-2 text-xs text-gray-500">
          {help}
        </p>
      )}
    </div>
  );
}
