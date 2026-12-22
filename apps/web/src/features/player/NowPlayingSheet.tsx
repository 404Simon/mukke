import { Dialog } from "@base-ui/react/dialog";
import { useRouter } from "@tanstack/react-router";
import { useRef, useState } from "react";
import { useNowPlayingOpen } from "../../shell/now-playing";
import { NowPlayingPage } from "./NowPlayingPage";

export function NowPlayingSheet() {
  const router = useRouter();
  const containerRef = useRef<HTMLDivElement | null>(null);
  const popupRef = useRef<HTMLDivElement | null>(null);
  const routed = useNowPlayingOpen();
  const [closing, setClosing] = useState(false);
  if (closing && !routed) setClosing(false);
  const open = routed && !closing;

  const close = () => {
    if (!open) return;
    setClosing(true);
    router.history.back();
  };

  return (
    <div ref={containerRef}>
      <Dialog.Root
        open={open}
        modal={false}
        disablePointerDismissal
        onOpenChange={(next) => {
          if (!next) close();
        }}
      >
        <Dialog.Portal container={containerRef}>
          <Dialog.Popup
            ref={popupRef}
            initialFocus={popupRef}
            aria-label="Now playing"
            className="absolute inset-0 z-40 outline-none transition-transform duration-(--move) ease-(--ease-out) will-change-transform data-[ending-style]:pointer-events-none data-[ending-style]:translate-y-full data-[starting-style]:translate-y-full"
          >
            <NowPlayingPage onClose={close} sheetRef={popupRef} />
          </Dialog.Popup>
        </Dialog.Portal>
      </Dialog.Root>
    </div>
  );
}
