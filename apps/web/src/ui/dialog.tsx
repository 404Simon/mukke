import { Dialog as BaseDialog } from "@base-ui/react/dialog";
import { useRef, useState, type ComponentPropsWithoutRef } from "react";
import { useSwipeDismiss } from "./swipe-dismiss";
import {
  OverlayCloseContext,
  overlayCloseDetails,
  useBackDismiss,
  useOverlayClose,
} from "./use-back-dismiss";
import { cn } from "./utils";

export const DialogTrigger = BaseDialog.Trigger;
export const DialogClose = BaseDialog.Close;

type OpenChangeDetails = ReturnType<typeof overlayCloseDetails>;

export function Dialog(props: ComponentPropsWithoutRef<typeof BaseDialog.Root>) {
  const { open, defaultOpen, onOpenChange } = props;
  const [internalOpen, setInternalOpen] = useState(defaultOpen ?? false);
  const handleOpenChange = (next: boolean, details: OpenChangeDetails): void => {
    setInternalOpen(next);
    onOpenChange?.(next, details);
  };
  const close = (): void => {
    setInternalOpen(false);
    onOpenChange?.(false, overlayCloseDetails());
  };
  useBackDismiss(open ?? internalOpen, close);
  return (
    <OverlayCloseContext.Provider value={close}>
      <BaseDialog.Root
        {...props}
        open={open ?? internalOpen}
        onOpenChange={handleOpenChange}
      />
    </OverlayCloseContext.Provider>
  );
}

export function DialogContent({
  className,
  children,
  onPointerDown,
  onPointerMove,
  onPointerUp,
  onPointerCancel,
  ...props
}: ComponentPropsWithoutRef<typeof BaseDialog.Popup>) {
  const popupRef = useRef<HTMLDivElement | null>(null);
  const close = useOverlayClose();
  const swipe = useSwipeDismiss({
    axis: "y",
    direction: 1,
    targetRef: popupRef,
    onClose: close,
    accept: (event) =>
      popupRef.current !== null &&
      event.clientY - popupRef.current.getBoundingClientRect().top <= 48,
  });
  return (
    <BaseDialog.Portal>
      <BaseDialog.Backdrop
        data-slot="dialog-backdrop"
        className="fixed inset-0 z-50 bg-black/60 transition-opacity duration-(--move) data-[ending-style]:opacity-0 data-[starting-style]:opacity-0"
      />
      <BaseDialog.Viewport className="fixed inset-0 z-50 flex items-end justify-center p-0 sm:items-center sm:p-4">
        <BaseDialog.Popup
          ref={popupRef}
          data-slot="dialog-content"
          className={cn(
            "relative max-h-[90dvh] w-full max-w-none overflow-auto rounded-t-2xl rounded-b-none bg-popover p-5 pb-[max(1.25rem,env(safe-area-inset-bottom))] text-foreground shadow-2xl transition-[transform,opacity] duration-(--move) ease-(--ease-out) data-[ending-style]:translate-y-4 data-[ending-style]:opacity-0 data-[starting-style]:translate-y-4 data-[starting-style]:opacity-0 outline-none sm:max-h-[85dvh] sm:max-w-lg sm:rounded-2xl sm:pb-5",
            className,
          )}
          {...props}
          onPointerDown={(event) => {
            onPointerDown?.(event);
            swipe.onPointerDown(event);
          }}
          onPointerMove={(event) => {
            onPointerMove?.(event);
            swipe.onPointerMove(event);
          }}
          onPointerUp={(event) => {
            onPointerUp?.(event);
            swipe.onPointerUp(event);
          }}
          onPointerCancel={(event) => {
            onPointerCancel?.(event);
            swipe.onPointerCancel(event);
          }}
        >
          <div
            data-slot="dialog-handle"
            className="mx-auto mb-4 h-1 w-9 touch-none rounded-full bg-muted-foreground/30 sm:hidden"
          />
          {children}
        </BaseDialog.Popup>
      </BaseDialog.Viewport>
    </BaseDialog.Portal>
  );
}

export function DialogTitle({
  className,
  ...props
}: ComponentPropsWithoutRef<typeof BaseDialog.Title>) {
  return (
    <BaseDialog.Title
      data-slot="dialog-title"
      className={cn("poster text-3xl", className)}
      {...props}
    />
  );
}

export function DialogDescription({
  className,
  ...props
}: ComponentPropsWithoutRef<typeof BaseDialog.Description>) {
  return (
    <BaseDialog.Description
      data-slot="dialog-description"
      className={cn("mt-1.5 text-sm text-muted-foreground", className)}
      {...props}
    />
  );
}
