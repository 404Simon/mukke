import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/")({
  component: Home,
});

function Home() {
  return (
    <main className="grid min-h-screen place-items-center bg-background text-foreground">
      <h1 className="text-2xl font-semibold tracking-tight">mukke</h1>
    </main>
  );
}
