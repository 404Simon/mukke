import { useEffect } from "react";
import { registerCommand, type Command } from "../../shell/registry";

export function useRegisterCommands(commands: readonly Command[]): void {
  useEffect(() => {
    const disposers = commands.map(registerCommand);
    return () => {
      for (const dispose of disposers) dispose();
    };
  }, [commands]);
}
