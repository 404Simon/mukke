import { store } from "../data/store";
import type { AlbumDetail, Id, MeResponse, PlayReport, PreparedTrack, Track } from "./types";

export interface AudioApi {
  fetchTrack(id: Id): Promise<Track>;
  fetchAlbum(id: Id): Promise<AlbumDetail>;
  fetchAudio(track: Track, signal?: AbortSignal): Promise<ArrayBuffer>;
  audioUrl(track: Track): string;
  artworkUrl(id: Id, size: number): string;
  fetchEternal(contentHash: string, key: string): Promise<PreparedTrack | null>;
  putEternal(contentHash: string, key: string, prepared: PreparedTrack): Promise<void>;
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

  async fetchEternal(contentHash: string, key: string): Promise<PreparedTrack | null> {
    const response = await this.fetchImpl(
      `${this.baseUrl}/eternal/${encodeURIComponent(contentHash)}?key=${encodeURIComponent(key)}`,
      { credentials: "same-origin" },
    );
    if (response.status === 404) return null;
    if (!response.ok) {
      throw new Error(`Loading eternal analysis failed with ${response.status}`);
    }
    return (await response.json()) as PreparedTrack;
  }

  async putEternal(contentHash: string, key: string, prepared: PreparedTrack): Promise<void> {
    const response = await this.fetchImpl(
      `${this.baseUrl}/eternal/${encodeURIComponent(contentHash)}?key=${encodeURIComponent(key)}`,
      {
        method: "PUT",
        credentials: "same-origin",
        headers: { "Content-Type": "application/json", "X-Mukke": "1" },
        body: JSON.stringify(prepared),
      },
    );
    if (!response.ok) {
      throw new Error(`Saving eternal analysis failed with ${response.status}`);
    }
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
