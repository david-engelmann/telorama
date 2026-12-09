import type { Anchor, Finding, FrameData } from "./Viewer";

export interface WasmAnalysisResult {
  ok: boolean;
  error?: string;
  kind?: "otlp_traces" | "agent_session" | "profile";
  dialect?: string;
  mode?: string;
  available_modes?: string[];
  title?: string;
  headline?: string;
  svg_light?: string;
  svg_light_hash?: string;
  svg_dark?: string;
  svg_dark_hash?: string;
  findings?: Finding[];
  anchors?: Anchor[];
  panels?: string[];
  frames?: FrameData[];
  total_frames?: number;
}

interface WasmExports {
  memory: WebAssembly.Memory;
  alloc: (len: number) => number;
  free_buf: (ptr: number, len: number) => void;
  analyze: (ptr: number, len: number) => bigint | number;
}

let cachedExports: Promise<WasmExports> | null = null;

async function loadWasm(): Promise<WasmExports> {
  const basePath = process.env.NEXT_PUBLIC_BASE_PATH || "";
  const url = `${basePath}/telorama_wasm.wasm`;
  let instance: WebAssembly.Instance;

  if (typeof WebAssembly.instantiateStreaming === "function") {
    try {
      const streamed = await WebAssembly.instantiateStreaming(fetch(url), {});
      instance = streamed.instance;
    } catch {
      const res = await fetch(url);
      if (!res.ok) {
        throw new Error(`Failed to fetch WASM engine (${res.status} ${res.statusText})`);
      }
      const bytes = await res.arrayBuffer();
      const loaded = await WebAssembly.instantiate(bytes, {});
      instance = loaded.instance;
    }
  } else {
    const res = await fetch(url);
    if (!res.ok) {
      throw new Error(`Failed to fetch WASM engine (${res.status} ${res.statusText})`);
    }
    const bytes = await res.arrayBuffer();
    const loaded = await WebAssembly.instantiate(bytes, {});
    instance = loaded.instance;
  }

  return instance.exports as unknown as WasmExports;
}

function getEngine(): Promise<WasmExports> {
  if (!cachedExports) {
    cachedExports = loadWasm().catch((err) => {
      cachedExports = null;
      throw err;
    });
  }
  return cachedExports;
}

export async function analyzeTelemetry(
  text: string,
  mode = "auto"
): Promise<WasmAnalysisResult> {
  const wasm = await getEngine();
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();
  const inputBytes = encoder.encode(JSON.stringify({ text, mode }));

  const inPtr = wasm.alloc(inputBytes.length);
  if (inputBytes.length > 0 && inPtr === 0) {
    throw new Error("WASM engine could not allocate input buffer");
  }

  let outPtr = 0;
  let outLen = 0;
  try {
    if (inputBytes.length > 0) {
      new Uint8Array(wasm.memory.buffer, inPtr, inputBytes.length).set(inputBytes);
    }
    const rawPacked = wasm.analyze(inPtr >>> 0, inputBytes.length);
    const packed = typeof rawPacked === "bigint" ? rawPacked : BigInt(rawPacked);
    outPtr = Number((packed >> BigInt(32)) & BigInt(0xffffffff));
    outLen = Number(packed & BigInt(0xffffffff));
    const jsonBytes =
      outLen > 0
        ? new Uint8Array(wasm.memory.buffer, outPtr, outLen).slice()
        : new Uint8Array(0);
    const jsonText = decoder.decode(jsonBytes);
    return JSON.parse(jsonText) as WasmAnalysisResult;
  } finally {
    if (inPtr !== 0) {
      wasm.free_buf(inPtr >>> 0, inputBytes.length);
    }
    if (outPtr !== 0 && outLen > 0) {
      wasm.free_buf(outPtr >>> 0, outLen);
    }
  }
}
