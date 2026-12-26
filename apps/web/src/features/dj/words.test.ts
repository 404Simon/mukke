import { expect, test } from "vitest";
import { DJ_OFF, type Transition } from "../../audio";
import { headline, reasonSentence } from "./words";

const reasons = (...names: Transition["reasons"]): Transition => ({ reasons: names }) as Transition;

test("the countdown reads as minutes and seconds", () => {
  const ready = { ...DJ_OFF, enabled: true, status: "ready" } as const;
  expect(headline(ready, -65.2)).toBe("Next mix in 1:06");
  expect(headline(ready, 0.3)).toBe("Next mix in 0:00");
  expect(headline({ ...ready, held: true }, -20)).toBe("You are mixing");
});

test("reasons become one plain sentence", () => {
  expect(reasonSentence(reasons())).toBeNull();
  expect(reasonSentence(reasons("tempoFits", "landsOnDrop"))).toBe(
    "Picked because the tempos fit and the next song kicks in right there.",
  );
});
