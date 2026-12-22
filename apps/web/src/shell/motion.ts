import type { ParsedLocation } from "@tanstack/react-router";
import { useCallback, type RefCallback } from "react";
import { useRegistry } from "./registry";

const HERO_NAME = "cover";
const PHONE = "(width < 48rem)";

interface LocationChange {
  fromLocation?: ParsedLocation;
  toLocation: ParsedLocation;
  pathChanged: boolean;
}

let animatedByBrowser = false;
let heroKey: string | null = null;
let heroElement: HTMLElement | null = null;

function ignoreSkippedTransitions(): void {
  if (typeof document.startViewTransition !== "function") return;
  const start = document.startViewTransition.bind(document);
  document.startViewTransition = (update) => {
    const transition = start(update);
    transition.ready.catch(() => undefined);
    return transition;
  };
}

export function initMotion(): void {
  ignoreSkippedTransitions();
  window.addEventListener(
    "popstate",
    (event) => {
      animatedByBrowser = event.hasUAVisualTransition;
    },
    { capture: true },
  );
}

function isTab(pathname: string): boolean {
  const phone = window.matchMedia(PHONE).matches;
  return useRegistry
    .getState()
    .nav.some((item) => item.to === pathname && (!phone || item.group === "main"));
}

export function transitionTypes({ fromLocation, toLocation, pathChanged }: LocationChange): string[] | false {
  const skip = animatedByBrowser;
  animatedByBrowser = false;
  if (skip || !pathChanged || fromLocation === undefined) return false;
  const back = (toLocation.state.__TSR_index ?? 0) < (fromLocation.state.__TSR_index ?? 0);
  if (isTab((back ? fromLocation : toLocation).pathname)) return ["tab"];
  return [back ? "back" : "forward"];
}

function setHero(element: HTMLElement): void {
  heroElement?.style.removeProperty("view-transition-name");
  element.style.setProperty("view-transition-name", HERO_NAME);
  heroElement = element;
}

export function useHeroTarget(): RefCallback<HTMLElement> {
  return useCallback((element) => {
    if (element !== null) setHero(element);
  }, []);
}

export function useHeroSource(key: string): { ref: RefCallback<HTMLElement>; prepare: () => void } {
  const ref = useCallback(
    (element: HTMLElement | null) => {
      if (element === null) return;
      element.dataset.hero = key;
      if (heroKey === key) setHero(element);
    },
    [key],
  );
  const prepare = useCallback(() => {
    heroKey = key;
    const element = document.querySelector<HTMLElement>(`[data-hero="${CSS.escape(key)}"]`);
    if (element !== null) setHero(element);
  }, [key]);
  return { ref, prepare };
}
