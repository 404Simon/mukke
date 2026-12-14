import { useEffect, useState, type KeyboardEvent } from "react";
import { cn } from "../../ui/utils";

export function InlineField({
  value,
  onSave,
  label,
  placeholder,
  allowEmpty = false,
  className,
  testId,
}: {
  value: string;
  onSave: (next: string) => void;
  label: string;
  placeholder?: string;
  allowEmpty?: boolean;
  className?: string;
  testId?: string;
}) {
  const [draft, setDraft] = useState(value);
  const [focused, setFocused] = useState(false);

  useEffect(() => {
    if (!focused) setDraft(value);
  }, [value, focused]);

  function commit() {
    const next = draft.trim();
    if (next === value) {
      setDraft(value);
      return;
    }
    if (!allowEmpty && next.length === 0) {
      setDraft(value);
      return;
    }
    onSave(next);
  }

  function onKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === "Enter") {
      event.preventDefault();
      event.currentTarget.blur();
    } else if (event.key === "Escape") {
      event.preventDefault();
      setDraft(value);
      event.currentTarget.blur();
    }
  }

  return (
    <input
      aria-label={label}
      data-testid={testId}
      value={draft}
      placeholder={placeholder}
      title={label}
      onChange={(event) => setDraft(event.target.value)}
      onFocus={() => setFocused(true)}
      onBlur={() => {
        setFocused(false);
        commit();
      }}
      onKeyDown={onKeyDown}
      className={cn(
        "-mx-1 w-[calc(100%+0.5rem)] rounded-[var(--radius-sm)] border border-transparent bg-transparent px-1 outline-none transition-colors placeholder:text-muted-foreground hover:border-border focus:border-ring",
        className,
      )}
    />
  );
}
