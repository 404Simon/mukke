import { PlaylistCommandHost } from "./PlaylistCommandHost";
import { PlaylistsSidebar } from "./SidebarPlaylists";

const extension = {
  sidebar: PlaylistsSidebar,
  topbarRight: PlaylistCommandHost,
};

export default extension;
