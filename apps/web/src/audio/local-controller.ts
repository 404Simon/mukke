import { Engine, type EngineOptions } from "./engine";

export class LocalController extends Engine {
  constructor(options?: EngineOptions) {
    super(options);
  }
}
