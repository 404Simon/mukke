import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, test } from "vitest";
import {
  Button,
  EmptyState,
  Input,
  Kbd,
  Skeleton,
  Slider,
  Spinner,
  Switch,
  Tabs,
  TabsList,
  TabsPanel,
  TabsTab,
  cn,
} from "./index";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let container: HTMLDivElement | null = null;
let root: Root | null = null;

function render(element: React.ReactNode) {
  container = document.createElement("div");
  document.body.append(container);
  root = createRoot(container);
  act(() => {
    root?.render(element);
  });
  return container;
}

afterEach(() => {
  act(() => {
    root?.unmount();
  });
  container?.remove();
  root = null;
  container = null;
});

describe("ui primitives", () => {
  test("cn merges classes", () => {
    expect(cn("px-2", "px-4", undefined)).toBe("px-4");
  });

  test("renders core primitives with data-slot attributes and button defaults", () => {
    const view = render(
      <div>
        <Button>Save</Button>
        <Button variant="outline" disabled>
          Disabled
        </Button>
        <Input placeholder="Name" />
        <Kbd>Ctrl</Kbd>
        <Skeleton />
        <Spinner />
        <EmptyState title="Empty" description="Nothing yet" />
        <Switch aria-label="Toggle" defaultChecked />
        <Slider aria-label="Volume" defaultValue={30} />
        <Tabs defaultValue="one">
          <TabsList>
            <TabsTab value="one">One</TabsTab>
            <TabsTab value="two">Two</TabsTab>
          </TabsList>
          <TabsPanel value="one">Panel one</TabsPanel>
          <TabsPanel value="two">Panel two</TabsPanel>
        </Tabs>
      </div>,
    );
    const button = view.querySelector<HTMLButtonElement>('[data-slot="button"]');
    expect(button?.type).toBe("button");
    const disabled = view.querySelectorAll<HTMLButtonElement>('[data-slot="button"]')[1];
    expect(disabled?.disabled).toBe(true);
    expect(view.querySelector('[data-slot="input"]')?.tagName).toBe("INPUT");
    expect(view.querySelector('[data-slot="kbd"]')?.textContent).toBe("Ctrl");
    expect(view.querySelector('[data-slot="skeleton"]')).not.toBeNull();
    expect(view.querySelector('[data-slot="spinner"]')).not.toBeNull();
    expect(view.querySelector('[data-slot="empty-state"]')?.textContent).toContain("Empty");
    expect(view.querySelector('[data-slot="switch"]')).not.toBeNull();
    expect(view.querySelector('[data-slot="slider"]')).not.toBeNull();
    expect(view.querySelector('[data-slot="tabs-tab"]')?.textContent).toBe("One");
    expect(view.textContent).toContain("Panel one");
  });
});
