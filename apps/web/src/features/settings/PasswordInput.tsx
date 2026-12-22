import { Eye, EyeOff } from "lucide-react";
import { useState, type ComponentPropsWithoutRef } from "react";
import { Input } from "../../ui/input";
import { cn } from "../../ui/utils";

export function PasswordInput({
  className,
  ...props
}: Omit<ComponentPropsWithoutRef<typeof Input>, "type">) {
  const [visible, setVisible] = useState(false);
  return (
    <div className="relative">
      <Input
        type={visible ? "text" : "password"}
        className={cn("pr-11", className)}
        {...props}
      />
      <button
        type="button"
        aria-label={visible ? "Hide characters" : "Show characters"}
        aria-pressed={visible}
        className="absolute top-1/2 right-1 inline-flex min-h-(--control-h) min-w-(--control-h) -translate-y-1/2 cursor-pointer items-center justify-center rounded-[var(--radius-sm)] text-muted-foreground hover:text-foreground after:absolute after:top-1/2 after:left-1/2 after:-translate-x-1/2 after:-translate-y-1/2 after:min-h-(--hit) after:min-w-(--hit) after:content-['']"
        onClick={() => setVisible((value) => !value)}
      >
        {visible ? <EyeOff className="size-(--icon)" /> : <Eye className="size-(--icon)" />}
      </button>
    </div>
  );
}
