import { Toast as BaseToast } from "@base-ui/react/toast";
import { X } from "lucide-react";
import type { ReactNode } from "react";
import { cn } from "./utils";

export const toastManager = BaseToast.createToastManager();

export interface ToastOptions {
  title: string;
  description?: string;
  type?: string;
  timeout?: number;
  action?: { label: string; onClick: () => void };
}

export function toast(options: ToastOptions): string {
  return toastManager.add({
    title: options.title,
    description: options.description,
    type: options.type,
    timeout: options.timeout ?? (options.action === undefined ? undefined : 8000),
    actionProps:
      options.action === undefined
        ? undefined
        : {
            children: options.action.label,
            onClick: options.action.onClick,
            className:
              "ml-auto min-h-(--hit) min-w-(--hit) rounded-full bg-background/15 px-3 text-xs font-semibold hover:bg-background/25",
          },
  });
}

function ToastViewport() {
  const manager = BaseToast.useToastManager();
  return (
    <BaseToast.Portal>
      <BaseToast.Viewport
        data-slot="toast-viewport"
        className="fixed top-[calc(env(safe-area-inset-top)+0.5rem)] left-1/2 z-[100] flex w-[min(24rem,calc(100vw-1rem))] -translate-x-1/2 flex-col gap-2 outline-none md:top-auto md:right-4 md:bottom-[calc(var(--player-height)+1.25rem)] md:left-auto md:w-full md:max-w-sm md:translate-x-0"
      >
        {manager.toasts.map((item) => (
          <BaseToast.Root
            key={item.id}
            toast={item}
            data-slot="toast"
            className="rounded-xl bg-foreground p-1.5 pl-4 text-background shadow-xl transition-[transform,opacity] duration-200 data-[ending-style]:opacity-0 data-[starting-style]:translate-y-2 data-[starting-style]:opacity-0"
          >
            <BaseToast.Content className="flex items-center gap-2">
              <div className="flex-1 py-1.5">
                <BaseToast.Title className="text-sm font-semibold" />
                <BaseToast.Description className="text-sm opacity-75" />
              </div>
              <BaseToast.Action className="min-h-(--hit) min-w-(--hit) rounded-full bg-background/15 px-3 text-xs font-semibold hover:bg-background/25" />
              <BaseToast.Close
                aria-label="Dismiss notification"
                className="inline-flex min-h-(--hit) min-w-(--hit) items-center justify-center rounded-full opacity-75 hover:bg-background/15 hover:opacity-100"
              >
                <X className="size-4" />
              </BaseToast.Close>
            </BaseToast.Content>
          </BaseToast.Root>
        ))}
      </BaseToast.Viewport>
    </BaseToast.Portal>
  );
}

export function ToastProvider({
  children,
  className,
}: {
  children: ReactNode;
  className?: string;
}) {
  return (
    <BaseToast.Provider toastManager={toastManager} timeout={4000}>
      <div className={cn("contents", className)}>{children}</div>
      <ToastViewport />
    </BaseToast.Provider>
  );
}
