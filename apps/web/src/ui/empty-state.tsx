import type { ReactNode } from "react";
import { cn } from "./utils";

export interface EmptyStateProps {
  icon?: ReactNode;
  title: string;
  description?: string;
  action?: ReactNode;
  className?: string;
}

export function EmptyState({ icon, title, description, action, className }: EmptyStateProps) {
  return (
    <div
      data-slot="empty-state"
      className={cn(
        "flex flex-col items-center justify-center gap-3 px-6 py-14 text-center [&_svg]:size-8",
        className,
      )}
    >
      {icon !== undefined && <div className="text-tint">{icon}</div>}
      <p className="poster text-3xl">{title}</p>
      {description !== undefined && (
        <p className="max-w-sm text-sm text-pretty text-muted-foreground">{description}</p>
      )}
      {action !== undefined && <div className="mt-2">{action}</div>}
    </div>
  );
}
