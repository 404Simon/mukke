import { useEffect, useState, type FormEvent } from "react";
import { Button } from "../../ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "../../ui/dialog";
import { Input } from "../../ui/input";
import { Spinner } from "../../ui/spinner";
import { addTracksToPlaylist, createPlaylist } from "./mutations";
import { usePlaylistDialogs } from "./playlist-dialogs";

export function NewPlaylistDialogHost() {
  const open = usePlaylistDialogs((state) => state.newOpen);
  const close = usePlaylistDialogs((state) => state.closeNewPlaylist);
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (open) {
      setName("");
      setDescription("");
      setBusy(false);
    }
  }, [open]);

  async function submit(event: FormEvent) {
    event.preventDefault();
    const trimmed = name.trim();
    if (trimmed.length === 0 || busy) return;
    const { trackIds, onCreated } = usePlaylistDialogs.getState();
    setBusy(true);
    const playlist = await createPlaylist(trimmed, description.trim());
    if (playlist === null) {
      setBusy(false);
      return;
    }
    close();
    if (trackIds.length > 0) {
      await addTracksToPlaylist(trackIds, playlist.id, { undoDeletePlaylist: true });
    }
    onCreated?.(playlist);
  }

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next && !busy) close();
      }}
    >
      <DialogContent>
        <DialogTitle>New playlist</DialogTitle>
        <DialogDescription>Give the playlist a name. You can edit it later.</DialogDescription>
        <form className="mt-4 flex flex-col gap-3" onSubmit={(event) => void submit(event)}>
          <div className="flex flex-col gap-1.5">
            <label htmlFor="new-playlist-name" className="text-sm font-medium">
              Name
            </label>
            <Input
              id="new-playlist-name"
              autoFocus
              required
              value={name}
              onChange={(event) => setName(event.target.value)}
              placeholder="Playlist name"
            />
          </div>
          <div className="flex flex-col gap-1.5">
            <label htmlFor="new-playlist-description" className="text-sm font-medium">
              Description
            </label>
            <Input
              id="new-playlist-description"
              value={description}
              onChange={(event) => setDescription(event.target.value)}
              placeholder="Optional"
            />
          </div>
          <div className="mt-2 flex justify-end gap-2">
            <Button variant="outline" disabled={busy} onClick={close}>
              Cancel
            </Button>
            <Button type="submit" disabled={busy || name.trim().length === 0}>
              {busy && <Spinner />}
              Create
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}
