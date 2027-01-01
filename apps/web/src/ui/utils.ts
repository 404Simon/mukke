import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

export function closestElement(target: EventTarget, selector: string): HTMLElement | null {
  return target instanceof Element ? target.closest<HTMLElement>(selector) : null;
}

export function cn(...inputs: ClassValue[]): string {
  return twMerge(clsx(inputs));
}
