import { Dialog as BaseDialog } from "@base-ui/react/dialog";
import { cva, type VariantProps } from "class-variance-authority";
import { useRef, useState, type ComponentPropsWithoutRef } from "react";
import { useSwipeDismiss } from "./swipe-dismiss";
import {
  OverlayCloseContext,
  overlayCloseDetails,
  useBackDismiss,
  useOverlayClose,
} from "./use-back-dismiss";
import { cn } from "./utils";

export const SheetTrigger = BaseDialog.Trigger;
export const SheetClose = BaseDialog.Close;

type OpenChangeDetails = ReturnType<typeof overlayCloseDetails>;

export function Sheet(props: ComponentPropsWithoutRef<typeof BaseDialog.Root>) {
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

const sheetVariants = cva(
  "fixed z-50 flex flex-col gap-4 bg-popover p-5 text-foreground shadow-xl outline-none transition-transform duration-(--move) ease-(--ease-out)",
  {
    variants: {
      side: {
        left: "inset-y-0 left-0 h-dvh w-full max-w-sm pl-[max(1.25rem,env(safe-area-inset-left))] data-[starting-style]:-translate-x-full data-[ending-style]:-translate-x-full",
        right: "inset-y-0 right-0 h-dvh w-full max-w-sm pr-[max(1.25rem,env(safe-area-inset-right))] data-[starting-style]:translate-x-full data-[ending-style]:translate-x-full",
        bottom:
          "inset-x-0 bottom-0 max-h-[90dvh] w-full max-w-none rounded-t-2xl pb-[max(1.25rem,env(safe-area-inset-bottom))] data-[starting-style]:translate-y-full data-[ending-style]:translate-y-full",
      },
    },
    defaultVariants: { side: "right" },
  },
);

export interface SheetContentProps
  extends ComponentPropsWithoutRef<typeof BaseDialog.Popup>,
    VariantProps<typeof sheetVariants> {}

export function SheetContent({
  className,
  side,
  children,
  onPointerDown,
  onPointerMove,
  onPointerUp,
  onPointerCancel,
  ...props
}: SheetContentProps) {
  const popupRef = useRef<HTMLDivElement | null>(null);
  const close = useOverlayClose();
  const resolvedSide = side ?? "right";
  const swipe = useSwipeDismiss({
    axis: resolvedSide === "bottom" ? "y" : "x",
    direction: resolvedSide === "left" ? -1 : 1,
    targetRef: popupRef,
    onClose: close,
    accept:
      resolvedSide === "bottom"
        ? (event) =>
            popupRef.current !== null &&
            event.clientY - popupRef.current.getBoundingClientRect().top <= 48
        : undefined,
  });
  return (
    <BaseDialog.Portal>
      <BaseDialog.Backdrop
        data-slot="sheet-backdrop"
        className="fixed inset-0 z-50 bg-black/60 transition-opacity duration-(--move) data-[ending-style]:opacity-0 data-[starting-style]:opacity-0"
      />
      <BaseDialog.Popup
        ref={popupRef}
        data-slot="sheet-content"
        className={cn(sheetVariants({ side }), className)}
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
        {resolvedSide === "bottom" && (
          <div
            data-slot="sheet-handle"
            className="mx-auto h-1 w-9 touch-none rounded-full bg-muted-foreground/30"
          />
        )}
        {children}
      </BaseDialog.Popup>
    </BaseDialog.Portal>
  );
}

export function SheetTitle({
  className,
  ...props
}: ComponentPropsWithoutRef<typeof BaseDialog.Title>) {
  return (
    <BaseDialog.Title
      data-slot="sheet-title"
      className={cn("poster text-3xl", className)}
      {...props}
    />
  );
}

export function SheetDescription({
  className,
  ...props
}: ComponentPropsWithoutRef<typeof BaseDialog.Description>) {
  return (
    <BaseDialog.Description
      data-slot="sheet-description"
      className={cn("mt-1.5 text-sm text-muted-foreground", className)}
      {...props}
    />
  );
}
