type WasmModule = typeof import("./pkg/eternal_wasm.js");

let loaded: Promise<WasmModule> | undefined;

export function loadWasm(): Promise<WasmModule> {
  loaded ??= import("./pkg/eternal_wasm.js").then(async (module) => {
    await module.default();
    return module;
  });
  return loaded;
}

export async function coreVersion(): Promise<string> {
  return (await loadWasm()).core_version();
}
