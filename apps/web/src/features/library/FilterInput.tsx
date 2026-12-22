import { Search } from "lucide-react";
import { Input } from "../../ui/input";

export function FilterInput({
  value,
  onChange,
  label,
  testId,
}: {
  value: string;
  onChange: (value: string) => void;
  label: string;
  testId?: string;
}) {
  return (
    <div className="relative min-w-0 max-sm:flex-1 sm:w-56">
      <Search className="pointer-events-none absolute top-1/2 left-3.5 size-4 -translate-y-1/2 text-muted-foreground" />
      <Input
        type="search"
        enterKeyHint="search"
        aria-label={label}
        data-testid={testId}
        placeholder="Filter"
        value={value}
        onChange={(event) => onChange(event.target.value)}
        className="pl-10"
      />
    </div>
  );
}
