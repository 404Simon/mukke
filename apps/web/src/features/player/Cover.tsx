import { Music2 } from "lucide-react";
import { useEffect, useRef, useState, type CSSProperties } from "react";
import { cn } from "../../ui/utils";

export function averageColor(image: HTMLImageElement): string | null {
  try {
    const canvas = document.createElement("canvas");
    canvas.width = 16;
    canvas.height = 16;
    const context = canvas.getContext("2d");
    if (context === null) return null;
    context.drawImage(image, 0, 0, 16, 16);
    const data = context.getImageData(0, 0, 16, 16).data;
    let red = 0;
    let green = 0;
    let blue = 0;
    let weight = 0;
    for (let index = 0; index < data.length; index += 4) {
      const alpha = data[index + 3] ?? 0;
      if (alpha === 0) continue;
      red += (data[index] ?? 0) * alpha;
      green += (data[index + 1] ?? 0) * alpha;
      blue += (data[index + 2] ?? 0) * alpha;
      weight += alpha;
    }
    if (weight === 0) return null;
    return `rgb(${Math.round(red / weight)} ${Math.round(green / weight)} ${Math.round(blue / weight)})`;
  } catch {
    return null;
  }
}

const toneCache = new Map<string, string | null>();
const TONE_CACHE_LIMIT = 200;

function cachedAverageColor(artworkId: string, image: HTMLImageElement): string | null {
  if (toneCache.has(artworkId)) return toneCache.get(artworkId) ?? null;
  const color = averageColor(image);
  toneCache.set(artworkId, color);
  if (toneCache.size > TONE_CACHE_LIMIT) {
    const oldest = toneCache.keys().next().value;
    if (oldest !== undefined) toneCache.delete(oldest);
  }
  return color;
}

export function PlayerCover({
  artworkId,
  alt,
  className,
  sizes = "48px",
  eager = false,
  tone: onTone,
  transitionName,
}: {
  artworkId?: string | null;
  alt: string;
  className?: string;
  sizes?: string;
  eager?: boolean;
  tone?: (color: string | null) => void;
  transitionName?: string;
}) {
  const [tone, setTone] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  const onToneRef = useRef(onTone);
  onToneRef.current = onTone;

  useEffect(() => {
    setTone(null);
    setFailed(false);
    onToneRef.current?.(null);
  }, [artworkId]);

  if (artworkId === undefined || artworkId === null || failed) {
    return (
      <div
        data-slot="cover-fallback"
        aria-hidden="true"
        style={transitionName === undefined ? undefined : ({ viewTransitionName: transitionName } as CSSProperties)}
        className={cn(
          "grid shrink-0 place-items-center overflow-hidden rounded-[var(--radius-sm)] bg-muted text-muted-foreground",
          className,
        )}
      >
        <Music2 className="size-4" />
      </div>
    );
  }

  const base = `/api/v1/media/artwork/${artworkId}`;
  return (
    <div
      className={cn("shrink-0 overflow-hidden rounded-[var(--radius-sm)] bg-muted", className)}
      style={{
        backgroundColor:
          tone === null
            ? undefined
            : `color-mix(in srgb, ${tone} 35%, var(--muted))`,
      }}
    >
      <img
        alt={alt}
        src={`${base}?size=256`}
        srcSet={`${base}?size=96 96w, ${base}?size=256 256w, ${base}?size=512 512w, ${base}?size=1024 1024w`}
        sizes={sizes}
        loading={eager ? "eager" : "lazy"}
        decoding="async"
        style={
          transitionName === undefined
            ? undefined
            : ({ viewTransitionName: transitionName } as CSSProperties)
        }
        className="size-full object-cover"
        onLoad={(event) => {
          if (onToneRef.current === undefined) return;
          const color = cachedAverageColor(artworkId, event.currentTarget);
          setTone(color);
          onToneRef.current(color);
        }}
        onError={() => {
          setFailed(true);
          onToneRef.current?.(null);
        }}
      />
    </div>
  );
}
