import { useRouterState } from "@tanstack/react-router";

declare module "@tanstack/react-router" {
  interface HistoryState {
    nowPlaying?: boolean;
  }
}

export function useNowPlayingOpen(): boolean {
  return useRouterState({ select: (state) => state.location.state.nowPlaying === true });
}
