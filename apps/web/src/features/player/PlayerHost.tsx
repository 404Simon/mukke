import { useRouter } from "@tanstack/react-router";
import { useEffect } from "react";
import { activateScope } from "../../shell/registry";
import { setOpenNowPlaying, transitionNavigate } from "./navigation";
import { useDocumentTitle } from "./player-hooks";
import { useCurrentTrack } from "./TrackInfo";
import { useWaveform } from "./waveform";

export default function PlayerHost() {
  const router = useRouter();
  useDocumentTitle();
  useWaveform(useCurrentTrack().track);
  useEffect(() => {
    const releaseScope = activateScope("player");
    const releaseNavigation = setOpenNowPlaying(() => {
      transitionNavigate(() => router.history.push("/now-playing"));
    });
    return () => {
      releaseNavigation();
      releaseScope();
    };
  }, [router]);
  return null;
}
