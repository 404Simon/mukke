import { Slider as BaseSlider } from "@base-ui/react/slider";
import type { ComponentPropsWithoutRef } from "react";
import { cn } from "./utils";

export interface SliderProps
  extends Omit<ComponentPropsWithoutRef<"div">, "defaultValue" | "onChange"> {
  value?: number;
  defaultValue?: number;
  onValueChange?: (value: number) => void;
  min?: number;
  max?: number;
  step?: number;
  disabled?: boolean;
}

export function Slider({
  className,
  value,
  defaultValue,
  onValueChange,
  min,
  max,
  step,
  disabled,
  "aria-label": ariaLabel,
  ...props
}: SliderProps) {
  return (
    <BaseSlider.Root
      data-slot="slider"
      className={cn(
        "relative flex w-full touch-none select-none items-center py-1.5 data-[disabled]:opacity-64",
        className,
      )}
      value={value}
      defaultValue={defaultValue}
      onValueChange={(next) => onValueChange?.(next)}
      min={min}
      max={max}
      step={step}
      disabled={disabled}
      {...props}
    >
      <BaseSlider.Control className="flex h-(--hit) w-full items-center">
        <BaseSlider.Track className="relative h-1 w-full grow overflow-hidden rounded-full bg-muted">
          <BaseSlider.Indicator className="h-full bg-primary" />
        </BaseSlider.Track>
        <BaseSlider.Thumb aria-label={ariaLabel} className="block size-[calc(var(--icon)+2px)] rounded-full border border-border bg-background opacity-100 shadow-xs transition-transform outline-none has-[:focus-visible]:ring-2 has-[:focus-visible]:ring-ring/40 data-[dragging]:scale-125" />
      </BaseSlider.Control>
    </BaseSlider.Root>
  );
}
