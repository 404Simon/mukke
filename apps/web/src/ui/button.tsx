import { Button as BaseButton } from "@base-ui/react/button";
import { cva, type VariantProps } from "class-variance-authority";
import type { ComponentPropsWithoutRef } from "react";
import { cn } from "./utils";

const buttonVariants = cva(
  "relative inline-flex shrink-0 cursor-pointer items-center justify-center gap-2 whitespace-nowrap rounded-full text-sm font-semibold transition-[scale,background-color,color] duration-100 after:absolute after:left-1/2 after:top-1/2 after:-translate-x-1/2 after:-translate-y-1/2 after:min-h-(--hit) after:min-w-(--hit) after:size-full after:content-[''] active:enabled:scale-[0.97] disabled:pointer-events-none disabled:opacity-64 [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-(--icon)",
  {
    variants: {
      variant: {
        default: "bg-primary text-primary-foreground hover:bg-primary/85",
        secondary: "bg-foreground text-background hover:bg-foreground/85",
        outline: "bg-foreground/10 hover:bg-foreground/16",
        ghost: "hover:bg-foreground/10",
        destructive: "bg-danger text-background hover:bg-danger/85",
        link: "text-tint underline-offset-4 hover:underline",
      },
      size: {
        default: "h-(--control-h) px-4",
        sm: "h-[calc(var(--control-h)-4px)] px-3 text-xs",
        lg: "h-[calc(var(--control-h)+10px)] px-6 text-base",
        icon: "size-(--control-h) p-0",
      },
    },
    defaultVariants: {
      variant: "default",
      size: "default",
    },
  },
);

export interface ButtonProps
  extends ComponentPropsWithoutRef<typeof BaseButton>,
    VariantProps<typeof buttonVariants> {}

export function Button({ className, variant, size, type = "button", ...props }: ButtonProps) {
  return (
    <BaseButton
      data-slot="button"
      type={type}
      className={cn(buttonVariants({ variant, size }), className)}
      {...props}
    />
  );
}

export { buttonVariants };
