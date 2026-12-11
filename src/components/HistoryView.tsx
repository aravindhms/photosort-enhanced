import { invoke } from "@tauri-apps/api/core";
import { ArrowRight, History, RotateCcw, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { RunItemRecord, RunSummary } from "../types";
import { formatBytes, formatDateTime } from "../utils/format";

interface HistoryViewProps {
  runs: RunSummary[];
  historyDbPath: string;
  isBusy: boolean;
  onRefresh: () => void;
  onUndoRun: (runId: string) => void;
  onDeleteRun: (runId: string) => void;
}

export function HistoryView({
  runs,
  historyDbPath,
  isBusy,
  onRefresh,
  onUndoRun,
  onDeleteRun,
}: HistoryViewProps) {
  const [selectedRunId, setSelectedRunId] = useState<string | null>(null);
  const [items, setItems] = useState<RunItemRecord[]>([]);
  const [loadingItems, setLoadingItems] = useState(false);

  useEffect(() => {
    if (!selectedRunId && runs.length > 0) {
      setSelectedRunId(runs[0].id);
    }
  }, [runs, selectedRunId]);

  useEffect(() => {
    if (!selectedRunId) {
      setItems([]);
      return;
    }
    setLoadingItems(true);
    invoke<RunItemRecord[]>("get_run_items", { runId: selectedRunId })
      .then((res) => setItems(res))
      .catch(() => setItems([]))
      .finally(() => setLoadingItems(false));
  }, [selectedRunId, runs]);

  const selectedRun = runs.find((r) => r.id === selectedRunId) ?? null;

  return (
    <div className="flex flex-col h-full max-w-6xl mx-auto space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="font-display text-2xl font-bold tracking-tight">
            SQLite Run History &amp; Smart Undo
          </h2>
          <p className="text-xs font-mono mt-1 truncate max-w-2xl" style={{ color: "var(--text-muted)" }}>
            Database: {historyDbPath}
          </p>
        </div>

        <button
          onClick={onRefresh}
          className="px-3.5 py-2 rounded-xl text-xs font-semibold border hover:border-emerald-500/50"
          style={{
            backgroundColor: "var(--bg-card)",
            borderColor: "var(--border-strong)",
          }}
        >
          Refresh History
        </button>
      </div>

      {runs.length === 0 ? (
        <div
          className="flex-1 rounded-2xl border flex flex-col items-center justify-center p-10 text-center space-y-2"
          style={{
            backgroundColor: "var(--bg-card)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <History className="w-8 h-8 text-emerald-400 opacity-70" />
          <div className="text-sm font-semibold">No sort sessions recorded yet</div>
          <p className="text-xs max-w-md" style={{ color: "var(--text-muted)" }}>
            Non-simulation Copy and Safe Move runs are logged incrementally here so even partial or
            cancelled runs can be undone cleanly.
          </p>
        </div>
      ) : (
        <div className="flex-1 min-h-0 grid grid-cols-1 lg:grid-cols-12 gap-4">
          {/* Runs List */}
          <div
            className="lg:col-span-5 rounded-2xl border overflow-y-auto p-2 space-y-2"
            style={{
              backgroundColor: "var(--bg-card)",
              borderColor: "var(--border-subtle)",
            }}
          >
            {runs.map((run) => {
              const active = run.id === selectedRunId;
              return (
                <button
                  key={run.id}
                  onClick={() => setSelectedRunId(run.id)}
                  className={`w-full text-left rounded-xl border p-3.5 transition-all ${
                    active
                      ? "border-emerald-500 bg-emerald-500/10"
                      : "hover:border-emerald-500/40"
                  }`}
                  style={!active ? { borderColor: "var(--border-subtle)" } : undefined}
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-xs font-mono font-semibold">
                      {formatDateTime(run.started_at)}
                    </span>
                    <StatusPill status={run.status} />
                  </div>
                  <div className="text-xs font-mono mt-1.5 truncate">
                    {run.source_dir} → {run.destination_dir}
                  </div>
                  <div
                    className="flex flex-wrap gap-3 text-[11px] font-mono mt-2"
                    style={{ color: "var(--text-muted)" }}
                  >
                    <span>Mode: {run.process_mode.toUpperCase()}</span>
                    <span>Done: {run.processed_files}</span>
                    <span>Undoable: {run.undoable_count}</span>
                    <span>{formatBytes(run.bytes_processed)}</span>
                  </div>
                </button>
              );
            })}
          </div>

          {/* Selected Run Details */}
          <div
            className="lg:col-span-7 rounded-2xl border flex flex-col overflow-hidden"
            style={{
              backgroundColor: "var(--bg-card)",
              borderColor: "var(--border-subtle)",
            }}
          >
            {selectedRun && (
              <>
                <div
                  className="p-4 border-b flex flex-wrap items-center justify-between gap-3"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <div className="min-w-0">
                    <div className="text-xs font-mono" style={{ color: "var(--text-muted)" }}>
                      Run ID: {selectedRun.id}
                    </div>
                    <div className="text-sm font-semibold mt-0.5">
                      {selectedRun.folder_structure} · {selectedRun.process_mode.toUpperCase()}
                    </div>
                  </div>

                  <div className="flex items-center gap-2">
                    {selectedRun.undoable_count > 0 && (
                      <button
                        onClick={() => onUndoRun(selectedRun.id)}
                        disabled={isBusy}
                        className="flex items-center gap-1.5 px-3.5 py-2 rounded-xl text-xs font-bold bg-rose-500/15 text-rose-400 border border-rose-500/40 hover:bg-rose-500/25 disabled:opacity-40"
                      >
                        <RotateCcw className="w-3.5 h-3.5" />
                        Undo {selectedRun.undoable_count} Files
                      </button>
                    )}
                    <button
                      onClick={() => onDeleteRun(selectedRun.id)}
                      disabled={isBusy}
                      className="p-2 rounded-xl border text-slate-400 hover:text-rose-400 hover:border-rose-500/40"
                      style={{ borderColor: "var(--border-subtle)" }}
                      title="Delete history entry"
                    >
                      <Trash2 className="w-4 h-4" />
                    </button>
                  </div>
                </div>

                <div className="flex-1 overflow-y-auto divide-y" style={{ borderColor: "var(--border-subtle)" }}>
                  {loadingItems ? (
                    <div className="p-6 text-xs font-mono" style={{ color: "var(--text-muted)" }}>
                      Loading recorded file operations…
                    </div>
                  ) : items.length === 0 ? (
                    <div className="p-6 text-xs font-mono" style={{ color: "var(--text-muted)" }}>
                      No file items recorded for this run.
                    </div>
                  ) : (
                    items.slice(0, 500).map((item) => (
                      <div
                        key={item.id}
                        className="px-4 py-2.5 text-[11px] font-mono space-y-1"
                        style={{ borderColor: "var(--border-subtle)" }}
                      >
                        <div className="flex items-center justify-between gap-2">
                          <span className="uppercase font-semibold text-emerald-400">
                            {item.action} · {item.status}
                          </span>
                          <span style={{ color: "var(--text-muted)" }}>
                            {formatBytes(item.bytes)} · {item.blake3_hash.slice(0, 12)}…
                          </span>
                        </div>
                        <div className="flex items-center gap-1.5 truncate" style={{ color: "var(--text-muted)" }}>
                          <span className="truncate">{item.original_path}</span>
                          <ArrowRight className="w-3 h-3 shrink-0" />
                          <span className="truncate" style={{ color: "var(--text-secondary)" }}>
                            {item.new_path}
                          </span>
                        </div>
                      </div>
                    ))
                  )}
                </div>
              </>
            )}
          </div>
        </div>
      )}
    </div>
  );
}

function StatusPill({ status }: { status: RunSummary["status"] }) {
  const map: Record<RunSummary["status"], string> = {
    completed: "bg-emerald-500/15 text-emerald-400 border-emerald-500/30",
    completed_with_errors: "bg-amber-500/15 text-amber-400 border-amber-500/30",
    cancelled: "bg-rose-500/15 text-rose-400 border-rose-500/30",
    undone: "bg-slate-500/15 text-slate-400 border-slate-500/30",
    running: "bg-sky-500/15 text-sky-400 border-sky-500/30",
  };
  return (
    <span className={`px-2 py-0.5 rounded-full text-[10px] font-mono uppercase border ${map[status]}`}>
      {status.replace(/_/g, " ")}
    </span>
  );
}
