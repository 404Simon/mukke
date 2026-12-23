import type { ReactNode } from "react";

export function Section({
  title,
  description,
  children,
}: {
  title: string;
  description?: string;
  children: ReactNode;
}) {
  return (
    <section className="grid gap-x-10 gap-y-3 @4xl:grid-cols-[16rem_minmax(0,1fr)]">
      <div>
        <h2 className="poster pt-1 text-3xl">{title}</h2>
        {description !== undefined && (
          <p className="mt-1 text-sm text-pretty text-muted-foreground">{description}</p>
        )}
      </div>
      <div className="min-w-0">{children}</div>
    </section>
  );
}
