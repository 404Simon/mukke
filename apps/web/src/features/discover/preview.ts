import { useCallback, useEffect, useRef, useState } from "react";
import { player } from "../../audio";
import { toast } from "../../ui/toast";

export interface Preview {
  playingId: string | null;
  toggle: (id: string) => void;
  stop: () => void;
}

export function usePreview(): Preview {
  const audioRef = useRef<HTMLAudioElement | null>(null);
  const [playingId, setPlayingId] = useState<string | null>(null);

  const stop = useCallback(() => {
    audioRef.current?.pause();
    audioRef.current = null;
    setPlayingId(null);
  }, []);

  useEffect(() => stop, [stop]);

  const toggle = useCallback(
    (id: string) => {
      const resuming = playingId === id;
      stop();
      if (resuming) return;
      player.pause();
      const audio = new Audio(`/api/v1/suggestions/${id}/preview`);
      audio.volume = player.getState().volume;
      audio.onended = stop;
      audioRef.current = audio;
      setPlayingId(id);
      audio.play().catch(() => {
        if (audioRef.current !== audio) return;
        stop();
        toast({ title: "Couldn't play the preview" });
      });
    },
    [playingId, stop],
  );

  return { playingId, toggle, stop };
}
