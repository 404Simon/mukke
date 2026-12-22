import { Link } from "@tanstack/react-router";
import { Fragment } from "react";
import { useArtist } from "../../data/store";

function ArtistLink({ id }: { id: string }) {
  const artist = useArtist(id);
  return (
    <Link
      to="/artists/$id"
      params={{ id }}
      className="hover:text-foreground hover:underline [@media(pointer:coarse)]:pointer-events-none"
    >
      {artist?.name ?? "Unknown artist"}
    </Link>
  );
}

export function ArtistNames({ ids }: { ids: readonly string[] }) {
  if (ids.length === 0) return <>Unknown artist</>;
  return (
    <>
      {ids.map((id, index) => (
        <Fragment key={id}>
          {index > 0 ? ", " : null}
          <ArtistLink id={id} />
        </Fragment>
      ))}
    </>
  );
}
