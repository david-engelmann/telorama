"use client";

import { useEffect, useState } from "react";
import SandboxPanel from "./SandboxPanel";

export interface EvidencePoint {
  label: string;
  value: string;
}

export interface Finding {
  rank: number;
  kind: string;
  subject: string;
  statement: string;
  evidence: EvidencePoint[];
  exemplars: string[];
}

export interface Anchor {
  rank: number;
  panel: number;
}

export interface IncidentData {
  svg: string;
  svg_fnv1a64: string;
  svg_dark: string;
  svg_dark_fnv1a64: string;
  investigation: Finding[];
  anchors: Anchor[];
  summary: {
    title: string;
    headline: string;
    generated_by: string;
    question: string;
    from_unix_ms: number;
    to_unix_ms: number;
    panels: string[];
  };
}

export interface FrameData {
  frame: number;
  turns: number;
  findings: Finding[];
  anchors: Anchor[];
  panels: string[];
  svg: string;
  svg_fnv1a64: string;
  svg_dark: string;
  svg_dark_fnv1a64: string;
}

export interface SessionData {
  session_id: string;
  dialect: string;
  frames: FrameData[];
}

export interface RecordData {
  record: {
    generator: string;
    engine_version: string;
    scene_version: string;
    fixtures: string[];
  };
  incident: IncidentData;
  sessions: SessionData[];
}

type ThemeMode = "auto" | "light" | "dark";

const KIND_LABELS: Record<string, string> = {
  errors: "Errors",
  latency: "Latency",
  fanout: "Fanout",
  wait: "Wait",
  cost: "Cost",
  thrash: "Thrash",
  cache: "Cache",
};

const DIALECT_LABELS: Record<string, string> = {
  claude_code: "Claude Code",
  codex: "Codex",
  genai: "GenAI",
  openinference: "OpenInference",
};

const PANEL_LABELS: Record<string, string> = {
  service_map: "service map",
  red_row: "error rate row",
  waterfall: "waterfall",
  heatmap: "heatmap",
  agent_run: "agent run",
};

function panelLabel(type: string): string {
  return PANEL_LABELS[type] ?? type;
}

function dialectLabel(dialect: string): string {
  return DIALECT_LABELS[dialect] ?? dialect;
}

function anchorPanel(
  anchors: Anchor[],
  panels: string[],
  rank: number
): string | null {
  const anchor = anchors.find((a) => a.rank === rank);
  if (!anchor) return null;
  const type = panels[anchor.panel];
  return type ? panelLabel(type) : null;
}

