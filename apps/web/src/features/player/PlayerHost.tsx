import { useRouter } from "@tanstack/react-router";
import { useEffect } from "react";
import { activateScope } from "../../shell/registry";
import { useSimilarityStatus } from "../library/similar";
import { useAutoplay } from "./autoplay";
import { setOpenNowPlaying } from "./navigation";
import { NowPlayingSheet } from "./NowPlayingSheet";
import { useDocumentTitle } from "./player-hooks";
import { useCurrentTrack } from "./TrackInfo";
import { useWaveform } from "./waveform";

export default function PlayerHost() {
  const router = useRouter();
  useDocumentTitle();
  useSimilarityStatus();
  useAutoplay();
  useWaveform(useCurrentTrack().track);
  useEffect(() => {
    const releaseScope = activateScope("player");
    const releaseNavigation = setOpenNowPlaying(() => {
      if (router.state.location.pathname === "/now-playing") return;
      void router.navigate({
        to: ".",
        search: true,
        state: { nowPlaying: true },
        mask: { to: "/now-playing" },
        resetScroll: false,
      });
    });
    return () => {
      releaseNavigation();
      releaseScope();
    };
  }, [router]);
  return <NowPlayingSheet />;
}
