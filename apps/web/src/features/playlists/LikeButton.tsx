import { Heart } from "lucide-react";
import type { LikeKind } from "../../api/types";
import { useSession } from "../../data/session";
import { useIsLiked } from "../../data/store";
import { Button } from "../../ui/button";
import { cn } from "../../ui/utils";
import { setLike } from "./mutations";

export function LikeButton({
  kind,
  itemId,
  label,
  className,
}: {
  kind: LikeKind;
  itemId: string;
  label?: string;
  className?: string;
}) {
  const liked = useIsLiked(kind, itemId);
  const role = useSession((state) => state.user?.role);
  if (role === "guest" || role === undefined) return null;
  const name = label ?? kind;
  return (
    <Button
      variant="ghost"
      size="icon"
      aria-label={liked ? `Unlike ${name}` : `Like ${name}`}
      aria-pressed={liked}
      className={cn("text-muted-foreground", className)}
      onClick={(event) => {
        event.stopPropagation();
        void setLike(kind, itemId, !liked);
      }}
    >
      <Heart key={String(liked)} className={cn("appear", liked && "fill-current text-like")} />
    </Button>
  );
}
