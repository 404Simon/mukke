import { Fragment } from "react";
import { useArtist } from "../../data/store";

function ArtistName({ id }: { id: string }) {
  const artist = useArtist(id);
  return <span>{artist?.name ?? "Unknown artist"}</span>;
}

export function ArtistNames({ ids }: { ids: readonly string[] }) {
  if (ids.length === 0) return <>Unknown artist</>;
  return (
    <>
      {ids.map((id, index) => (
        <Fragment key={id}>
          {index > 0 ? ", " : null}
          <ArtistName id={id} />
        </Fragment>
      ))}
    </>
  );
}
