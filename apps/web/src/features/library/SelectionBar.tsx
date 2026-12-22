import { X } from "lucide-react";
import type { ReactNode } from "react";
import { Button } from "../../ui/button";

export function SelectionBar({
  count,
  onClear,
  children,
}: {
  count: number;
  onClear: () => void;
  children: ReactNode;
}) {
  return (
    <div className="pointer-events-none sticky bottom-4 z-20 mt-4 flex justify-center px-3">
      <div
        data-testid="selection-bar"
        className="no-scrollbar pointer-events-auto flex max-w-full items-center gap-1 overflow-x-auto rounded-full bg-popover p-1.5 pl-4 shadow-2xl ring-1 ring-foreground/15"
      >
        <span className="mr-2 text-sm font-semibold whitespace-nowrap tabular">{count} selected</span>
        {children}
        <Button size="icon" variant="ghost" aria-label="Clear selection" onClick={onClear}>
          <X />
        </Button>
      </div>
    </div>
  );
}
