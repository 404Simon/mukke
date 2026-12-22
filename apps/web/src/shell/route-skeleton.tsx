import { Skeleton } from "../ui/skeleton";

export function RouteSkeleton() {
  return (
    <div
      aria-busy="true"
      data-slot="route-skeleton"
      className="flex h-full flex-col gap-3 overflow-hidden px-4 pt-20 sm:px-7"
    >
      <Skeleton className="mb-4 h-14 w-56" />
      {Array.from({ length: 8 }, (_, index) => (
        <Skeleton key={index} className="h-(--row-h) w-full" />
      ))}
    </div>
  );
}
