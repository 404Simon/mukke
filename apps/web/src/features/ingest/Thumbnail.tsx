import { ImageOff } from "lucide-react";
import { useEffect, useState } from "react";
import { cn } from "../../ui/utils";

export function Thumbnail({
  src,
  alt,
  className,
}: {
  src?: string | null;
  alt: string;
  className?: string;
}) {
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    setFailed(false);
  }, [src]);
  if (src === undefined || src === null || src.length === 0 || failed) {
    return (
      <div
        aria-hidden="true"
        className={cn(
          "grid shrink-0 place-items-center overflow-hidden rounded-[var(--radius-sm)] bg-muted text-muted-foreground",
          className,
        )}
      >
        <ImageOff className="size-4" />
      </div>
    );
  }
  return (
    <div className={cn("shrink-0 overflow-hidden rounded-[var(--radius-sm)] bg-muted", className)}>
      <img
        src={src}
        alt={alt}
        loading="lazy"
        decoding="async"
        className="size-full object-cover"
        onError={() => setFailed(true)}
      />
    </div>
  );
}
