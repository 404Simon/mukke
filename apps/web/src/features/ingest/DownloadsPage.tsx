import { Download, Upload } from "lucide-react";
import { useEffect, useRef, useState, type ChangeEvent, type DragEvent } from "react";
import { useSession } from "../../data/session";
import { usePlaylists } from "../../data/store";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { JobsPanel } from "./JobsPanel";
import { NO_PLAYLIST, PlaylistSelect } from "./PlaylistSelect";
import { SearchPanel } from "./SearchPanel";
import { useIngest } from "./store";
import { UploadList } from "./UploadList";

const PLAYLIST_KEY = "mukke-ingest-playlist";

function storedPlaylist(): string {
  try {
    const value = localStorage.getItem(PLAYLIST_KEY);
    return value !== null && value.length > 0 ? value : NO_PLAYLIST;
  } catch {
    return NO_PLAYLIST;
  }
}

function hasFiles(event: DragEvent): boolean {
  return Array.from(event.dataTransfer.types).includes("Files");
}

export function DownloadsPage() {
  const role = useSession((state) => state.user?.role);
  const playlists = usePlaylists();
  const uploadFiles = useIngest((state) => state.uploadFiles);
  const [playlistId, setPlaylistId] = useState(storedPlaylist);
  const [dragOver, setDragOver] = useState(false);
  const dragDepth = useRef(0);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    try {
      if (playlistId === NO_PLAYLIST) localStorage.removeItem(PLAYLIST_KEY);
      else localStorage.setItem(PLAYLIST_KEY, playlistId);
    } catch {
      // Storage may be unavailable.
    }
  }, [playlistId]);

  useEffect(() => {
    if (playlistId === NO_PLAYLIST || playlists.length === 0) return;
    if (!playlists.some((playlist) => playlist.id === playlistId)) {
      setPlaylistId(NO_PLAYLIST);
    }
  }, [playlistId, playlists]);

  if (role !== "admin" && role !== "user") {
    return (
      <div className="p-6">
        <EmptyState
          icon={<Download className="size-5" />}
          title="Not available for guests"
          description="Sign in with an account to download and upload music."
        />
      </div>
    );
  }

  const targetPlaylist = playlistId === NO_PLAYLIST ? null : playlistId;

  function onDragEnter(event: DragEvent<HTMLDivElement>) {
    if (!hasFiles(event)) return;
    event.preventDefault();
    dragDepth.current += 1;
    setDragOver(true);
  }

  function onDragOver(event: DragEvent<HTMLDivElement>) {
    if (!hasFiles(event)) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = "copy";
  }

  function onDragLeave(event: DragEvent<HTMLDivElement>) {
    if (!hasFiles(event)) return;
    dragDepth.current = Math.max(0, dragDepth.current - 1);
    if (dragDepth.current === 0) setDragOver(false);
  }

  function onDrop(event: DragEvent<HTMLDivElement>) {
    if (!hasFiles(event)) return;
    event.preventDefault();
    dragDepth.current = 0;
    setDragOver(false);
    const files = Array.from(event.dataTransfer.files);
    if (files.length > 0) void uploadFiles(files, targetPlaylist);
  }

  function onFileChange(event: ChangeEvent<HTMLInputElement>) {
    const files = event.target.files === null ? [] : Array.from(event.target.files);
    event.target.value = "";
    if (files.length > 0) void uploadFiles(files, targetPlaylist);
  }

  return (
    <div
      data-testid="downloads-page"
      className="relative flex h-full min-h-0 flex-col"
      onDragEnter={onDragEnter}
      onDragOver={onDragOver}
      onDragLeave={onDragLeave}
      onDrop={onDrop}
    >
      <header className="flex shrink-0 flex-wrap items-end justify-between gap-3 border-b border-border p-4 sm:p-6">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">Downloads</h1>
          <p className="mt-0.5 text-sm text-muted-foreground">
            Search YouTube Music, import a URL or upload audio files.
          </p>
        </div>
        <div className="flex flex-wrap items-end gap-2">
          <PlaylistSelect value={playlistId} onChange={setPlaylistId} />
          <Button variant="outline" onClick={() => fileInputRef.current?.click()}>
            <Upload className="size-4" />
            Upload files
          </Button>
          <input
            ref={fileInputRef}
            type="file"
            multiple
            accept=".mp3,.opus,.ogg,.flac,.m4a,audio/*"
            aria-label="Upload audio files"
            data-testid="upload-input"
            className="sr-only"
            onChange={onFileChange}
          />
        </div>
      </header>
      <div className="shrink-0 border-b border-border p-4 sm:px-6 sm:py-4">
        <SearchPanel playlistId={targetPlaylist} />
        <UploadList />
      </div>
      <JobsPanel />
      {dragOver && (
        <div
          data-testid="drop-overlay"
          className="pointer-events-none absolute inset-0 z-40 grid place-items-center bg-primary/10 p-6"
        >
          <div className="flex items-center gap-2 rounded-[var(--radius-lg)] border border-dashed border-primary bg-background/90 px-4 py-3 text-sm font-medium text-foreground shadow-md">
            <Upload className="size-4" />
            Drop audio files to upload
          </div>
        </div>
      )}
    </div>
  );
}
