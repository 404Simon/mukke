import { ListMusic } from "lucide-react";
import { useSession } from "../../data/session";
import { EmptyState } from "../../ui/empty-state";
import { Page } from "../../ui/page";

export function GuestEmpty({
  description = "Sign in with an account to use playlists, likes and history.",
}: {
  description?: string;
}) {
  return (
    <Page id="guest-page">
      <EmptyState
        className="pt-32"
        icon={<ListMusic />}
        title="Not available for guests"
        description={description}
      />
    </Page>
  );
}

export function useIsGuest(): boolean {
  return useSession((state) => state.user?.role === "guest");
}
