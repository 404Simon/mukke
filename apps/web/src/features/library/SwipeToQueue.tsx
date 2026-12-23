import { ListEnd, ListStart } from "lucide-react";
import type { ReactNode } from "react";
import { Swipeable } from "../../ui/swipeable";
import { toast } from "../../ui/toast";
import { playNextIds, queueIds } from "./actions";

export function SwipeToQueue({
  trackIds,
  className,
  children,
}: {
  trackIds: () => readonly string[];
  className?: string;
  children: ReactNode;
}) {
  return (
    <Swipeable
      className={className}
      right={{
        icon: ListStart,
        run: () => {
          playNextIds(trackIds());
          toast({ title: "Playing next" });
        },
      }}
      left={{
        icon: ListEnd,
        run: () => {
          queueIds(trackIds());
          toast({ title: "Added to queue" });
        },
      }}
    >
      {children}
    </Swipeable>
  );
}
