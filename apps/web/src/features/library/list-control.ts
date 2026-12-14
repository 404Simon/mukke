export type ListCommand =
  | "play"
  | "play-next"
  | "add-queue"
  | "like"
  | "go-album"
  | "go-artist";

export interface ListController {
  move: (delta: number) => void;
  run: (command: ListCommand) => void;
  openMenu: () => void;
}

let active: ListController | null = null;

export function setActiveList(controller: ListController): () => void {
  active = controller;
  return () => {
    if (active === controller) active = null;
  };
}

export function moveListFocus(delta: number): boolean {
  if (active === null) return false;
  active.move(delta);
  return true;
}

export function runListCommand(command: ListCommand): boolean {
  if (active === null) return false;
  active.run(command);
  return true;
}

export function openListMenu(): boolean {
  if (active === null) return false;
  active.openMenu();
  return true;
}
