import React from "react";

type FieldControlProps = Pick<React.AriaAttributes, "aria-label" | "aria-describedby"> & { id?: string };

export const FieldContext = React.createContext<FieldControlProps>({});
