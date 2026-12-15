import { Skeleton } from "../ui/skeleton";

export function RouteSkeleton() {
  return (
    <div aria-busy="true" data-slot="route-skeleton" className="flex flex-col gap-3 p-4">
      <Skeleton className="h-8 w-48" />
      {Array.from({ length: 8 }, (_, index) => (
        <Skeleton key={index} className="h-(--row-h) w-full" />
      ))}
    </div>
  );
}
