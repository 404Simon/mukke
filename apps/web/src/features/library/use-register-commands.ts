import { useEffect, useRef, type DependencyList } from "react";
import { registerCommand, type Command } from "../../shell/registry";

export function useRegisterCommands(create: () => Command[], deps: DependencyList): void {
  const createRef = useRef(create);
  createRef.current = create;
  useEffect(() => {
    const disposers = createRef.current().map(registerCommand);
    return () => {
      for (const dispose of disposers) dispose();
    };
  }, deps);
}
