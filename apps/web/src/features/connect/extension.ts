import { createElement, lazy, Suspense } from "react";
import { installConnectController } from "./install";

const DevicePicker = lazy(() => import("./DevicePicker"));

function ConnectPlayerBarSlot() {
  return createElement(Suspense, { fallback: null }, createElement(DevicePicker));
}

installConnectController();

const extension = {
  playerBar: ConnectPlayerBarSlot,
};

export default extension;
