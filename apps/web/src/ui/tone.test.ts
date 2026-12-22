import { describe, expect, test } from "vitest";
import { toneOfPixels, toneOfText } from "./tone";

function pixels(...colors: [number, number, number][]): Uint8ClampedArray {
  return new Uint8ClampedArray(colors.flatMap(([r, g, b]) => [r, g, b, 255]));
}

describe("artwork tone", () => {
  test("gray and black covers stay neutral", () => {
    expect(toneOfPixels(pixels([0, 0, 0], [128, 128, 128], [255, 255, 255])).strength).toBe(0);
  });

  test("picks the hue that covers most of the image, not the average", () => {
    const { hue, strength } = toneOfPixels(pixels([220, 30, 40], [220, 30, 40], [30, 60, 220]));
    expect(hue).toBeGreaterThan(15);
    expect(hue).toBeLessThan(35);
    expect(strength).toBe(1);
  });

  test("the same name always gets the same tone", () => {
    expect(toneOfText("First Light")).toEqual(toneOfText("First Light"));
    expect(toneOfText("First Light").hue).not.toBe(toneOfText("Second Wind").hue);
  });
});
