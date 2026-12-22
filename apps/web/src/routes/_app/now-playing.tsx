import { createFileRoute, useRouter } from "@tanstack/react-router";
import { NowPlayingPage } from "../../features/player/NowPlayingPage";

export const Route = createFileRoute("/_app/now-playing")({
  component: NowPlayingRoute,
});

function NowPlayingRoute() {
  const router = useRouter();
  const goBack = () => {
    if (router.history.canGoBack()) router.history.back();
    else router.history.push("/");
  };
  return <NowPlayingPage onClose={goBack} />;
}
