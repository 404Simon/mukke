import { X } from "lucide-react";
import { bindingLabel, useRegistry, type KeyBinding, type KeyScope } from "./registry";
import { useShellUi } from "./ui-state";
import { Kbd } from "../ui/kbd";
import { Sheet, SheetClose, SheetContent, SheetDescription, SheetTitle } from "../ui/sheet";

const SCOPE_ORDER: KeyScope[] = ["global", "list", "player", "dialog"];
const SCOPE_LABELS: Record<KeyScope, string> = {
  global: "Global",
  list: "Lists",
  player: "Player",
  dialog: "Dialogs",
};

function describe(binding: KeyBinding, commandTitles: Map<string, string>): string {
  if (binding.description !== undefined) return binding.description;
  if (binding.command !== undefined) {
    const title = commandTitles.get(binding.command);
    if (title !== undefined) return title;
  }
  return binding.id ?? "Action";
}

export function ShortcutHelp() {
  const open = useShellUi((state) => state.helpOpen);
  const setOpen = useShellUi((state) => state.setHelpOpen);
  const bindings = useRegistry((state) => state.keybindings);
  const commands = useRegistry((state) => state.commands);
  const commandTitles = new Map(commands.map((command) => [command.id, command.title]));
  return (
    <Sheet open={open} onOpenChange={setOpen}>
      <SheetContent side="right" data-testid="shortcut-help">
        <div className="flex items-start justify-between gap-4">
          <div>
            <SheetTitle>Keyboard shortcuts</SheetTitle>
            <SheetDescription>Every shortcut registered by the app and its features.</SheetDescription>
          </div>
          <SheetClose
            aria-label="Close keyboard shortcuts"
            className="relative inline-flex size-(--control-h) min-h-(--control-h) min-w-(--control-h) shrink-0 cursor-pointer items-center justify-center rounded-[var(--control-radius)] text-muted-foreground hover:bg-accent hover:text-foreground after:absolute after:left-1/2 after:top-1/2 after:-translate-x-1/2 after:-translate-y-1/2 after:min-h-(--hit) after:min-w-(--hit) after:content-['']"
          >
            <X className="size-(--icon)" />
          </SheetClose>
        </div>
        <div className="flex flex-col gap-5 overflow-y-auto">
          {SCOPE_ORDER.map((scope) => {
            const list = bindings.filter((binding) => (binding.scope ?? "global") === scope);
            if (list.length === 0) return null;
            return (
              <section key={scope} className="flex flex-col gap-1.5">
                <h2 className="text-xs font-medium uppercase tracking-wide text-muted-foreground">
                  {SCOPE_LABELS[scope]}
                </h2>
                <dl className="flex flex-col gap-1">
                  {list.map((binding, index) => (
                    <div
                      key={`${binding.id ?? bindingLabel(binding)}-${index}`}
                      className="flex items-center justify-between gap-4 rounded-[var(--radius-sm)] px-1 py-1 text-sm"
                    >
                      <dt className="text-foreground">{describe(binding, commandTitles)}</dt>
                      <dd className="shrink-0">
                        <Kbd>{bindingLabel(binding)}</Kbd>
                      </dd>
                    </div>
                  ))}
                </dl>
              </section>
            );
          })}
          {bindings.length === 0 && (
            <p className="text-sm text-muted-foreground">No shortcuts are registered.</p>
          )}
        </div>
      </SheetContent>
    </Sheet>
  );
}
