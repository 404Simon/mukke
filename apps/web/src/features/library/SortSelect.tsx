import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "../../ui/select";

export function SortSelect<T extends string>({
  value,
  options,
  onChange,
  label,
  testId,
  className,
}: {
  value: T;
  options: Record<T, string>;
  onChange: (value: T) => void;
  label: string;
  testId?: string;
  className?: string;
}) {
  return (
    <Select<T> items={options} value={value} onValueChange={(next) => next !== null && onChange(next)}>
      <SelectTrigger aria-label={label} data-testid={testId} className={className}>
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {(Object.keys(options) as T[]).map((option) => (
          <SelectItem key={option} value={option}>
            {options[option]}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}
