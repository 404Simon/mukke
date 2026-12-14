import { useMemo } from "react";
import { encode } from "uqr";
import { cn } from "../../ui/utils";

export function QrCode({
  value,
  className,
  label,
}: {
  value: string;
  className?: string;
  label?: string;
}) {
  const { size, path } = useMemo(() => {
    const { data } = encode(value, { ecc: "M", border: 2 });
    let d = "";
    for (let y = 0; y < data.length; y += 1) {
      const row = data[y];
      if (row === undefined) continue;
      for (let x = 0; x < row.length; x += 1) {
        if (row[x] === true) d += `M${x} ${y}h1v1h-1z`;
      }
    }
    return { size: data.length, path: d };
  }, [value]);

  return (
    <svg
      data-testid="pin-qr"
      role="img"
      aria-label={label ?? "QR code"}
      viewBox={`0 0 ${size} ${size}`}
      shapeRendering="crispEdges"
      className={cn("rounded-[var(--radius-sm)] bg-white", className)}
    >
      <rect width={size} height={size} fill="#ffffff" />
      <path d={path} fill="#000000" />
    </svg>
  );
}
