import { useRegistry, type Extension } from "./registry";

export type {
  Command,
  Extension,
  KeyBinding,
  NavItem,
} from "./registry";

const extensions = import.meta.glob<Extension>("../features/*/extension.ts", {
  eager: true,
  import: "default",
});

export function loadExtensions(): void {
  const { extensionsLoaded, registerExtension } = useRegistry.getState();
  if (extensionsLoaded) return;
  useRegistry.setState({ extensionsLoaded: true });
  for (const extension of Object.values(extensions)) registerExtension(extension);
}
