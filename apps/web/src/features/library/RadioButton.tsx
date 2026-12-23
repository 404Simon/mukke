import { Radio } from "lucide-react";
import { Button } from "../../ui/button";
import { startRadio, useSimilarityAvailable } from "./similar";

export function RadioButton({ trackIds, title }: { trackIds: readonly string[]; title: string }) {
  if (!useSimilarityAvailable()) return null;
  return (
    <Button
      variant="ghost"
      size="icon"
      data-testid="start-radio"
      aria-label={`Start ${title} radio`}
      title="Start radio"
      disabled={trackIds.length === 0}
      onClick={() => void startRadio(trackIds, title)}
    >
      <Radio />
    </Button>
  );
}
