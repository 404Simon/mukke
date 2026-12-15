import { useRegistry, type Extension } from "./registry";

export type {
  Command,
  Extension,
  KeyBinding,
  KeyScope,
  NavItem,
  RightPanelTab,
} from "./registry";

interface ExtensionModule {
  default?: Extension;
  nav?: Extension["nav"];
  commands?: Extension["commands"];
  keybindings?: Extension["keybindings"];
  playerBar?: Extension["playerBar"];
  miniPlayer?: Extension["miniPlayer"];
  rightPanel?: Extension["rightPanel"];
  topbarRight?: Extension["topbarRight"];
  sidebar?: Extension["sidebar"];
}

const modules = import.meta.glob<ExtensionModule>("../features/*/extension.ts", {
  eager: true,
});

// The registry outlives hot reloads of this module, so the flag must too.
const hot = import.meta.hot?.data as { loaded?: boolean } | undefined;
let loaded = hot?.loaded === true;

export function loadExtensions(): void {
  if (loaded) return;
  loaded = true;
  if (hot !== undefined) hot.loaded = true;
  for (const module of Object.values(modules)) {
    const extension = module.default ?? (module as Extension);
    if (extension !== null && typeof extension === "object") {
      useRegistry.getState().registerExtension(extension);
    }
  }
}
