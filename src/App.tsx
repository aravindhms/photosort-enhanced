import { Channel, invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { HistoryView } from "./components/HistoryView";
import { OrganizerView } from "./components/OrganizerView";
import { LogEntry, PreviewLogView } from "./components/PreviewLogView";
import { SidebarRail } from "./components/SidebarRail";
import { ThumbnailPeekModal } from "./components/ThumbnailPeekModal";
import {
  ActiveTab,
  DefaultsPayload,
  DryRunPlan,
  PlannedItem,
  RunSummary,
  SortConfig,
  SortPreset,
  SortProgressEvent,
  ThemeMode,
  UndoProgressEvent,
  UndoResult,
} from "./types";
import { formatDuration } from "./utils/format";

const INITIAL_CONFIG: SortConfig = {
  source_dir: "",
  destination_dir: "",
  process_mode: "copy",
  folder_structure: { type: "YM" },
  filename_template: null,
  custom_prefix: "",
  dry_run: false,
  date_fallback: "exif_then_mtime_then_unknown",
  collision_policy: "auto_rename",
  duplicate_policy: "skip",
  filters: {
    enabled_extensions: [],
    min_size_bytes: null,
    max_size_bytes: null,
    exclude_dirs: [".git", "@eaDir", "$RECYCLE.BIN", "System Volume Information", "__MACOSX", "_Duplicates"],
    skip_hidden: true,
    skip_symlinks: true,
  },
  worker_threads: null,
};

export function App() {
  const [activeTab, setActiveTab] = useState<ActiveTab>("organizer");
  const [theme, setTheme] = useState<ThemeMode>(
    () => (localStorage.getItem("photosort_theme") as ThemeMode) || "dark"
  );

  const [config, setConfig] = useState<SortConfig>(INITIAL_CONFIG);
  const [allExtensions, setAllExtensions] = useState<string[]>([]);
  const [historyDbPath, setHistoryDbPath] = useState("");
  const [pathError, setPathError] = useState<string | null>(null);
  const [dropTarget, setDropTarget] = useState<"source" | "dest" | null>(null);

  const [presets, setPresets] = useState<SortPreset[]>([]);
  const [runs, setRuns] = useState<RunSummary[]>([]);
  const [plan, setPlan] = useState<DryRunPlan | null>(null);
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [summaryBanner, setSummaryBanner] = useState<string | null>(null);
  const [peekItem, setPeekItem] = useState<PlannedItem | null>(null);

  const [isBusy, setIsBusy] = useState(false);
  const [isPaused, setIsPaused] = useState(false);
  const [progress, setProgress] = useState({
    current: 0,
    total: 0,
    bytesDone: 0,
    totalBytes: 0,
    statusText: "",
    etaText: "",
  });

  const startedAtRef = useRef<number>(0);

  // Theme application
  useEffect(() => {
    localStorage.setItem("photosort_theme", theme);
    const root = document.documentElement;
    const apply = (dark: boolean) => {
      root.classList.toggle("dark", dark);
    };
    if (theme === "system") {
      const mq = window.matchMedia("(prefers-color-scheme: dark)");
      apply(mq.matches);
      const handler = (e: MediaQueryListEvent) => apply(e.matches);
      mq.addEventListener("change", handler);
      return () => mq.removeEventListener("change", handler);
    }
    apply(theme === "dark");
  }, [theme]);

  const refreshMetadataLists = useCallback(async () => {
    try {
      const [presetList, runList] = await Promise.all([
        invoke<SortPreset[]>("list_presets"),
        invoke<RunSummary[]>("list_history", { limit: 50 }),
      ]);
      setPresets(presetList);
      setRuns(runList);
    } catch {
      // ignore initial web-only dev mode errors
    }
  }, []);

  useEffect(() => {
    invoke<DefaultsPayload>("get_defaults")
      .then((d) => {
        setAllExtensions(d.extensions);
        setHistoryDbPath(d.history_db_path);
        setConfig((prev) => ({
          ...prev,
          filters: {
            ...prev.filters,
            enabled_extensions:
              prev.filters.enabled_extensions.length > 0
                ? prev.filters.enabled_extensions
                : d.extensions,
            exclude_dirs: d.excluded_dirs,
          },
        }));
      })
      .catch(() => {});
    refreshMetadataLists();
  }, [refreshMetadataLists]);

  // Live path safety validation
  useEffect(() => {
    if (!config.source_dir.trim() || !config.destination_dir.trim()) {
      setPathError(null);
      return;
    }
    const timer = setTimeout(() => {
      invoke("validate_paths_cmd", {
        source: config.source_dir,
        destination: config.destination_dir,
      })
        .then(() => setPathError(null))
        .catch((err) => setPathError(String(err)));
    }, 220);
    return () => clearTimeout(timer);
  }, [config.source_dir, config.destination_dir]);

  // Tauri native drag-and-drop onto Source / Destination dropzones
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "over") {
          const { x, y } = event.payload.position;
          const el = document.elementFromPoint(x, y);
          const zone = el?.closest("[data-drop-zone]")?.getAttribute("data-drop-zone");
          setDropTarget(zone === "source" || zone === "dest" ? zone : null);
        } else if (event.payload.type === "leave") {
          setDropTarget(null);
        } else if (event.payload.type === "drop") {
          const paths = event.payload.paths;
          const { x, y } = event.payload.position;
          const el = document.elementFromPoint(x, y);
          const zone = el?.closest("[data-drop-zone]")?.getAttribute("data-drop-zone");
          setDropTarget(null);
          if (paths.length > 0) {
            if (zone === "dest") {
              setConfig((p) => ({ ...p, destination_dir: paths[0] }));
            } else {
              setConfig((p) => ({ ...p, source_dir: paths[0] }));
            }
          }
        }
      })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});
    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const browseFolder = async (target: "source" | "dest") => {
    const selected = await open({
      directory: true,
      multiple: false,
      title: target === "source" ? "Select Source Media Folder" : "Select Destination Archive Folder",
    });
    if (typeof selected === "string" && selected) {
      setConfig((prev) =>
        target === "source"
          ? { ...prev, source_dir: selected }
          : { ...prev, destination_dir: selected }
      );
    }
  };

  const handlePreviewPlan = async () => {
    setIsBusy(true);
    setIsPaused(false);
    setSummaryBanner(null);
    setProgress({
      current: 0,
      total: 0,
      bytesDone: 0,
      totalBytes: 0,
      statusText: "Scanning folders & reading EXIF/video metadata…",
      etaText: "",
    });
    try {
      const computed = await invoke<DryRunPlan>("preview_dry_run", { config });
      setPlan(computed);
      setActiveTab("preview");
      setSummaryBanner(
        `Dry Run Plan ready: ${computed.total_scanned} files scanned (${computed.copy_or_move_count} transfers, ${computed.renamed_count} renames, ${computed.skipped_duplicate_count} exact duplicates skipped).`
      );
    } catch (err) {
      setSummaryBanner(`Preview failed: ${String(err)}`);
    } finally {
      setIsBusy(false);
    }
  };

  const handleStartSort = async () => {
    setIsBusy(true);
    setIsPaused(false);
    setLogs([]);
    setSummaryBanner(null);
    setActiveTab("preview");
    startedAtRef.current = performance.now();
    setProgress({
      current: 0,
      total: 0,
      bytesDone: 0,
      totalBytes: 0,
      statusText: "Initializing scan…",
      etaText: "",
    });

    const channel = new Channel<SortProgressEvent>();
    let logSeq = 0;

    channel.onmessage = (ev) => {
      if (ev.event === "scanning") {
        setProgress((p) => ({
          ...p,
          statusText: `Scanning… ${ev.discovered} files discovered`,
        }));
      } else if (ev.event === "plan_computed") {
        setProgress((p) => ({
          ...p,
          total: ev.total,
          totalBytes: ev.total_bytes,
          statusText: `Plan computed for ${ev.total} files`,
        }));
      } else if (ev.event === "item_processed") {
        const elapsedMs = performance.now() - startedAtRef.current;
        const rate = ev.current > 0 ? elapsedMs / ev.current : 0;
        const remainingMs = Math.max(0, Math.round((ev.total - ev.current) * rate));
        setProgress({
          current: ev.current,
          total: ev.total,
          bytesDone: ev.bytes_done,
          totalBytes: ev.total_bytes,
          statusText: ev.file_name,
          etaText: ev.current < ev.total ? `ETA ${formatDuration(remainingMs)}` : "Finishing",
        });
        logSeq += 1;
        setLogs((prev) => [
          {
            id: logSeq,
            file_name: ev.file_name,
            source_path: ev.source_path,
            destination_path: ev.destination_path,
            disposition: ev.disposition,
            success: ev.success,
            message: ev.message,
          },
          ...prev,
        ]);
      } else if (ev.event === "completed") {
        setSummaryBanner(
          `${config.dry_run ? "[SIMULATION] " : ""}${ev.status.toUpperCase()} — Processed ${ev.processed}/${ev.total}, Renamed ${ev.renamed}, Skipped ${ev.skipped}, Errors ${ev.errors} in ${formatDuration(ev.duration_ms)}`
        );
      }
    };

    try {
      await invoke("start_sort", { config, onEvent: channel });
      await refreshMetadataLists();
    } catch (err) {
      setSummaryBanner(`Sort error: ${String(err)}`);
    } finally {
      setIsBusy(false);
      setIsPaused(false);
    }
  };

  const handlePauseToggle = async () => {
    if (isPaused) {
      await invoke("resume_sort");
      setIsPaused(false);
    } else {
      await invoke("pause_sort");
      setIsPaused(true);
    }
  };

  const handleCancel = async () => {
    await invoke("cancel_sort");
  };

  const handleUndoRun = async (runId: string) => {
    setIsBusy(true);
    setSummaryBanner(null);
    const channel = new Channel<UndoProgressEvent>();
    channel.onmessage = (ev) => {
      setProgress({
        current: ev.current,
        total: ev.total,
        bytesDone: 0,
        totalBytes: 0,
        statusText: `Undoing ${ev.file_name}`,
        etaText: "",
      });
    };

    try {
      const res = await invoke<UndoResult>("undo_run_cmd", {
        runId,
        onProgress: channel,
      });
      setSummaryBanner(
        `Undo complete: restored ${res.restored}/${res.total} files, removed ${res.removed_dirs} empty folders (${res.errors} errors).`
      );
      await refreshMetadataLists();
    } catch (err) {
      setSummaryBanner(`Undo failed: ${String(err)}`);
    } finally {
      setIsBusy(false);
    }
  };

  const handleDeleteRun = async (runId: string) => {
    await invoke("delete_run_cmd", { runId });
    await refreshMetadataLists();
  };

  const handleSavePreset = async (name: string, description: string) => {
    await invoke("save_preset", { name, description, config });
    await refreshMetadataLists();
  };

  const handleDeletePreset = async (id: string) => {
    await invoke("delete_preset", { id });
    await refreshMetadataLists();
  };

  const undoableRunsCount = useMemo(
    () => runs.filter((r) => r.undoable_count > 0).length,
    [runs]
  );

  const canStart =
    Boolean(config.source_dir.trim()) &&
    Boolean(config.destination_dir.trim()) &&
    !pathError;

  return (
    <div className="flex h-screen w-screen overflow-hidden darkroom-grid">
      <SidebarRail
        activeTab={activeTab}
        onTabChange={setActiveTab}
        theme={theme}
        onThemeChange={setTheme}
        presets={presets}
        onApplyPreset={(preset) => {
          setConfig(preset.config);
          setActiveTab("organizer");
        }}
        onDeletePreset={handleDeletePreset}
        isBusy={isBusy}
        isPaused={isPaused}
        dryRun={config.dry_run}
        canStart={canStart}
        progress={progress}
        onPreviewPlan={handlePreviewPlan}
        onStartSort={handleStartSort}
        onPauseToggle={handlePauseToggle}
        onCancel={handleCancel}
        undoableRunsCount={undoableRunsCount}
      />

      <main className="flex-1 min-w-0 h-screen overflow-y-auto p-6">
        {activeTab === "organizer" && (
          <OrganizerView
            config={config}
            allExtensions={allExtensions}
            pathError={pathError}
            dropTarget={dropTarget}
            onChange={setConfig}
            onBrowseSource={() => browseFolder("source")}
            onBrowseDest={() => browseFolder("dest")}
            onSavePreset={handleSavePreset}
          />
        )}

        {activeTab === "preview" && (
          <PreviewLogView
            plan={plan}
            logs={logs}
            isRunning={isBusy}
            summaryBanner={summaryBanner}
            onInspectItem={setPeekItem}
            onRefreshPlan={handlePreviewPlan}
          />
        )}

        {activeTab === "history" && (
          <HistoryView
            runs={runs}
            historyDbPath={historyDbPath}
            isBusy={isBusy}
            onRefresh={refreshMetadataLists}
            onUndoRun={handleUndoRun}
            onDeleteRun={handleDeleteRun}
          />
        )}
      </main>

      <ThumbnailPeekModal item={peekItem} onClose={() => setPeekItem(null)} />
    </div>
  );
}

export default App;
