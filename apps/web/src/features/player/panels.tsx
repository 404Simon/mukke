import { lazy, Suspense } from "react";
import { Spinner } from "../../ui/spinner";

const QueuePanel = lazy(() => import("./QueuePanel"));
const LyricsPanel = lazy(() => import("./LyricsPanel"));
const EternalView = lazy(() => import("./EternalView"));
const DjPanel = lazy(() => import("../dj/DjPanel"));
const SimilarPanel = lazy(() => import("./SimilarPanel"));

function PanelFallback() {
  return (
    <div className="grid h-full place-items-center">
      <Spinner />
    </div>
  );
}

export function QueueTab({
  fullscreen = false,
  onClose,
}: {
  fullscreen?: boolean;
  onClose?: () => void;
} = {}) {
  return (
    <Suspense fallback={<PanelFallback />}>
      <QueuePanel fullscreen={fullscreen} onClose={onClose} />
    </Suspense>
  );
}

export function LyricsTab() {
  return (
    <Suspense fallback={<PanelFallback />}>
      <LyricsPanel />
    </Suspense>
  );
}

export function EternalTab() {
  return (
    <Suspense fallback={<PanelFallback />}>
      <EternalView />
    </Suspense>
  );
}

export function SimilarTab() {
  return (
    <Suspense fallback={<PanelFallback />}>
      <SimilarPanel />
    </Suspense>
  );
}

export function DjTab() {
  return (
    <Suspense fallback={<PanelFallback />}>
      <DjPanel />
    </Suspense>
  );
}
