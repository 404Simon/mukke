import { Disc3 } from "lucide-react";
import { player } from "../../audio";
import { ToggleButton } from "../player/ModeButtons";
import { usePlayerSelector } from "../player/player-hooks";
import { useDjAvailable } from "./availability";

export function DjButton() {
  const enabled = usePlayerSelector((state) => state.dj.enabled);
  const busy = usePlayerSelector((state) => state.dj.status === "fetching");
  if (!useDjAvailable()) return null;
  return (
    <ToggleButton
      data-testid="player-dj"
      label="Auto DJ"
      pressed={enabled}
      icon={Disc3}
      busy={busy}
      onClick={() => player.dj.setEnabled(!enabled)}
    />
  );
}
