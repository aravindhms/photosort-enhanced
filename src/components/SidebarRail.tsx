import {
  Activity,
  Bookmark,
  FolderCog,
  History,
  Monitor,
  Moon,
  Pause,
  Play,
  SlidersHorizontal,
  Square,
  Sun,
  Trash2,
} from "lucide-react";
import { ActiveTab, SortPreset, ThemeMode } from "../types";
import { formatBytes } from "../utils/format";

interface SidebarRailProps {
  activeTab: ActiveTab;
  onTabChange: (tab: ActiveTab) => void;
  theme: ThemeMode;
  onThemeChange: (theme: ThemeMode) => void;
  presets: SortPreset[];
  onApplyPreset: (preset: SortPreset) => void;
  onDeletePreset: (id: string) => void;
  isBusy: boolean;
  isPaused: boolean;
  dryRun: boolean;
  canStart: boolean;
  progress: {
    current: number;
    total: number;
    bytesDone: number;
    totalBytes: number;
    statusText: string;
    etaText: string;
  };
  onPreviewPlan: () => void;
  onStartSort: () => void;
  onPauseToggle: () => void;
  onCancel: () => void;
  undoableRunsCount: number;
}

export function SidebarRail({
  activeTab,
  onTabChange,
  theme,
  onThemeChange,
  presets,
  onApplyPreset,
  onDeletePreset,
  isBusy,
  isPaused,
  dryRun,
  canStart,
  progress,
  onPreviewPlan,
  onStartSort,
  onPauseToggle,
  onCancel,
  undoableRunsCount,
}: SidebarRailProps) {
  const pct =
    progress.total > 0 ? Math.min(100, Math.round((progress.current / progress.total) * 100)) : 0;

  return (
    <aside
      className="w-[290px] shrink-0 flex flex-col border-r h-screen select-none"
      style={{
        backgroundColor: "var(--bg-rail)",
        borderColor: "var(--border-subtle)",
      }}
    >
      {/* Brand Header */}
      <div className="px-5 pt-5 pb-4 border-b" style={{ borderColor: "var(--border-subtle)" }}>
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-3">
            <div className="w-10 h-10 rounded-xl bg-emerald-500/15 border border-emerald-500/30 flex items-center justify-center shadow-inner">
              <SlidersHorizontal className="w-5 h-5 text-emerald-400" />
            </div>
            <div>
              <h1 className="font-display text-xl font-bold tracking-tight leading-none">
                PhotoSort
              </h1>
              <p className="text-[11px] font-mono uppercase tracking-widest text-emerald-500 mt-1">
                v3 · BLAKE3 Engine
              </p>
            </div>
          </div>

          {/* Theme Switcher */}
          <div
            className="flex items-center rounded-lg p-0.5 border"
            style={{
              backgroundColor: "var(--bg-card)",
              borderColor: "var(--border-subtle)",
            }}
            title="Switch theme"
          >
            {(
              [
                { mode: "dark", icon: Moon, label: "Dark" },
                { mode: "light", icon: Sun, label: "Light" },
                { mode: "system", icon: Monitor, label: "System" },
              ] as const
            ).map(({ mode, icon: Icon, label }) => (
              <button
                key={mode}
                onClick={() => onThemeChange(mode)}
                aria-label={`${label} theme`}
                title={`${label} theme`}
                className={`p-1.5 rounded-md transition-colors ${
                  theme === mode
                    ? "bg-emerald-500/20 text-emerald-400"
                    : "text-slate-400 hover:text-slate-200"
                }`}
              >
                <Icon className="w-3.5 h-3.5" />
              </button>
            ))}
          </div>
        </div>
      </div>

      {/* Navigation */}
      <nav className="p-3 space-y-1">
        {(
          [
            { id: "organizer", label: "Organizer", icon: FolderCog },
            { id: "preview", label: "Preview & Live Log", icon: Activity },
            {
              id: "history",
              label: "History & Undo",
              icon: History,
              badge: undoableRunsCount > 0 ? undoableRunsCount : undefined,
            },
          ] as const
        ).map((item) => {
          const Icon = item.icon;
          const active = activeTab === item.id;
          return (
            <button
              key={item.id}
              onClick={() => onTabChange(item.id)}
              className={`w-full flex items-center justify-between px-3.5 py-2.5 rounded-xl text-sm font-medium transition-all ${
                active
                  ? "bg-emerald-500/15 text-emerald-400 border border-emerald-500/30 shadow-sm"
                  : "hover:bg-slate-500/10 border border-transparent"
              }`}
              style={!active ? { color: "var(--text-secondary)" } : undefined}
            >
              <span className="flex items-center gap-2.5">
                <Icon className="w-4 h-4" />
                {item.label}
              </span>
              {"badge" in item && item.badge !== undefined && (
                <span className="px-2 py-0.5 text-[11px] font-mono rounded-full bg-emerald-500/20 text-emerald-400">
                  {item.badge}
                </span>
              )}
            </button>
          );
        })}
      </nav>

      {/* Saved Presets */}
      <div className="px-4 py-2 flex-1 overflow-y-auto">
        <div className="flex items-center justify-between mb-2">
          <span
            className="text-[11px] font-mono uppercase tracking-wider flex items-center gap-1.5"
            style={{ color: "var(--text-muted)" }}
          >
            <Bookmark className="w-3.5 h-3.5" /> Saved Presets
          </span>
        </div>

        {presets.length === 0 ? (
          <div
            className="rounded-xl border border-dashed p-3 text-xs leading-relaxed"
            style={{
              borderColor: "var(--border-subtle)",
              color: "var(--text-muted)",
            }}
          >
            Save a favorite source/destination & template setup from the Organizer tab.
          </div>
        ) : (
          <div className="space-y-1.5">
            {presets.map((p) => (
              <div
                key={p.id}
                className="group flex items-center justify-between rounded-xl border px-3 py-2 text-xs transition-colors hover:border-emerald-500/40"
                style={{
                  backgroundColor: "var(--bg-card)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <button
                  onClick={() => onApplyPreset(p)}
                  className="text-left flex-1 min-w-0 pr-2"
                  title={p.description || p.name}
                >
                  <div className="font-semibold truncate">{p.name}</div>
                  {p.description && (
                    <div
                      className="text-[11px] truncate"
                      style={{ color: "var(--text-muted)" }}
                    >
                      {p.description}
                    </div>
                  )}
                </button>
                <button
                  onClick={() => onDeletePreset(p.id)}
                  className="opacity-0 group-hover:opacity-100 text-slate-400 hover:text-rose-400 p-1 transition-opacity"
                  title="Delete preset"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Live Execution Action Dock */}
      <div
        className="p-4 border-t space-y-3"
        style={{
          backgroundColor: "var(--bg-card)",
          borderColor: "var(--border-subtle)",
        }}
      >
        {isBusy ? (
          <div className="space-y-2.5">
            <div className="flex items-center justify-between text-xs font-mono">
              <span className="text-emerald-400 font-semibold">
                {isPaused ? "PAUSED" : dryRun ? "SIMULATING" : "SORTING"} · {pct}%
              </span>
              <span style={{ color: "var(--text-muted)" }}>{progress.etaText}</span>
            </div>
            <div className="h-2 rounded-full bg-slate-800/70 overflow-hidden">
              <div
                className="h-full bg-gradient-to-r from-emerald-500 to-teal-400 transition-all duration-150"
                style={{ width: `${pct}%` }}
              />
            </div>
            <div
              className="text-[11px] font-mono truncate"
              style={{ color: "var(--text-secondary)" }}
            >
              {progress.statusText}
            </div>
            {progress.totalBytes > 0 && (
              <div className="text-[11px] font-mono" style={{ color: "var(--text-muted)" }}>
                {progress.current}/{progress.total} files · {formatBytes(progress.bytesDone)} /{" "}
                {formatBytes(progress.totalBytes)}
              </div>
            )}
            <div className="grid grid-cols-2 gap-2 pt-1">
              <button
                onClick={onPauseToggle}
                className="flex items-center justify-center gap-1.5 py-2 rounded-xl text-xs font-semibold border border-amber-500/40 bg-amber-500/10 text-amber-400 hover:bg-amber-500/20"
              >
                {isPaused ? <Play className="w-3.5 h-3.5" /> : <Pause className="w-3.5 h-3.5" />}
                {isPaused ? "Resume" : "Pause"}
              </button>
              <button
                onClick={onCancel}
                className="flex items-center justify-center gap-1.5 py-2 rounded-xl text-xs font-semibold border border-rose-500/40 bg-rose-500/10 text-rose-400 hover:bg-rose-500/20"
              >
                <Square className="w-3.5 h-3.5" />
                Cancel
              </button>
            </div>
          </div>
        ) : (
          <div className="space-y-2">
            <button
              onClick={onPreviewPlan}
              disabled={!canStart}
              className="w-full py-2.5 rounded-xl text-xs font-semibold border transition-all disabled:opacity-40 hover:border-emerald-500/50"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: "var(--border-strong)",
              }}
            >
              Inspect Dry Run Plan
            </button>
            <button
              onClick={onStartSort}
              disabled={!canStart}
              className="w-full py-3 rounded-xl text-sm font-bold text-slate-950 bg-gradient-to-r from-emerald-400 to-teal-400 hover:from-emerald-300 hover:to-teal-300 shadow-lg shadow-emerald-500/20 transition-all disabled:opacity-40"
            >
              {dryRun ? "Run Simulation" : "Start Sorting"}
            </button>
          </div>
        )}
      </div>
    </aside>
  );
}
