import { AudioLines } from "lucide-react";
import { EmptyState } from "../../ui/empty-state";
import { Spinner } from "../../ui/spinner";
import { playSimilar, useSimilarTracks } from "../library/similar";
import { isRowControl, TrackLine } from "../library/TrackLine";
import { usePlayerSelector } from "./player-hooks";

export default function SimilarPanel() {
  const trackId = usePlayerSelector((state) => state.trackId);
  const similar = useSimilarTracks(trackId);
  if (trackId !== null && similar === null) {
    return (
      <div className="grid h-full place-items-center">
        <Spinner />
      </div>
    );
  }
  if (trackId === null || similar === null || similar.length === 0) {
    return (
      <div className="grid h-full place-items-center">
        <EmptyState
          icon={<AudioLines />}
          title="Nothing close enough"
          description="Songs that really sound like this one appear here."
        />
      </div>
    );
  }
  return (
    <div data-testid="similar-panel" className="@container h-full overflow-auto overscroll-contain pb-4">
      {similar.map((id, index) => (
        <TrackLine
          key={id}
          trackId={id}
          onPlay={() => playSimilar(trackId, similar, index)}
          onClick={(event) => {
            if (!isRowControl(event.target)) playSimilar(trackId, similar, index);
          }}
        />
      ))}
    </div>
  );
}
