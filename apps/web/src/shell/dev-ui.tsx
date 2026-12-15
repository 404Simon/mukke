import { useState, type ReactNode } from "react";
import { Button } from "../ui/button";
import {
  Command,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
  CommandSeparator,
} from "../ui/command";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "../ui/context-menu";
import { Dialog, DialogContent, DialogDescription, DialogTitle, DialogTrigger } from "../ui/dialog";
import { EmptyState } from "../ui/empty-state";
import { Input } from "../ui/input";
import { Kbd } from "../ui/kbd";
import {
  Menu,
  MenuContent,
  MenuItem,
  MenuSeparator,
  MenuTrigger,
} from "../ui/menu";
import { Popover, PopoverContent, PopoverDescription, PopoverTitle, PopoverTrigger } from "../ui/popover";
import { ScrollArea } from "../ui/scroll-area";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "../ui/select";
import { Sheet, SheetContent, SheetDescription, SheetTitle, SheetTrigger } from "../ui/sheet";
import { Skeleton } from "../ui/skeleton";
import { Slider } from "../ui/slider";
import { Spinner } from "../ui/spinner";
import { Switch } from "../ui/switch";
import { Tabs, TabsList, TabsPanel, TabsTab } from "../ui/tabs";
import { toast } from "../ui/toast";
import { Tooltip, TooltipContent, TooltipTrigger } from "../ui/tooltip";

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-3 rounded-[var(--radius-lg)] border border-border bg-card p-4">
      <h2 className="text-sm font-semibold">{title}</h2>
      <div className="flex flex-wrap items-center gap-2">{children}</div>
    </section>
  );
}

export default function DevUi() {
  const [slider, setSlider] = useState(40);
  const [checked, setChecked] = useState(true);
  const [query, setQuery] = useState("");
  return (
    <main className="min-h-dvh overflow-y-auto bg-background px-6 py-6 text-foreground">
      <div className="mx-auto flex max-w-5xl flex-col gap-4">
        <h1 className="text-xl font-semibold tracking-tight">UI primitives</h1>
        <Section title="Button">
          <Button>Default</Button>
          <Button variant="secondary">Secondary</Button>
          <Button variant="outline">Outline</Button>
          <Button variant="ghost">Ghost</Button>
          <Button variant="destructive">Destructive</Button>
          <Button variant="link">Link</Button>
          <Button size="sm">Small</Button>
          <Button size="icon" aria-label="Icon button">
            +
          </Button>
          <Button disabled>Disabled</Button>
        </Section>
        <Section title="Input, Kbd, Skeleton, Spinner">
          <Input placeholder="Search" className="max-w-xs" />
          <Kbd>Ctrl</Kbd>
          <Kbd>K</Kbd>
          <Skeleton className="h-8 w-32" />
          <Spinner />
        </Section>
        <Section title="Dialog and Sheet">
          <Dialog>
            <DialogTrigger render={<Button variant="outline" />}>Open dialog</DialogTrigger>
            <DialogContent>
              <DialogTitle>Dialog title</DialogTitle>
              <DialogDescription>Dialog description with keyboard support.</DialogDescription>
            </DialogContent>
          </Dialog>
          <SheetPreview />
        </Section>
        <Section title="Menu, Context menu, Popover, Tooltip">
          <Menu>
            <MenuTrigger render={<Button variant="outline" />}>Open menu</MenuTrigger>
            <MenuContent>
              <MenuItem>First item</MenuItem>
              <MenuSeparator />
              <MenuItem>Second item</MenuItem>
            </MenuContent>
          </Menu>
          <ContextMenu>
            <ContextMenuTrigger className="flex h-8 items-center rounded-[var(--control-radius)] border border-dashed border-border px-3 text-sm">
              Right click here
            </ContextMenuTrigger>
            <ContextMenuContent>
              <ContextMenuItem>Copy</ContextMenuItem>
              <ContextMenuSeparator />
              <ContextMenuItem>Delete</ContextMenuItem>
            </ContextMenuContent>
          </ContextMenu>
          <Popover>
            <PopoverTrigger render={<Button variant="outline" />}>Open popover</PopoverTrigger>
            <PopoverContent>
              <PopoverTitle>Popover</PopoverTitle>
              <PopoverDescription>Floating content with focus handling.</PopoverDescription>
            </PopoverContent>
          </Popover>
          <Tooltip>
            <TooltipTrigger render={<Button variant="outline" />}>Hover tooltip</TooltipTrigger>
            <TooltipContent>Helpful hint</TooltipContent>
          </Tooltip>
        </Section>
        <Section title="Select, Slider, Switch">
          <Select defaultValue="apple">
            <SelectTrigger aria-label="Fruit" className="w-40">
              <SelectValue placeholder="Choose fruit" />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="apple">Apple</SelectItem>
              <SelectItem value="banana">Banana</SelectItem>
              <SelectItem value="cherry">Cherry</SelectItem>
            </SelectContent>
          </Select>
          <Slider
            className="w-48"
            value={slider}
            onValueChange={setSlider}
            min={0}
            max={100}
            aria-label="Volume"
          />
          <Switch checked={checked} onCheckedChange={setChecked} aria-label="Enable switch" />
        </Section>
        <Section title="Tabs and Scroll area">
          <Tabs defaultValue="one" className="w-full">
            <TabsList>
              <TabsTab value="one">One</TabsTab>
              <TabsTab value="two">Two</TabsTab>
            </TabsList>
            <TabsPanel value="one" className="pt-3 text-sm">
              First panel
            </TabsPanel>
            <TabsPanel value="two" className="pt-3 text-sm">
              Second panel
            </TabsPanel>
          </Tabs>
          <ScrollArea className="h-24 w-full rounded-[var(--radius-md)] border border-border">
            <div className="flex flex-col gap-2 p-3 text-sm">
              {Array.from({ length: 12 }, (_, index) => (
                <p key={index}>Scrollable row {index + 1}</p>
              ))}
            </div>
          </ScrollArea>
        </Section>
        <Section title="Toast, Empty state">
          <Button
            variant="outline"
            onClick={() => toast({ title: "Saved", description: "Changes were stored." })}
          >
            Show toast
          </Button>
          <EmptyState title="Nothing here yet" description="Items will appear here." />
        </Section>
        <Section title="Command">
          <Command className="w-full max-w-md">
            <CommandInput
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="Type a command"
              aria-label="Command demo"
            />
            <CommandList className="max-h-48">
              {["Play", "Pause", "Next"].filter((item) =>
                item.toLowerCase().includes(query.toLowerCase()),
              ).length === 0 ? (
                <CommandEmpty>No matching items</CommandEmpty>
              ) : (
                <CommandGroup heading="Playback">
                  {["Play", "Pause", "Next"]
                    .filter((item) => item.toLowerCase().includes(query.toLowerCase()))
                    .map((item) => (
                      <CommandItem key={item} selected={item === "Play"}>
                        {item}
                      </CommandItem>
                    ))}
                </CommandGroup>
              )}
              <CommandSeparator />
            </CommandList>
          </Command>
        </Section>
      </div>
    </main>
  );
}

function SheetPreview() {
  return (
    <Sheet>
      <SheetTrigger render={<Button variant="outline" />}>Open sheet</SheetTrigger>
      <SheetContent side="right">
        <SheetTitle>Sheet title</SheetTitle>
        <SheetDescription>Side panel content.</SheetDescription>
      </SheetContent>
    </Sheet>
  );
}
