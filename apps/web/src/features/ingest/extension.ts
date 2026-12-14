import { IngestHost } from "./IngestHost";
import { downloadsNav } from "./nav";

const extension = {
  nav: [downloadsNav],
  topbarRight: IngestHost,
};

export default extension;
