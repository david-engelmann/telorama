"use client";

import { useEffect, useRef, useState } from "react";
import { FindingsPane, SceneCanvas } from "./Viewer";
import { SANDBOX_SAMPLES } from "./samples";
import { analyzeTelemetry, type WasmAnalysisResult } from "./wasmEngine";

const MODE_LABELS: Record<string, string> = {
  incident: "Incident",
  trace: "Waterfall",
  map: "Service Map",
  sankey: "Sankey",
  heatmap: "Heatmap",
  agent: "Agent Run",
  token_burn: "Token Burn",
  profile: "Flame Graph",
};

export default function SandboxPanel({ isDark }: { isDark: boolean }) {
  const [sourceName, setSourceName] = useState<string>(SANDBOX_SAMPLES[0].filename);
  const [rawText, setRawText] = useState<string>(SANDBOX_SAMPLES[0].payload);
  const [mode, setMode] = useState<string>("auto");
  const [result, setResult] = useState<WasmAnalysisResult | null>(null);
  const [frameIdx, setFrameIdx] = useState<number>(0);
  const [busy, setBusy] = useState<boolean>(true);
  const [dragActive, setDragActive] = useState<boolean>(false);
  const [showPaste, setShowPaste] = useState<boolean>(false);
  const [pasteDraft, setPasteDraft] = useState<string>("");
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const runAnalysis = async (text: string, nextMode: string, label: string) => {
    setBusy(true);
    setSourceName(label);
    try {
      const res = await analyzeTelemetry(text, nextMode);
      setResult(res);
      if (res.ok && res.mode) {
        setMode(res.mode);
      }
      if (res.ok && res.frames && res.frames.length > 0) {
        setFrameIdx(res.frames.length - 1);
      } else {
        setFrameIdx(0);
      }
    } catch (err) {
      setResult({
        ok: false,
        error: err instanceof Error ? err.message : String(err),
      });
    } finally {
      setBusy(false);
    }
  };

  useEffect(() => {
    void runAnalysis(SANDBOX_SAMPLES[0].payload, "auto", SANDBOX_SAMPLES[0].filename);
  }, []);

  const handleFiles = async (files: FileList | null) => {
    const file = files?.[0];
    if (!file) return;
    const text = await file.text();
    setRawText(text);
    setPasteDraft(text);
    void runAnalysis(text, "auto", file.name);
  };

  const handleModeSwitch = (nextMode: string) => {
    setMode(nextMode);
    void runAnalysis(rawText, nextMode, sourceName);
  };

  const frames = result?.frames ?? [];
  const activeFrame = frames.length > 0 ? frames[Math.min(frameIdx, frames.length - 1)] : null;
  const activeSvg = activeFrame
    ? isDark
      ? activeFrame.svg_dark
      : activeFrame.svg
    : result?.ok
      ? isDark
        ? (result.svg_dark ?? "")
        : (result.svg_light ?? "")
      : "";
  const activeHash = activeFrame
    ? isDark
      ? activeFrame.svg_dark_fnv1a64
      : activeFrame.svg_fnv1a64
    : result?.ok
      ? isDark
        ? (result.svg_dark_hash ?? "")
        : (result.svg_light_hash ?? "")
      : "";
  const activeFindings = activeFrame ? activeFrame.findings : (result?.findings ?? []);
  const activeAnchors = activeFrame ? activeFrame.anchors : (result?.anchors ?? []);
  const activePanels = activeFrame ? activeFrame.panels : (result?.panels ?? []);
  const availableModes = result?.available_modes ?? [];

  return (
    <section className="record-section sandbox-section" aria-label="Local WASM Sandbox">
      <div className="sandbox-banner">
        <div>
          <span className="dialect-badge">Zero-Server WebAssembly Playground</span>
          <h2>Try your own telemetry locally</h2>
          <p className="section-question">
            Drop a Claude Code <code>.jsonl</code>, Codex <code>rollout-*.jsonl</code>,
            OTLP trace/log JSON, or folded CPU profile. Parsing, honesty checks, and
            SVG layout run strictly inside browser memory — zero bytes ever leave your machine.
          </p>
        </div>
        <div className="privacy-pill">Offline WASM · Zero Uploads</div>
      </div>

      <div
        className={dragActive ? "dropzone drag-active" : "dropzone"}
        onDragOver={(e) => {
          e.preventDefault();
          setDragActive(true);
        }}
        onDragLeave={() => setDragActive(false)}
        onDrop={(e) => {
          e.preventDefault();
          setDragActive(false);
          void handleFiles(e.dataTransfer.files);
        }}
      >
        <input
          ref={fileInputRef}
          type="file"
          accept=".json,.jsonl,.txt,.log"
          className="sr-only"
          onChange={(e) => void handleFiles(e.target.files)}
        />
        <div className="dropzone-copy">
          <strong>Drop a trace, session <code>.jsonl</code>, or CPU profile here</strong>
          <span className="muted-line">
            Active input: <code>{sourceName}</code>
            {result?.dialect ? ` · detected ${result.dialect}` : ""}
            {busy ? " · rendering in WASM…" : ""}
          </span>
        </div>
        <div className="dropzone-actions">
          <button
            type="button"
            className="tool-btn"
            onClick={() => fileInputRef.current?.click()}
          >
            Choose File
          </button>
          <button
            type="button"
            className="tool-btn"
            onClick={() => {
              setPasteDraft(rawText);
              setShowPaste((v) => !v);
            }}
          >
            {showPaste ? "Hide Paste Drawer" : "Paste Raw JSON / JSONL"}
          </button>
        </div>
      </div>

      {showPaste && (
        <div className="paste-drawer">
          <textarea
            className="paste-input mono"
            rows={7}
            value={pasteDraft}
            onChange={(e) => setPasteDraft(e.target.value)}
            placeholder="Paste OTLP JSON, Claude Code JSONL, Codex rollout JSONL, or folded profile lines…"
          />
          <div className="paste-actions">
            <button
              type="button"
              className="tab active"
              onClick={() => {
                setRawText(pasteDraft);
                void runAnalysis(pasteDraft, "auto", "pasted-input");
              }}
            >
              Analyze Input
            </button>
          </div>
        </div>
      )}

      <div className="sample-strip" role="group" aria-label="Curated failure samples">
        <span className="sample-heading">1-click failure stories:</span>
        {SANDBOX_SAMPLES.map((sample) => (
          <button
            key={sample.id}
            type="button"
            className={sourceName === sample.filename ? "sample-btn active" : "sample-btn"}
            title={sample.summary}
            onClick={() => {
              setRawText(sample.payload);
              setPasteDraft(sample.payload);
              void runAnalysis(sample.payload, "auto", sample.filename);
            }}
          >
            <span>{sample.label}</span>
            <span className="sample-tag">{sample.badge}</span>
          </button>
        ))}
      </div>

      {result && !result.ok && (
        <div className="sandbox-error" role="alert">
          <strong>Could not analyze {sourceName}:</strong> {result.error}
        </div>
      )}

      {result?.ok && (
        <>
          {(availableModes.length > 1 || frames.length > 1) && (
            <nav className="stepper" aria-label="Sandbox controls">
              {availableModes.length > 1 && (
                <div className="turn-pills" role="group" aria-label="Trace view mode">
                  {availableModes.map((m) => (
                    <button
                      key={m}
                      type="button"
                      className={mode === m ? "turn-pill active" : "turn-pill"}
                      onClick={() => handleModeSwitch(m)}
                    >
                      {MODE_LABELS[m] ?? m}
                    </button>
                  ))}
                </div>
              )}
              {frames.length > 1 && activeFrame && (
                <>
                  <div className="stepper-buttons">
                    <button
                      type="button"
                      disabled={frameIdx === 0}
                      onClick={() => setFrameIdx(frameIdx - 1)}
                    >
                      Previous
                    </button>
                    <span className="stepper-label">
                      Frame {activeFrame.frame} of {result.total_frames ?? frames.length} · after
                      turn {activeFrame.turns}
                    </span>
                    <button
                      type="button"
                      disabled={frameIdx >= frames.length - 1}
                      onClick={() => setFrameIdx(frameIdx + 1)}
                    >
                      Next
                    </button>
                  </div>
                  <div className="turn-pills" role="group" aria-label="Jump to turn">
                    {frames.map((item, idx) => (
                      <button
                        key={item.frame}
                        type="button"
                        className={idx === frameIdx ? "turn-pill active" : "turn-pill"}
                        onClick={() => setFrameIdx(idx)}
                      >
                        Turn {item.turns}
                      </button>
                    ))}
                  </div>
                </>
              )}
            </nav>
          )}

          <div className="section-grid">
            <SceneCanvas
              svg={activeSvg}
              hash={activeHash}
              label={result.title ?? sourceName}
              downloadName={`${sourceName.replace(/[^a-zA-Z0-9._-]+/g, "-")}-${activeHash || "render"}.svg`}
            />
            {activeFindings.length > 0 ? (
              <FindingsPane
                key={`${sourceName}-${mode}-${frameIdx}`}
                findings={activeFindings}
                anchors={activeAnchors}
                panels={activePanels}
              />
            ) : (
              <div className="inspector">
                <div className="inspector-head">
                  <span className="inspector-kind">Clean · zero findings</span>
                </div>
                <div className="inspector-subject">{result.title ?? sourceName}</div>
                <p className="inspector-statement">
                  {result.headline ?? "Rendered cleanly with zero errors or anomalies in window."}
                </p>
              </div>
            )}
          </div>
        </>
      )}
    </section>
  );
}
