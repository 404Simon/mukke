import { LocalController, setController } from "../../audio";
import { useSession } from "../../data/session";
import { on } from "../../data/ws";
import { toast } from "../../ui/toast";
import { createSessionController } from "./session-controller";
import { useConnectUi } from "./state";

let installed = false;

function reportBlocked(deviceId: string): void {
  const { devices, selfDeviceId } = useConnectUi.getState();
  const device = devices.find(({ id }) => id === deviceId);
  const here = deviceId === selfDeviceId;
  toast({
    title: here ? "Your browser blocked playback" : `${device?.name ?? "The device"} couldn't start playing`,
    description: here
      ? "Click anywhere on this page, then try again."
      : device?.client === "web"
        ? "Click once in that browser tab, then try again."
        : "Open mukke on that device, then try again.",
  });
}

export function installConnectController(): void {
  if (installed) return;
  installed = true;
  let lastKey = "";
  let cleanup: (() => void) | null = null;

  const disposeCurrent = () => {
    if (cleanup === null) return;
    const run = cleanup;
    cleanup = null;
    run();
  };

  const setLocal = () => {
    const local = new LocalController();
    cleanup = () => {
      local.destroy();
    };
    setController(local);
  };

  const apply = () => {
    const { status, user } = useSession.getState();
    const key = status === "authenticated" && user !== null ? `${user.id}:${user.role}` : "";
    if (key === lastKey) return;
    lastKey = key;
    if (status === "authenticated" && user !== null && user.role !== "guest") {
      disposeCurrent();
      const controller = createSessionController();
      const stopReporting = on("blocked", (frame) => reportBlocked(frame.deviceId));
      cleanup = () => {
        stopReporting();
        controller.dispose();
      };
      setController(controller);
      return;
    }
    disposeCurrent();
    setLocal();
  };

  apply();
  useSession.subscribe(apply);
}