function downloadSvgFile(filename: string, svg: string) {
  const blob = new Blob([svg], { type: "image/svg+xml;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  document.body.appendChild(link);
  link.click();
  document.body.removeChild(link);
  URL.revokeObjectURL(url);
}

function Inspector({
  finding,
  shownIn,
}: {
  finding: Finding;
  shownIn: string | null;
}) {
  return (
    <div className="inspector">
      <div className="inspector-head">
        <span className={`kind-dot kind-${finding.kind}`} />
        <span className="inspector-kind">
          {KIND_LABELS[finding.kind] ?? finding.kind} · rank {finding.rank}
        </span>
      </div>
      <div className="inspector-subject">{finding.subject}</div>
      <p className="inspector-statement">{finding.statement}</p>
      <dl className="inspector-facts">
        {finding.evidence.map((point) => (
          <div className="fact" key={point.label}>
            <dt>{point.label}</dt>
            <dd>{point.value}</dd>
          </div>
        ))}
        {finding.exemplars.length > 0 && (
          <div className="fact">
            <dt>exemplars</dt>
            <dd className="mono">{finding.exemplars.join(" · ")}</dd>
          </div>
        )}
        {shownIn && (
          <div className="fact">
            <dt>shown in</dt>
            <dd>
              <span className="panel-pill">the {shownIn} panel</span>
            </dd>
          </div>
        )}
      </dl>
    </div>
  );
}

export function FindingsPane({
  findings,
  anchors,
  panels,
}: {
  findings: Finding[];
  anchors: Anchor[];
  panels: string[];
}) {
  const [selected, setSelected] = useState<number>(findings[0]?.rank ?? 0);
  const current =
    findings.find((f) => f.rank === selected) ?? findings[0];
  if (!current) return null;
  return (
    <div className="findings-pane">
      <Inspector
        finding={current}
        shownIn={anchorPanel(anchors, panels, current.rank)}
      />
      <ul className="findings-list">
        {findings.map((finding) => (
          <li key={finding.rank}>
            <button
              type="button"
              className={
                finding.rank === current.rank ? "row selected" : "row"
              }
              onClick={() => setSelected(finding.rank)}
            >
              <span className={`kind-dot kind-${finding.kind}`} />
              <span className="row-kind">
                {KIND_LABELS[finding.kind] ?? finding.kind}
              </span>
              <span className="row-subject">{finding.subject}</span>
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}

function tabSlug(tab: string, sessions: SessionData[]): string {
  if (tab === "all" || tab === "incident" || tab === "sandbox") return tab;
  const session = sessions.find((s) => s.session_id === tab);
  if (!session) return "all";
  return session.dialect === "claude_code" ? "claude-code" : session.dialect;
}

function tabFromHash(hash: string, sessions: SessionData[]): string {
  const slug = hash.replace(/^#/, "").trim().toLowerCase();
  if (!slug || slug === "all") return "all";
  if (slug === "incident") return "incident";
  if (slug === "sandbox") return "sandbox";
  const matched = sessions.find(
    (s) =>
      s.session_id.toLowerCase() === slug ||
      (s.dialect === "claude_code" ? "claude-code" : s.dialect) === slug
  );
  return matched ? matched.session_id : "all";
}

export function SceneCanvas({
  svg,
  hash,
  label,
  downloadName,
}: {
  svg: string;
  hash: string;
  label: string;
  downloadName: string;
}) {
  const [fullSize, setFullSize] = useState(false);
  const [copied, setCopied] = useState(false);

  const handleCopy = () => {
    if (typeof navigator === "undefined" || !navigator.clipboard?.writeText) {
      return;
    }
    navigator.clipboard
      .writeText(svg)
      .then(() => {
        setCopied(true);
        window.setTimeout(() => setCopied(false), 2000);
      })
      .catch(() => {});
  };

  return (
    <div className="scene-wrap">
      <div className="scene-toolbar">
        <span className="scene-hash mono">svg fnv1a64 {hash}</span>
        <div className="scene-actions">
          <button
            type="button"
            className="tool-btn"
            onClick={() => setFullSize((v) => !v)}
          >
            {fullSize ? "Fit width" : "100% scale"}
          </button>
          <button
            type="button"
            className="tool-btn"
            onClick={handleCopy}
          >
            {copied ? "Copied" : "Copy SVG"}
          </button>
          <button
            type="button"
            className="tool-btn"
            onClick={() => downloadSvgFile(downloadName, svg)}
          >
            Download SVG
          </button>
        </div>
      </div>
      <div
        className={fullSize ? "scene scene-actual" : "scene"}
        role="img"
        aria-label={label}
        dangerouslySetInnerHTML={{ __html: svg }}
      />
    </div>
  );
}

function SessionSection({
  session,
  isDark,
  keyboardActive,
}: {
  session: SessionData;
  isDark: boolean;
  keyboardActive: boolean;
}) {
  const [frameIdx, setFrameIdx] = useState<number>(session.frames.length - 1);
  useEffect(() => {
    if (!keyboardActive) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "ArrowLeft") {
        setFrameIdx((idx) => Math.max(0, idx - 1));
      } else if (e.key === "ArrowRight") {
        setFrameIdx((idx) => Math.min(session.frames.length - 1, idx + 1));
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [keyboardActive, session.frames.length]);

  const frame = session.frames[frameIdx];
  const activeSvg = isDark ? frame.svg_dark : frame.svg;
  const activeHash = isDark ? frame.svg_dark_fnv1a64 : frame.svg_fnv1a64;

  return (
    <section className="record-section">
      <div className="section-header">
        <div>
          <span className="dialect-badge">{dialectLabel(session.dialect)}</span>
          <h2>Session {session.session_id}</h2>
        </div>
        <p className="section-question">
          A recorded {session.dialect} session export, one frame per
          turn prefix. Stepping replaces the whole frame. The data
          never animates.
        </p>
      </div>
      <nav
        className="stepper"
        aria-label={`Frame stepper for session ${session.session_id}`}
      >
        <div className="stepper-buttons">
          <button
            type="button"
            disabled={frameIdx === 0}
            onClick={() => setFrameIdx(frameIdx - 1)}
          >
            Previous
          </button>
          <span className="stepper-label">
            Frame {frame.frame} of {session.frames.length} · after turn{" "}
            {frame.turns}
          </span>
          <button
            type="button"
            disabled={frameIdx === session.frames.length - 1}
            onClick={() => setFrameIdx(frameIdx + 1)}
          >
            Next
          </button>
        </div>
        {session.frames.length > 1 && (
          <div className="turn-pills" role="group" aria-label="Jump to turn">
            {session.frames.map((item, idx) => (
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
        )}
      </nav>
      <div className="section-grid">
        <SceneCanvas
          svg={activeSvg}
          hash={activeHash}
          label={`Session frame ${frame.frame}`}
          downloadName={`${session.session_id}-frame-${frame.frame}-${activeHash}.svg`}
        />
        <FindingsPane
          key={frame.frame}
          findings={frame.findings}
          anchors={frame.anchors}
          panels={frame.panels}
        />
      </div>
    </section>
  );
}

export default function Viewer({ data }: { data: RecordData }) {
  const { incident, sessions } = data;
  const [themeMode, setThemeMode] = useState<ThemeMode>("auto");
  const [systemDark, setSystemDark] = useState(false);
  const [activeTab, setActiveTab] = useState<string>("all");

  useEffect(() => {
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    setSystemDark(mq.matches);
    const listener = (e: MediaQueryListEvent) => setSystemDark(e.matches);
    mq.addEventListener("change", listener);
    return () => mq.removeEventListener("change", listener);
  }, []);

  useEffect(() => {
    const syncFromHash = () => {
      setActiveTab(tabFromHash(window.location.hash, sessions));
    };
    syncFromHash();
    window.addEventListener("hashchange", syncFromHash);
    return () => window.removeEventListener("hashchange", syncFromHash);
  }, [sessions]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      const target = e.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.tagName === "SELECT" ||
          target.isContentEditable)
      ) {
        return;
      }
      if (e.key === "t" || e.key === "T") {
        setThemeMode((prev) =>
          prev === "auto" ? "light" : prev === "light" ? "dark" : "auto"
        );
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const selectTab = (tab: string) => {
    setActiveTab(tab);
    const slug = tabSlug(tab, sessions);
    window.history.replaceState(null, "", `#${slug}`);
  };

  const isDark = themeMode === "dark" || (themeMode === "auto" && systemDark);
  const incidentSvg = isDark ? incident.svg_dark : incident.svg;
  const incidentHash = isDark ? incident.svg_dark_fnv1a64 : incident.svg_fnv1a64;

  const kindCounts = new Map<string, number>();
  for (const finding of incident.investigation) {
    kindCounts.set(finding.kind, (kindCounts.get(finding.kind) ?? 0) + 1);
  }
  for (const session of sessions) {
    const finalFrame = session.frames[session.frames.length - 1];
    if (finalFrame) {
      for (const finding of finalFrame.findings) {
        kindCounts.set(finding.kind, (kindCounts.get(finding.kind) ?? 0) + 1);
      }
    }
  }
  const canonical = ["errors", "latency", "wait", "cost"];
  const kindOrder = [
    ...canonical.filter((kind) => kindCounts.has(kind)),
    ...[...kindCounts.keys()].filter((kind) => !canonical.includes(kind)),
  ];

  const visibleSessions =
    activeTab === "all"
      ? sessions
      : sessions.filter((s) => s.session_id === activeTab);

  return (
    <div className="studio-root" data-theme={isDark ? "dark" : "light"}>
      <header className="masthead">
        <div className="masthead-inner">
          <div className="masthead-top">
            <div className="brand-lockup">
              <svg
                xmlns="http://www.w3.org/2000/svg"
                viewBox="0 0 44 44"
                width="34"
                height="34"
                aria-hidden="true"
              >
                <rect
                  x="1"
                  y="1"
                  width="42"
                  height="42"
                  rx="9"
                  fill="#1A1D21"
                  stroke="#30353D"
                  strokeWidth="1.5"
                />
                <rect x="7" y="9" width="30" height="5" rx="2.5" fill="#4DA3D8" />
                <rect x="11" y="16.5" width="20" height="5" rx="2.5" fill="#2FBF8F" />
                <rect x="17" y="24" width="15" height="5" rx="2.5" fill="#E69F00" />
                <rect x="26" y="31.5" width="11" height="5" rx="2.5" fill="#EE8434" />
                <circle cx="9.5" cy="34" r="2.2" fill="#EE8434" />
              </svg>
              <div>
                <div className="wordmark">TELORAMA · verdict studio</div>
                <p className="tagline">
                  One recorded run of the investigation layer over real fixture
                  data, rendered exactly as the tools produced it. The page
                  recomputes no finding, figure, or hash.
                </p>
              </div>
            </div>
            <div className="theme-toggle" role="group" aria-label="Color theme">
              {(["auto", "light", "dark"] as ThemeMode[]).map((mode) => (
                <button
                  key={mode}
                  type="button"
                  className={themeMode === mode ? "theme-btn active" : "theme-btn"}
                  onClick={() => setThemeMode(mode)}
                >
                  {mode[0].toUpperCase() + mode.slice(1)}
                </button>
              ))}
            </div>
          </div>
            <div className="provenance-row">
              <span className="prov-chip">generator {data.record.generator}</span>
              <span className="prov-chip">engine {data.record.engine_version}</span>
              <span className="prov-chip">scene spec {data.record.scene_version}</span>
              <span className="prov-chip">{data.record.fixtures.length} committed fixtures</span>
              <span className="prov-chip">FNV-1a verified</span>
              <span className="prov-chip shortcut-hint">← / → frames · t theme</span>
            </div>
        </div>
      </header>

      <nav className="studio-tabs" aria-label="View selector">
        <div className="tabs-inner">
          <div className="tabs-group">
            <button
              type="button"
              className={activeTab === "all" ? "tab active" : "tab"}
              onClick={() => selectTab("all")}
            >
              All Views ({1 + sessions.length})
            </button>
            <button
              type="button"
              className={activeTab === "sandbox" ? "tab tab-sandbox active" : "tab tab-sandbox"}
              onClick={() => selectTab("sandbox")}
            >
              Try Your Own Data
            </button>
            <button
              type="button"
              className={activeTab === "incident" ? "tab active" : "tab"}
              onClick={() => selectTab("incident")}
            >
              Checkout Incident
            </button>
            {sessions.map((session) => (
              <button
                key={session.session_id}
                type="button"
                className={activeTab === session.session_id ? "tab active" : "tab"}
                onClick={() => selectTab(session.session_id)}
              >
                {dialectLabel(session.dialect)}
              </button>
            ))}
          </div>
          <div className="studio-links">
            <a className="ext-link" href="https://david-engelmann.github.io/telorama/">
              Handbook ↗
            </a>
            <a className="ext-link" href="https://david-engelmann.github.io/telorama/gallery/">
              Gallery ↗
            </a>
            <a className="ext-link" href="https://github.com/david-engelmann/telorama">
              GitHub ↗
            </a>
          </div>
        </div>
      </nav>

      <main>
        {activeTab === "sandbox" ? (
          <SandboxPanel isDark={isDark} />
        ) : (
          <>
            <section className="summary-bar" aria-label="Record summary">
              <div className="summary-lead">
                <span className="summary-label">Look here first</span>
                <span className="summary-headline">{incident.summary.headline}</span>
              </div>
              <div className="summary-counts">
                {kindOrder.map((kind) => (
                  <div className="count" key={kind}>
                    <span className={`kind-dot kind-${kind}`} />
                    <span className="count-value">{kindCounts.get(kind)}</span>
                    <span className="count-label">
                      {KIND_LABELS[kind] ?? kind}
                    </span>
                  </div>
                ))}
                <span className="summary-scope">
                  Incident and each session&apos;s final frame
                </span>
              </div>
            </section>

            {(activeTab === "all" || activeTab === "incident") && (
              <section className="record-section">
                <div className="section-header">
                  <div>
                    <span className="dialect-badge">OTLP Incident</span>
                    <h2>{incident.summary.title}</h2>
                  </div>
                  <p className="section-question">{incident.summary.question}</p>
                </div>
                <div className="section-grid">
                  <SceneCanvas
                    svg={incidentSvg}
                    hash={incidentHash}
                    label={incident.summary.title}
                    downloadName={`checkout-incident-${incidentHash}.svg`}
                  />
                  <FindingsPane
                    findings={incident.investigation}
                    anchors={incident.anchors}
                    panels={incident.summary.panels}
                  />
                </div>
              </section>
            )}

            {visibleSessions.map((session) => (
              <SessionSection
                key={session.session_id}
                session={session}
                isDark={isDark}
                keyboardActive={activeTab === session.session_id}
              />
            ))}
          </>
        )}

        <footer className="footer">
          <p>
            This page proves one narrow thing. The record it renders
            matches what the tools produced from the committed fixtures,
            byte for byte, under a freshness gate in the test suite. It
            does not prove these are the right findings for your data,
            and the page recomputes no finding, figure, or hash.
          </p>
          <p>
            The corpus is the OpenTelemetry demo checkout trace and
            the recorded session exports, all committed as test
            fixtures. Between them they exercise every finding kind the
            investigation layer emits. The incident scene&apos;s heatmap
            panel carries no finding, so the quiet case is on the page
            too.
          </p>
        </footer>
      </main>
    </div>
  );
}
