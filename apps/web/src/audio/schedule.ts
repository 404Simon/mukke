export function nextTrackStart(currentStart: number, duration: number, crossfadeSeconds: number): number {
  return currentStart + Math.max(0, duration - Math.max(0, crossfadeSeconds));
}

export function startBufferSource(
  context: BaseAudioContext,
  destination: AudioNode,
  buffer: AudioBuffer,
  when: number,
  offset = 0,
  duration?: number,
): AudioBufferSourceNode {
  const source = context.createBufferSource();
  source.buffer = buffer;
  source.connect(destination);
  if (duration === undefined) {
    source.start(when, offset);
  } else {
    source.start(when, offset, duration);
  }
  return source;
}
