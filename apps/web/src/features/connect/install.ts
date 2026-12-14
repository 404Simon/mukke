import { LocalController, setController } from "../../audio";
import { useSession } from "../../data/session";
import { createSessionController } from "./session-controller";

let installed = false;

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
      cleanup = () => {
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
