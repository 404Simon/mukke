import { beforeEach, describe, expect, test, vi } from "vitest";
import {
  applyAudioPreferences,
  DEFAULT_AUDIO_PREFERENCES,
  readAudioPreferences,
  updateAudioPreferences,
} from "../../audio";
import { setDeviceName, getDeviceName } from "../../data/ws";

describe("audio preferences", () => {
  beforeEach(() => {
    localStorage.clear();
  });

  test("defaults to auto replay gain, no crossfade and automatic eternal threshold", () => {
    expect(readAudioPreferences()).toEqual(DEFAULT_AUDIO_PREFERENCES);
  });

  test("stores browser settings in localStorage and clamps invalid values", () => {
    const next = updateAudioPreferences({
      replayGain: "album",
      crossfadeSeconds: 20,
      eternalThreshold: 0.35,
    });
    expect(next).toEqual({ replayGain: "album", crossfadeSeconds: 12, eternalThreshold: 0.35, autoplay: true });
    expect(localStorage.getItem("mukke-replaygain")).toBe("album");
    expect(localStorage.getItem("mukke-crossfade")).toBe("12");
    expect(localStorage.getItem("mukke-eternal-threshold")).toBe("0.35");
    expect(readAudioPreferences()).toEqual(next);

    updateAudioPreferences({ eternalThreshold: null, autoplay: false });
    expect(readAudioPreferences().autoplay).toBe(false);
    expect(localStorage.getItem("mukke-eternal-threshold")).toBeNull();
    expect(readAudioPreferences().eternalThreshold).toBeNull();
  });

  test("ignores corrupt storage values", () => {
    localStorage.setItem("mukke-replaygain", "loud");
    localStorage.setItem("mukke-crossfade", "nope");
    localStorage.setItem("mukke-eternal-threshold", "NaN");
    expect(readAudioPreferences()).toEqual({ replayGain: "auto", crossfadeSeconds: 0, eternalThreshold: null, autoplay: true });
  });

  test("applies stored settings to the active controller", () => {
    updateAudioPreferences({ replayGain: "track", crossfadeSeconds: 4, eternalThreshold: 0.2 });
    const controller = {
      setReplayGain: vi.fn(),
      setCrossfade: vi.fn(),
      setEternalOptions: vi.fn(),
    };
    applyAudioPreferences(controller);
    expect(controller.setReplayGain).toHaveBeenCalledWith("track");
    expect(controller.setCrossfade).toHaveBeenCalledWith(4);
    expect(controller.setEternalOptions).toHaveBeenCalledWith({ threshold: 0.2 });
    localStorage.clear();
    applyAudioPreferences(controller);
    expect(controller.setEternalOptions).toHaveBeenLastCalledWith({});
  });

  test("keeps a per-browser device name", () => {
    setDeviceName("Living room");
    expect(getDeviceName()).toBe("Living room");
    expect(localStorage.getItem("mukke-device-name")).toBe("Living room");
  });
});
