import { createElement, lazy, Suspense } from "react";
import { installConnectController } from "./install";

const DevicePicker = lazy(() => import("./DevicePicker"));

function ConnectTopbarSlot() {
  return createElement(Suspense, { fallback: null }, createElement(DevicePicker));
}

installConnectController();

const extension = {
  topbarRight: ConnectTopbarSlot,
};

export default extension;
