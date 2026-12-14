import { Check, Laptop, Monitor, Smartphone } from "lucide-react";
import { sendFrame } from "../../data/ws";
import { Button } from "../../ui/button";
import {
  Menu,
  MenuContent,
  MenuItem,
  MenuLabel,
  MenuTrigger,
} from "../../ui/menu";
import { toast } from "../../ui/toast";
import { useConnectUi } from "./state";

function ClientIcon({
  client,
  className,
}: {
  client: "web" | "desktop" | "android";
  className?: string;
}) {
  if (client === "android") return <Smartphone className={className} />;
  if (client === "desktop") return <Laptop className={className} />;
  return <Monitor className={className} />;
}

export default function DevicePicker() {
  const devices = useConnectUi((state) => state.devices);
  const activeDeviceId = useConnectUi((state) => state.activeDeviceId);
  const selfDeviceId = useConnectUi((state) => state.selfDeviceId);
  const playing = useConnectUi((state) => state.playing);
  const eternalEnabled = useConnectUi((state) => state.eternalEnabled);
  if (devices.length === 0) return null;
  const active = devices.find((device) => device.id === activeDeviceId) ?? null;
  const otherActive = active !== null && active.id !== selfDeviceId;
  const self = devices.find((device) => device.id === selfDeviceId) ?? null;
  const triggerText = otherActive
    ? `Playing on ${active.name}`
    : self !== null
      ? "This device"
      : "Devices";
  const triggerIcon = self?.client ?? "web";
  return (
    <div data-testid="connect-device-picker-slot" className="flex shrink-0 items-center pr-2">
      <Menu>
        <MenuTrigger
          render={
            <Button
              variant="ghost"
              size="sm"
              data-testid="connect-device-picker"
              aria-label={`Devices: ${triggerText}`}
              title={triggerText}
              className="max-w-56 min-w-0 gap-1.5 px-2"
            />
          }
        >
          <ClientIcon client={triggerIcon} className="size-4 shrink-0" />
          <span
            data-testid={otherActive ? "connect-playing-on" : "connect-device-label"}
            className="truncate"
          >
            {triggerText}
          </span>
        </MenuTrigger>
        <MenuContent align="end">
          <MenuLabel>Devices</MenuLabel>
          {devices.map((device) => {
            const isActive = device.id === activeDeviceId;
            return (
              <MenuItem
                key={device.id}
                data-testid="connect-device-item"
                data-device-id={device.id}
                data-active={isActive ? "" : undefined}
                data-self={device.id === selfDeviceId ? "" : undefined}
                aria-label={
                  isActive
                    ? `${device.name} (active)`
                    : device.id === selfDeviceId
                      ? `${device.name} (this device)`
                      : `Transfer to ${device.name}`
                }
                disabled={!device.canPlay}
                onClick={() => {
                  if (isActive) return;
                  sendFrame({ t: "transfer", toDeviceId: device.id, play: playing });
                  if (eternalEnabled) {
                    toast({
                      title: `Playing on ${device.name}`,
                      description: "Eternal mode restarts on the new device",
                    });
                  }
                }}
              >
                <ClientIcon client={device.client} className="size-4 shrink-0 text-muted-foreground" />
                <span className="min-w-0 flex-1 truncate">{device.name}</span>
                {device.id === selfDeviceId && (
                  <span className="shrink-0 text-xs text-muted-foreground">this device</span>
                )}
                {isActive && (
                  <Check data-testid="connect-device-active" className="size-4 shrink-0 text-primary" />
                )}
              </MenuItem>
            );
          })}
          {eternalEnabled && (
            <p
              data-testid="connect-eternal-note"
              className="border-t border-border px-2 pt-1.5 pb-1 text-xs text-muted-foreground"
            >
              Eternal mode restarts on the new device
            </p>
          )}
        </MenuContent>
      </Menu>
    </div>
  );
}
