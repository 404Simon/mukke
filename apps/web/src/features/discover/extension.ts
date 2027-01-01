import { Compass } from "lucide-react";
import type { Extension } from "../../shell/extension";

const extension: Extension = {
  nav: [
    {
      id: "discover",
      label: "Discover",
      to: "/discover",
      icon: Compass,
      order: 5,
      group: "library",
      account: true,
      needsSimilarity: true,
    },
  ],
};

export default extension;
