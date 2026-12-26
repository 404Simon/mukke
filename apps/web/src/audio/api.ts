import { store } from "../data/store";
import type { Profile } from "./dj/types";
import type { AlbumDetail, Id, Lyrics, MeResponse, PlayReport, PreparedTrack, Track } from "./types";

export interface AudioApi {
  fetchTrack(id: Id): Promise<Track>;
  fetchAlbum(id: Id): Promise<AlbumDetail>;
  fetchAudio(track: Track, signal?: AbortSignal): Promise<ArrayBuffer>;
  audioUrl(track: Track): string;
  artworkUrl(id: Id, size: number): string;
  fetchEternal(trackId: Id, threshold?: number, signal?: AbortSignal): Promise<PreparedTrack>;
  fetchMix(trackId: Id): Promise<Profile>;
  fetchLyrics(trackId: Id): Promise<Lyrics>;
  reportPlay(report: PlayReport): Promise<void>;
  fetchMe(): Promise<MeResponse | null>;
}

export class HttpAudioApi implements AudioApi {
  constructor(
    private readonly baseUrl = "/api/v1",
    private readonly fetchImpl: typeof fetch = (input, init) => fetch(input, init),
  ) {}

  private async json<T>(path: string, init?: RequestInit): Promise<T> {
    const response = await this.fetchImpl(`${this.baseUrl}${path}`, {
      credentials: "same-origin",
      ...init,
    });
    if (!response.ok) {
      throw new Error(`${init?.method ?? "GET"} ${path} failed with ${response.status}`);
    }
    return (await response.json()) as T;
  }

  fetchTrack(id: Id): Promise<Track> {
    const local = store.getTrack(id);
    if (local !== undefined) return Promise.resolve(local);
    return this.json<Track>(`/tracks/${encodeURIComponent(id)}`);
  }

  fetchAlbum(id: Id): Promise<AlbumDetail> {
    return this.json<AlbumDetail>(`/albums/${encodeURIComponent(id)}`);
  }

  audioUrl(track: Track): string {
    return `${this.baseUrl}/media/tracks/${encodeURIComponent(track.id)}/original?h=${encodeURIComponent(track.contentHash)}`;
  }

  artworkUrl(id: Id, size: number): string {
    return `${this.baseUrl}/media/artwork/${encodeURIComponent(id)}?size=${size}`;
  }

  async fetchAudio(track: Track, signal?: AbortSignal): Promise<ArrayBuffer> {
    const response = await this.fetchImpl(this.audioUrl(track), {
      credentials: "same-origin",
      signal,
    });
    if (!response.ok) {
      throw new Error(`Loading track ${track.id} failed with ${response.status}`);
    }
    return response.arrayBuffer();
  }

  fetchEternal(trackId: Id, threshold?: number, signal?: AbortSignal): Promise<PreparedTrack> {
    const query = threshold === undefined ? "" : `?threshold=${threshold}`;
    return this.json(`/media/tracks/${encodeURIComponent(trackId)}/eternal${query}`, { signal });
  }

  fetchMix(trackId: Id): Promise<Profile> {
    return this.json(`/media/tracks/${encodeURIComponent(trackId)}/mix`);
  }

  fetchLyrics(trackId: Id): Promise<Lyrics> {
    return this.json(`/tracks/${encodeURIComponent(trackId)}/lyrics`);
  }

  async reportPlay(report: PlayReport): Promise<void> {
    const response = await this.fetchImpl(`${this.baseUrl}/plays`, {
      method: "POST",
      credentials: "same-origin",
      headers: { "Content-Type": "application/json", "X-Mukke": "1" },
      body: JSON.stringify(report),
    });
    if (!response.ok) {
      throw new Error(`Reporting play failed with ${response.status}`);
    }
  }

  async fetchMe(): Promise<MeResponse | null> {
    const response = await this.fetchImpl(`${this.baseUrl}/auth/me`, {
      credentials: "same-origin",
    });
    if (!response.ok) return null;
    return (await response.json()) as MeResponse;
  }
}
