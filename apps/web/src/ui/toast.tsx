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
    timeout: options.timeout,
    actionProps:
      options.action === undefined
        ? undefined
        : {
            children: options.action.label,
            onClick: options.action.onClick,
            className:
              "ml-auto rounded-[var(--radius-sm)] border border-border px-2 py-1 text-xs font-medium hover:bg-accent",
          },
  });
}

function ToastViewport() {
  const manager = BaseToast.useToastManager();
  return (
    <BaseToast.Portal>
      <BaseToast.Viewport
        data-slot="toast-viewport"
        className="fixed right-4 bottom-4 z-[100] flex w-full max-w-sm flex-col gap-2 outline-none"
      >
        {manager.toasts.map((item) => (
          <BaseToast.Root
            key={item.id}
            toast={item}
            data-slot="toast"
            className="glass rounded-[var(--radius-md)] border border-border bg-card p-3 text-card-foreground shadow-lg"
          >
            <BaseToast.Content className="flex items-start gap-3">
              <div className="flex-1">
                <BaseToast.Title className="text-sm font-medium" />
                <BaseToast.Description className="mt-0.5 text-sm text-muted-foreground" />
              </div>
              <BaseToast.Action className="rounded-[var(--radius-sm)] border border-border px-2 py-1 text-xs font-medium hover:bg-accent" />
              <BaseToast.Close
                aria-label="Dismiss notification"
                className="inline-flex size-6 items-center justify-center rounded-[var(--radius-sm)] text-muted-foreground hover:bg-accent hover:text-foreground"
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
