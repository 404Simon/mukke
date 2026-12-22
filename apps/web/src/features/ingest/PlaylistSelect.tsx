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
    <Select<string>
        value={value}
        items={[
          { value: NO_PLAYLIST, label: "Library only" },
          ...playlists.map((playlist) => ({ value: playlist.id, label: playlist.name })),
        ]}
        onValueChange={(next) => onChange(next ?? NO_PLAYLIST)}
      >
        <SelectTrigger aria-label="Target playlist" className="max-w-56">
          <SelectValue placeholder="Library only" />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value={NO_PLAYLIST}>Library only</SelectItem>
          {playlists.map((playlist) => (
            <SelectItem key={playlist.id} value={playlist.id}>
              {playlist.name}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
  );
}
