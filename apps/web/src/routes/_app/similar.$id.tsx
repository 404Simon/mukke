import { createFileRoute } from "@tanstack/react-router";
import { SimilarPage } from "../../features/discover/SimilarPage";

export const Route = createFileRoute("/_app/similar/$id")({
  component: SimilarRoute,
});

function SimilarRoute() {
  const { id } = Route.useParams();
  return <SimilarPage key={id} trackId={id} />;
}
