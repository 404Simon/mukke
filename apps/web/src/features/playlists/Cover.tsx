import { useState, type CSSProperties } from "react";
import { toneOfText, toneStyle } from "../../ui/tone";
import { cn } from "../../ui/utils";

const SIZES = [96, 256, 512, 1024] as const;

export function Cover({
  artworkId,
  alt,
  className,
  sizes = "48px",
  eager = false,
  transitionName,
}: {
  artworkId?: string | null;
  alt: string;
  className?: string;
  sizes?: string;
  eager?: boolean;
  transitionName?: string;
}) {
  const [failedId, setFailedId] = useState<string | null>(null);
  const transition: CSSProperties | undefined =
    transitionName === undefined ? undefined : { viewTransitionName: transitionName };

  if (artworkId === undefined || artworkId === null || failedId === artworkId) {
    return (
      <div
        data-slot="cover-fallback"
        aria-hidden="true"
        style={{ ...toneStyle(toneOfText(alt)), ...transition }}
        className={cn(
          "toned @container-[size] shrink-0 overflow-hidden rounded-sm bg-poster",
          className,
        )}
      >
        <span className="poster grid size-full place-items-center pt-[10cqh] text-[88cqh] leading-none uppercase opacity-80">
          {alt.trim().slice(0, 1)}
        </span>
      </div>
    );
  }

  const base = `/api/v1/media/artwork/${artworkId}`;
  return (
    <div
      style={eager ? { backgroundImage: `url(${base}?size=256)` } : undefined}
      className={cn("shrink-0 overflow-hidden rounded-sm bg-foreground/8 bg-cover", className)}
    >
      <img
        alt={alt}
        src={`${base}?size=256`}
        srcSet={SIZES.map((size) => `${base}?size=${size} ${size}w`).join(", ")}
        sizes={sizes}
        loading={eager ? "eager" : "lazy"}
        fetchPriority={eager ? "high" : undefined}
        decoding="async"
        draggable={false}
        style={transition}
        className="size-full object-cover"
        onError={() => setFailedId(artworkId)}
      />
    </div>
  );
}
