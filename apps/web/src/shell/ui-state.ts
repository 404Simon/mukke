import { create } from "zustand";

export interface ShellUiState {
  sidebarCollapsed: boolean;
  toggleSidebar: () => void;
  setSidebarCollapsed: (collapsed: boolean) => void;
  paletteOpen: boolean;
  openPalette: () => void;
  closePalette: () => void;
  setPaletteOpen: (open: boolean) => void;
  helpOpen: boolean;
  toggleHelp: () => void;
  setHelpOpen: (open: boolean) => void;
  rightPanelOpen: boolean;
  activeRightTab: string | null;
  openRightPanel: (name: string) => void;
  closeRightPanel: () => void;
  toggleRightPanel: (name: string) => void;
}

function initialCollapsed(): boolean {
  try {
    return localStorage.getItem("mukke-sidebar-collapsed") === "1";
  } catch {
    return false;
  }
}

export const useShellUi = create<ShellUiState>((set, get) => ({
  sidebarCollapsed: initialCollapsed(),
  toggleSidebar: () => {
    const next = !get().sidebarCollapsed;
    try {
      localStorage.setItem("mukke-sidebar-collapsed", next ? "1" : "0");
    } catch {
      // Storage may be unavailable.
    }
    set({ sidebarCollapsed: next });
  },
  setSidebarCollapsed: (collapsed) => set({ sidebarCollapsed: collapsed }),
  paletteOpen: false,
  openPalette: () => set({ paletteOpen: true }),
  closePalette: () => set({ paletteOpen: false }),
  setPaletteOpen: (open) => set({ paletteOpen: open }),
  helpOpen: false,
  toggleHelp: () => set({ helpOpen: !get().helpOpen }),
  setHelpOpen: (open) => set({ helpOpen: open }),
  rightPanelOpen: false,
  activeRightTab: null,
  openRightPanel: (name) => set({ rightPanelOpen: true, activeRightTab: name }),
  closeRightPanel: () => set({ rightPanelOpen: false }),
  toggleRightPanel: (name) =>
    set((state) => ({
      rightPanelOpen: !(state.rightPanelOpen && state.activeRightTab === name),
      activeRightTab: name,
    })),
}));
