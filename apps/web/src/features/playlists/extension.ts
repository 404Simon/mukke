import { Heart, History, ListMusic } from "lucide-react";
import type { Extension } from "../../shell/extension";
import { PlaylistCommandHost } from "./PlaylistCommandHost";
import { PlaylistsSidebar } from "./SidebarPlaylists";

const extension: Extension = {
  nav: [
    { id: "playlists", label: "Playlists", to: "/playlists", icon: ListMusic, order: 30, group: "library", account: true },
    { id: "liked", label: "Liked", to: "/liked", icon: Heart, order: 40, group: "library", account: true },
    { id: "history", label: "History", to: "/history", icon: History, order: 50, group: "library", account: true },
  ],
  sidebar: PlaylistsSidebar,
  hosts: PlaylistCommandHost,
};

export default extension;
