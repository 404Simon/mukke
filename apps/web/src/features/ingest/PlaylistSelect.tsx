import { usePlaylists } from "../../data/store";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "../../ui/select";

export const NO_PLAYLIST = "none";

export function PlaylistSelect({
  value,
  onChange,
}: {
  value: string;
  onChange: (value: string) => void;
}) {
  const playlists = usePlaylists();
  return (
    <div className="flex flex-col gap-1">
      <span className="text-xs font-medium text-muted-foreground">Target playlist</span>
      <Select<string>
        value={value}
        items={[
          { value: NO_PLAYLIST, label: "No playlist" },
          ...playlists.map((playlist) => ({ value: playlist.id, label: playlist.name })),
        ]}
        onValueChange={(next) => onChange(next ?? NO_PLAYLIST)}
      >
        <SelectTrigger aria-label="Target playlist" className="w-full sm:w-48">
          <SelectValue placeholder="No playlist" />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value={NO_PLAYLIST}>No playlist</SelectItem>
          {playlists.map((playlist) => (
            <SelectItem key={playlist.id} value={playlist.id}>
              {playlist.name}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </div>
  );
}
