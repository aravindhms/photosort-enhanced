import { useVirtualizer } from "@tanstack/react-virtual";
import {
  AlertCircle,
  ArrowRight,
  CheckCircle2,
  CopyCheck,
  Eye,
  FileWarning,
  Search,
  Sparkles,
} from "lucide-react";
import { useMemo, useRef, useState } from "react";
import { DryRunPlan, PlanDisposition, PlannedItem } from "../types";
import { baseName, formatBytes } from "../utils/format";

export interface LogEntry {
  id: number;
  file_name: string;
  source_path: string;
  destination_path: string;
  disposition: PlanDisposition;
  success: boolean;
  message: string;
}

interface PreviewLogViewProps {
  plan: DryRunPlan | null;
  logs: LogEntry[];
  isRunning: boolean;
  summaryBanner: string | null;
  onInspectItem: (item: PlannedItem) => void;
  onRefreshPlan: () => void;
}

type FilterKind = "all" | "transfer" | "renamed" | "skipped" | "quarantined" | "errors";

export function PreviewLogView({
  plan,
  logs,
  isRunning,
  summaryBanner,
  onInspectItem,
  onRefreshPlan,
}: PreviewLogViewProps) {
  const [subView, setSubView] = useState<"plan" | "logs">("plan");
  const [search, setSearch] = useState("");
  const [filterKind, setFilterKind] = useState<FilterKind>("all");

  const effectiveView = isRunning || (logs.length > 0 && !plan) ? "logs" : subView;

  const filteredPlanItems = useMemo(() => {
    if (!plan) return [];
    const q = search.trim().toLowerCase();
    return plan.items.filter((item) => {
      if (filterKind === "transfer" && item.disposition !== "copy" && item.disposition !== "move" && item.disposition !== "overwrite") {
        return false;
      }
      if (filterKind === "renamed" && item.disposition !== "rename_collision") {
        return false;
      }
      if (
        filterKind === "skipped" &&
        item.disposition !== "skip_duplicate" &&
        item.disposition !== "skip_collision"
      ) {
        return false;
      }
      if (filterKind === "quarantined" && item.disposition !== "quarantine_duplicate") {
        return false;
      }
      if (filterKind === "errors") return false;
      if (!q) return true;
      return (
        item.source_path.toLowerCase().includes(q) ||
        item.destination_path.toLowerCase().includes(q) ||
        item.date_source.toLowerCase().includes(q)
      );
    });
  }, [plan, search, filterKind]);

  const filteredLogs = useMemo(() => {
    const q = search.trim().toLowerCase();
    return logs.filter((entry) => {
      if (filterKind === "errors" && entry.success) return false;
      if (filterKind === "renamed" && entry.disposition !== "rename_collision") return false;
      if (
        filterKind === "skipped" &&
        entry.disposition !== "skip_duplicate" &&
        entry.disposition !== "skip_collision"
      ) {
        return false;
      }
      if (filterKind === "quarantined" && entry.disposition !== "quarantine_duplicate") {
        return false;
      }
      if (
        filterKind === "transfer" &&
        entry.disposition !== "copy" &&
        entry.disposition !== "move" &&
        entry.disposition !== "overwrite"
      ) {
        return false;
      }
      if (!q) return true;
      return (
        entry.file_name.toLowerCase().includes(q) ||
        entry.source_path.toLowerCase().includes(q) ||
        entry.destination_path.toLowerCase().includes(q) ||
        entry.message.toLowerCase().includes(q)
      );
    });
  }, [logs, search, filterKind]);

  const parentRef = useRef<HTMLDivElement>(null);
  const activeCount = effectiveView === "plan" ? filteredPlanItems.length : filteredLogs.length;

  const rowVirtualizer = useVirtualizer({
    count: activeCount,
    getScrollElement: () => parentRef.current,
    estimateSize: () => 56,
    overscan: 12,
  });

  return (
    <div className="flex flex-col h-full max-w-6xl mx-auto space-y-4">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="font-display text-2xl font-bold tracking-tight">
            Preview Blueprint &amp; Activity Log
          </h2>
          <p className="text-sm mt-0.5" style={{ color: "var(--text-muted)" }}>
            Inspect every proposed path, collision rename, or duplicate before executing — click any
            row to peek side-by-side thumbnails.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <div
            className="flex p-1 rounded-xl border text-xs font-semibold"
            style={{
              backgroundColor: "var(--bg-card)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <button
              onClick={() => setSubView("plan")}
              className={`px-3 py-1.5 rounded-lg transition-colors ${
                effectiveView === "plan"
                  ? "bg-emerald-500 text-slate-950"
                  : "text-slate-400 hover:text-slate-200"
              }`}
            >
              Dry Run Plan ({plan?.total_scanned ?? 0})
            </button>
            <button
              onClick={() => setSubView("logs")}
              className={`px-3 py-1.5 rounded-lg transition-colors ${
                effectiveView === "logs"
                  ? "bg-emerald-500 text-slate-950"
                  : "text-slate-400 hover:text-slate-200"
              }`}
            >
              Live Log ({logs.length})
            </button>
          </div>

          <button
            onClick={onRefreshPlan}
            className="px-3.5 py-2 rounded-xl text-xs font-semibold border hover:border-emerald-500/50 transition-colors"
            style={{
              backgroundColor: "var(--bg-card)",
              borderColor: "var(--border-strong)",
            }}
          >
            Refresh Plan
          </button>
        </div>
      </div>

      {summaryBanner && (
        <div className="rounded-xl border border-emerald-500/30 bg-emerald-500/10 px-4 py-2.5 text-xs font-mono text-emerald-300 flex items-center gap-2">
          <CheckCircle2 className="w-4 h-4 shrink-0" />
          <span>{summaryBanner}</span>
        </div>
      )}

      {/* Stat Chips */}
      {plan && (
        <div className="grid grid-cols-2 sm:grid-cols-5 gap-2.5">
          <StatChip label="Total Files" value={String(plan.total_scanned)} sub={formatBytes(plan.total_bytes)} />
          <StatChip label="Copy / Move" value={String(plan.copy_or_move_count)} accent="emerald" />
          <StatChip label="Renamed (_1)" value={String(plan.renamed_count)} accent="amber" />
          <StatChip label="Dups Skipped" value={String(plan.skipped_duplicate_count)} accent="sky" />
          <StatChip
            label="Quarantined / Skip"
            value={String(plan.quarantined_count + plan.skipped_collision_count)}
            accent="slate"
          />
        </div>
      )}

      {/* Search & Filter Toolbar */}
      <div className="flex flex-wrap items-center gap-2.5">
        <div
          className="flex-1 min-w-[220px] flex items-center gap-2 px-3 py-2 rounded-xl border"
          style={{
            backgroundColor: "var(--bg-card)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <Search className="w-4 h-4 text-slate-400" />
          <input
            type="text"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Filter by filename, folder, or EXIF source…"
            className="w-full text-xs bg-transparent outline-none font-mono"
          />
        </div>

        <div className="flex flex-wrap gap-1.5">
          {(
            [
              ["all", "All"],
              ["transfer", "Copy/Move"],
              ["renamed", "Renamed"],
              ["skipped", "Skipped"],
              ["quarantined", "Quarantined"],
              ["errors", "Errors"],
            ] as const
          ).map(([key, label]) => (
            <button
              key={key}
              onClick={() => setFilterKind(key)}
              className={`px-3 py-1.5 rounded-xl text-xs font-medium border transition-colors ${
                filterKind === key
                  ? "border-emerald-500 bg-emerald-500/15 text-emerald-400"
                  : "hover:border-emerald-500/40"
              }`}
              style={
                filterKind !== key
                  ? {
                      backgroundColor: "var(--bg-card)",
                      borderColor: "var(--border-subtle)",
                    }
                  : undefined
              }
            >
              {label}
            </button>
          ))}
        </div>
      </div>

      {/* Virtualized Table */}
      <div
        ref={parentRef}
        className="flex-1 min-h-0 rounded-2xl border overflow-auto"
        style={{
          backgroundColor: "var(--bg-card)",
          borderColor: "var(--border-subtle)",
        }}
      >
        {activeCount === 0 ? (
          <div className="h-full flex flex-col items-center justify-center p-10 text-center space-y-2">
            <Sparkles className="w-7 h-7 text-emerald-400 opacity-70" />
            <div className="text-sm font-semibold">
              {effectiveView === "plan"
                ? "No Dry Run plan computed yet"
                : "No execution log entries match"}
            </div>
            <p className="text-xs max-w-md" style={{ color: "var(--text-muted)" }}>
              Click &ldquo;Inspect Dry Run Plan&rdquo; in the sidebar to scan and preview every
              file mapping without modifying disk.
            </p>
          </div>
        ) : (
          <div
            style={{
              height: `${rowVirtualizer.getTotalSize()}px`,
              width: "100%",
              position: "relative",
            }}
          >
            {rowVirtualizer.getVirtualItems().map((vRow) => {
              if (effectiveView === "plan") {
                const item = filteredPlanItems[vRow.index];
                return (
                  <div
                    key={vRow.key}
                    onClick={() => onInspectItem(item)}
                    style={{
                      position: "absolute",
                      top: 0,
                      left: 0,
                      width: "100%",
                      height: `${vRow.size}px`,
                      transform: `translateY(${vRow.start}px)`,
                      borderColor: "var(--border-subtle)",
                    }}
                    className="px-4 border-b flex items-center justify-between gap-3 cursor-pointer hover:bg-emerald-500/5 transition-colors"
                  >
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-2">
                        <DispositionBadge disposition={item.disposition} />
                        <span className="text-xs font-semibold truncate">
                          {baseName(item.source_path)}
                        </span>
                        <span
                          className="text-[10px] font-mono px-1.5 py-0.5 rounded border"
                          style={{
                            borderColor: "var(--border-subtle)",
                            color: "var(--text-muted)",
                          }}
                        >
                          {item.date_source}
                        </span>
                        <span className="text-[11px] font-mono" style={{ color: "var(--text-muted)" }}>
                          {formatBytes(item.file_size)}
                        </span>
                      </div>
                      <div
                        className="text-[11px] font-mono flex items-center gap-1.5 mt-0.5 truncate"
                        style={{ color: "var(--text-muted)" }}
                      >
                        <span className="truncate">{item.source_path}</span>
                        <ArrowRight className="w-3 h-3 shrink-0 text-emerald-400" />
                        <span className="truncate text-emerald-400/90">{item.destination_path}</span>
                      </div>
                    </div>

                    <button
                      type="button"
                      className="shrink-0 p-1.5 rounded-lg hover:bg-emerald-500/15 text-slate-400 hover:text-emerald-400"
                      title="Inspect thumbnail & metadata"
                    >
                      <Eye className="w-4 h-4" />
                    </button>
                  </div>
                );
              }

              const log = filteredLogs[vRow.index];
              return (
                <div
                  key={vRow.key}
                  style={{
                    position: "absolute",
                    top: 0,
                    left: 0,
                    width: "100%",
                    height: `${vRow.size}px`,
                    transform: `translateY(${vRow.start}px)`,
                    borderColor: "var(--border-subtle)",
                  }}
                  className="px-4 border-b flex items-center justify-between gap-3"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      {log.success ? (
                        <CopyCheck className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
                      ) : (
                        <AlertCircle className="w-3.5 h-3.5 text-rose-400 shrink-0" />
                      )}
                      <DispositionBadge disposition={log.disposition} />
                      <span className="text-xs font-semibold truncate">{log.file_name}</span>
                      <span
                        className="text-[11px] font-mono truncate"
                        style={{
                          color: log.success ? "var(--text-muted)" : "#f87171",
                        }}
                      >
                        {log.message}
                      </span>
                    </div>
                    <div
                      className="text-[11px] font-mono truncate mt-0.5"
                      style={{ color: "var(--text-muted)" }}
                    >
                      {log.destination_path}
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}

function StatChip({
  label,
  value,
  sub,
  accent = "slate",
}: {
  label: string;
  value: string;
  sub?: string;
  accent?: "emerald" | "amber" | "sky" | "slate";
}) {
  const accentColor =
    accent === "emerald"
      ? "text-emerald-400"
      : accent === "amber"
      ? "text-amber-400"
      : accent === "sky"
      ? "text-sky-400"
      : "";
  return (
    <div
      className="rounded-xl border px-3.5 py-2.5"
      style={{
        backgroundColor: "var(--bg-card)",
        borderColor: "var(--border-subtle)",
      }}
    >
      <div className="text-[11px] font-mono uppercase tracking-wider" style={{ color: "var(--text-muted)" }}>
        {label}
      </div>
      <div className={`font-display text-lg font-bold mt-0.5 ${accentColor}`}>{value}</div>
      {sub && (
        <div className="text-[11px] font-mono" style={{ color: "var(--text-muted)" }}>
          {sub}
        </div>
      )}
    </div>
  );
}

function DispositionBadge({ disposition }: { disposition: PlanDisposition }) {
  const styles: Record<PlanDisposition, { label: string; cls: string }> = {
    copy: { label: "COPY", cls: "bg-emerald-500/15 text-emerald-400 border-emerald-500/30" },
    move: { label: "MOVE", cls: "bg-teal-500/15 text-teal-400 border-teal-500/30" },
    rename_collision: {
      label: "RENAMED",
      cls: "bg-amber-500/15 text-amber-400 border-amber-500/30",
    },
    skip_duplicate: {
      label: "DUP SKIP",
      cls: "bg-sky-500/15 text-sky-400 border-sky-500/30",
    },
    quarantine_duplicate: {
      label: "QUARANTINE",
      cls: "bg-purple-500/15 text-purple-400 border-purple-500/30",
    },
    skip_collision: {
      label: "COLLISION SKIP",
      cls: "bg-slate-500/15 text-slate-300 border-slate-500/30",
    },
    overwrite: {
      label: "OVERWRITE",
      cls: "bg-rose-500/15 text-rose-400 border-rose-500/30",
    },
  };
  const { label, cls } = styles[disposition] ?? {
    label: String(disposition),
    cls: "bg-slate-500/15 text-slate-300",
  };
  return (
    <span className={`px-1.5 py-0.5 rounded text-[10px] font-mono font-semibold border ${cls}`}>
      {label}
    </span>
  );
}

export { FileWarning };
