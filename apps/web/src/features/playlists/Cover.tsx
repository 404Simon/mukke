import { Music2 } from "lucide-react";
import { useEffect, useState } from "react";
import { cn } from "../../ui/utils";

const toneCache = new Map<string, string>();

export function Cover({
  artworkId,
  alt,
  className,
  sizes = "40px",
  eager = false,
}: {
  artworkId?: string | null;
  alt: string;
  className?: string;
  sizes?: string;
  eager?: boolean;
}) {
  const [tone, setTone] = useState<string | undefined>(() =>
    artworkId ? toneCache.get(artworkId) : undefined,
  );
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setTone(artworkId ? toneCache.get(artworkId) : undefined);
    setFailed(false);
  }, [artworkId]);

  if (artworkId === undefined || artworkId === null || failed) {
    return (
      <div
        data-slot="cover-fallback"
        aria-hidden="true"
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
      className={cn(
        "shrink-0 overflow-hidden rounded-[var(--radius-sm)] bg-muted",
        className,
      )}
      style={tone === undefined ? undefined : { backgroundColor: tone }}
    >
      <img
        alt={alt}
        src={`${base}?size=256`}
        srcSet={`${base}?size=96 96w, ${base}?size=256 256w, ${base}?size=512 512w, ${base}?size=1024 1024w`}
        sizes={sizes}
        loading={eager ? "eager" : "lazy"}
        fetchPriority={eager ? "high" : undefined}
        decoding="async"
        className="size-full object-cover"
        onLoad={(event) => {
          const cached = toneCache.get(artworkId);
          if (cached !== undefined) {
            setTone(cached);
            return;
          }
          try {
            const image = event.currentTarget;
            if (image.clientWidth < 48) return;
            const canvas = document.createElement("canvas");
            canvas.width = 1;
            canvas.height = 1;
            const context = canvas.getContext("2d");
            if (context === null) return;
            context.drawImage(image, 0, 0, 1, 1);
            const data = context.getImageData(0, 0, 1, 1).data;
            const sampled = `rgb(${data[0] ?? 0} ${data[1] ?? 0} ${data[2] ?? 0} / 0.35)`;
            if (toneCache.size >= 2000) {
              const oldest = toneCache.keys().next().value;
              if (oldest !== undefined) toneCache.delete(oldest);
            }
            toneCache.set(artworkId, sampled);
            setTone(sampled);
          } catch {
            setTone(undefined);
          }
        }}
        onError={() => setFailed(true)}
      />
    </div>
  );
}
