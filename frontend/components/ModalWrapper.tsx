import React from "react";
import { Dialog, DialogContent } from "components/ui/dialog";
import { Sheet, SheetContent } from "components/ui/sheet";
import ErrorBoundary from "components/ErrorBoundary";
import { ModalPosition } from "stores/modals";
import { cn } from "lib/utils";

type Props = {
  open: boolean;
  position?: ModalPosition;
  maxHeight?: number | string;
  maxWidth?: number | string;
  dismissable?: boolean;
  persistent?: boolean;
  onClose: () => void;
  children: React.ReactNode;
};

export default function ModalWrapper({ position = "right", ...props }: Props) {
  return position === "center" ? <CenterDialog {...props} /> : <RightSheet {...props} />;
}

type RoleProps = Omit<Props, "position">;

function CenterDialog({
  open,
  onClose,
  maxHeight = "auto",
  maxWidth = 460,
  dismissable = true,
  persistent = false,
  children,
}: RoleProps) {
  return (
    <Dialog
      open={open}
      disablePointerDismissal={persistent}
      onOpenChange={(nextOpen, details) => {
        if (nextOpen || !dismissable) return;
        if (persistent && details.reason === "escape-key") return;
        onClose();
      }}
    >
      <DialogContent
        showCloseButton={dismissable}
        style={{ maxHeight, maxWidth }}
        className="flex flex-col gap-0 overflow-hidden rounded-2xl p-0 w-[calc(100%-2rem)]"
      >
        <ErrorBoundary>{children}</ErrorBoundary>
      </DialogContent>
    </Dialog>
  );
}

function RightSheet({ open, onClose, dismissable = true, children }: RoleProps) {
  return (
    <Sheet
      open={open}
      modal={false}
      disablePointerDismissal
      onOpenChange={(nextOpen) => {
        if (!nextOpen && dismissable) onClose();
      }}
    >
      <SheetContent
        side="right"
        showCloseButton={dismissable}
        initialFocus={false}
        finalFocus={false}
        className={cn(
          "gap-0 p-0 shadow-left data-[side=right]:w-full data-[side=right]:sm:max-w-md",
          "data-[side=right]:sm:top-[calc(60px+1rem)] data-[side=right]:sm:right-4 data-[side=right]:sm:bottom-auto data-[side=right]:sm:h-auto data-[side=right]:sm:max-h-[calc(100dvh-60px-2rem)] data-[side=right]:sm:overflow-hidden data-[side=right]:sm:rounded-xl data-[side=right]:sm:border data-[side=right]:sm:shadow-lg",
        )}
        overlayProps={{
          className: "z-40 bg-black/50 sm:hidden",
          onClick: () => dismissable && onClose(),
        }}
      >
        <div className="min-h-0 grow overflow-y-auto">
          <ErrorBoundary>{children}</ErrorBoundary>
        </div>
      </SheetContent>
    </Sheet>
  );
}
