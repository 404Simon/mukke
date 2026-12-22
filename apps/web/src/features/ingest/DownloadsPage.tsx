import { Upload } from "lucide-react";
import { useEffect, useRef, useState, type ChangeEvent, type DragEvent } from "react";
import { usePlaylists } from "../../data/store";
import { Button } from "../../ui/button";
import { Page, PageHeader } from "../../ui/page";
import { GuestEmpty, useIsGuest } from "../playlists/PageBits";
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
  const guest = useIsGuest();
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

  if (guest) {
    return <GuestEmpty description="Sign in with an account to download and upload music." />;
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
    <Page id="downloads-page" title="Add music">
      <div
        className="min-h-[calc(100dvh-10rem)]"
        onDragEnter={onDragEnter}
        onDragOver={onDragOver}
        onDragLeave={onDragLeave}
        onDrop={onDrop}
      >
        <PageHeader title="Add music">
          <Button variant="outline" onClick={() => fileInputRef.current?.click()}>
            <Upload />
            Upload files
          </Button>
          <PlaylistSelect value={playlistId} onChange={setPlaylistId} />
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
        </PageHeader>
        <div className="grid gap-x-10 gap-y-8 px-4 @2xl:px-7 @5xl:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
          <SearchPanel playlistId={targetPlaylist} />
          <div className="min-w-0">
            <UploadList />
            <JobsPanel />
          </div>
        </div>
        {dragOver && (
          <div
            data-testid="drop-overlay"
            className="pointer-events-none fixed inset-0 z-40 grid place-items-center bg-primary text-primary-foreground"
          >
            <p className="poster text-7xl">Drop it</p>
          </div>
        )}
      </div>
    </Page>
  );
}
