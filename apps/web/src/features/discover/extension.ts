import { Compass } from "lucide-react";
import type { Extension } from "../../shell/extension";
import { useSimilarityAvailable } from "../library/similar";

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
      useVisible: useSimilarityAvailable,
    },
  ],
};

export default extension;
