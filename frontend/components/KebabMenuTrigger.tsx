import React from "react";
import { DropdownMenuTrigger } from "components/ui/dropdown-menu";
import { Button } from "components/ui/button";
import Icon from "components/Icon";

type Props = Omit<React.ComponentProps<typeof DropdownMenuTrigger>, "render"> & {
  size?: React.ComponentProps<typeof Button>["size"];
};

export default function KebabMenuTrigger({ size = "icon-lg", ...props }: Props) {
  return (
    <DropdownMenuTrigger
      render={<Button variant="outline-white" size={size} />}
      {...props}
    >
      <Icon name="verticalDots" />
    </DropdownMenuTrigger>
  );
}
