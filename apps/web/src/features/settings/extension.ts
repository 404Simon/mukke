import { createElement, lazy, Suspense, type ComponentType } from "react";
import type { Extension } from "../../shell/extension";

const SettingsSidebar = lazy(() =>
  import("./SettingsSidebar").then((module) => ({ default: module.SettingsSidebar })),
);
const SettingsCommandHost = lazy(() =>
  import("./SettingsCommandHost").then((module) => ({ default: module.SettingsCommandHost })),
);

function slot(Component: ComponentType): ComponentType {
  return function Slot() {
    return createElement(Suspense, { fallback: null }, createElement(Component));
  };
}

const extension: Extension = {
  sidebar: slot(SettingsSidebar),
  topbarRight: slot(SettingsCommandHost),
};

export default extension;
