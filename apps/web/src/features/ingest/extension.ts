import { IngestHost } from "./IngestHost";
import { downloadsNav } from "./nav";

const extension = {
  nav: [downloadsNav],
  hosts: IngestHost,
};

export default extension;
