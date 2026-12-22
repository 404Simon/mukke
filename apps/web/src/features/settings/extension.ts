import { createElement, lazy, Suspense } from "react";
import type { Extension } from "../../shell/extension";

const SettingsCommandHost = lazy(() =>
  import("./SettingsCommandHost").then((module) => ({ default: module.SettingsCommandHost })),
);

function SettingsHost() {
  return createElement(Suspense, { fallback: null }, createElement(SettingsCommandHost));
}

const extension: Extension = { hosts: SettingsHost };

export default extension;
