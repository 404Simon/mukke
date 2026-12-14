import { ListMusic } from "lucide-react";
import { useSession } from "../../data/session";
import { EmptyState } from "../../ui/empty-state";

export function GuestEmpty() {
  return (
    <div className="p-6">
      <EmptyState
        icon={<ListMusic className="size-5" />}
        title="Not available for guests"
        description="Sign in with an account to use playlists, likes and history."
      />
    </div>
  );
}

export function useIsGuest(): boolean {
  return useSession((state) => state.user?.role === "guest");
}
