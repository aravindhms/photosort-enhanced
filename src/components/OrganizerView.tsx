import {
  AlertTriangle,
  CheckCircle2,
  Copy,
  Filter,
  FolderInput,
  FolderOutput,
  FolderTree,
  Plus,
  ShieldAlert,
  Sparkles,
  Truck,
} from "lucide-react";
import { useState } from "react";
import {
  CollisionPolicy,
  DateFallbackPolicy,
  DuplicatePolicy,
  FolderStructure,
  SortConfig,
} from "../types";

interface OrganizerViewProps {
  config: SortConfig;
  allExtensions: string[];
  pathError: string | null;
  dropTarget: "source" | "dest" | null;
  onChange: (updater: (prev: SortConfig) => SortConfig) => void;
  onBrowseSource: () => void;
  onBrowseDest: () => void;
  onSavePreset: (name: string, description: string) => Promise<void>;
}

const STRUCTURE_PRESETS: Array<{
  key: FolderStructure["type"];
  label: string;
  example: string;
  build: () => FolderStructure;
}> = [
  { key: "Y", label: "Year Only", example: "2024/", build: () => ({ type: "Y" }) },
  { key: "YM", label: "Year / Month", example: "2024/03/", build: () => ({ type: "YM" }) },
  {
    key: "YMD",
    label: "Year / Month / Day",
    example: "2024/03/15/",
    build: () => ({ type: "YMD" }),
  },
  {
    key: "YMN",
    label: "Year / Month Name",
    example: "2024/March/",
    build: () => ({ type: "YMN" }),
  },
  { key: "EXT", label: "By Extension", example: "JPG/", build: () => ({ type: "EXT" }) },
  {
    key: "YEXT",
    label: "Year / Extension",
    example: "2024/JPG/",
    build: () => ({ type: "YEXT" }),
  },
  { key: "FLAT", label: "Flat Directory", example: "(no subfolders)", build: () => ({ type: "FLAT" }) },
];

const TEMPLATE_TOKENS = [
  "{YYYY}",
  "{MM}",
  "{MonthName}",
  "{DD}",
  "{Date}",
  "{Ext}",
  "{Camera}",
  "{Original}",
  "{Prefix}",
];

export function OrganizerView({
  config,
  allExtensions,
  pathError,
  dropTarget,
  onChange,
  onBrowseSource,
  onBrowseDest,
  onSavePreset,
}: OrganizerViewProps) {
  const [presetName, setPresetName] = useState("");
  const [presetDesc, setPresetDesc] = useState("");
  const [showPresetForm, setShowPresetForm] = useState(false);
  const [customExtInput, setCustomExtInput] = useState("");

  const isCustomTemplate = config.folder_structure.type === "CUSTOM";
  const customTemplateValue =
    config.folder_structure.type === "CUSTOM"
      ? config.folder_structure.value
      : "{YYYY}/{MM}-{MonthName}/{Camera}";

  const toggleExtension = (ext: string) => {
    onChange((prev) => {
      const exists = prev.filters.enabled_extensions.includes(ext);
      const next = exists
        ? prev.filters.enabled_extensions.filter((e) => e !== ext)
        : [...prev.filters.enabled_extensions, ext];
      return { ...prev, filters: { ...prev.filters, enabled_extensions: next } };
    });
  };

  const addCustomExtension = () => {
    const clean = customExtInput.trim().replace(/^\./, "").toLowerCase();
    if (!clean) return;
    onChange((prev) => {
      if (prev.filters.enabled_extensions.includes(clean)) return prev;
      return {
        ...prev,
        filters: {
          ...prev.filters,
          enabled_extensions: [...prev.filters.enabled_extensions, clean],
        },
      };
    });
    setCustomExtInput("");
  };

  const handleSavePresetSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!presetName.trim()) return;
    await onSavePreset(presetName, presetDesc);
    setPresetName("");
    setPresetDesc("");
    setShowPresetForm(false);
  };

  const mergedExtensions = Array.from(
    new Set([...allExtensions, ...config.filters.enabled_extensions])
  ).sort();

  return (
    <div className="space-y-5 max-w-5xl mx-auto pb-10">
      {/* Header Row */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="font-display text-2xl font-bold tracking-tight">
            Media Pipeline Configuration
          </h2>
          <p className="text-sm mt-0.5" style={{ color: "var(--text-muted)" }}>
            Drag folders onto Source or Destination, pick a layout or custom template, and preview
            before touching disk.
          </p>
        </div>

        <button
          onClick={() => setShowPresetForm((v) => !v)}
          className="flex items-center gap-1.5 px-3.5 py-2 rounded-xl text-xs font-semibold border hover:border-emerald-500/50 transition-colors"
          style={{
            backgroundColor: "var(--bg-card)",
            borderColor: "var(--border-strong)",
          }}
        >
          <Plus className="w-3.5 h-3.5 text-emerald-400" />
          Save as Preset
        </button>
      </div>

      {showPresetForm && (
        <form
          onSubmit={handleSavePresetSubmit}
          className="rounded-2xl border p-4 grid grid-cols-1 md:grid-cols-3 gap-3 items-end"
          style={{
            backgroundColor: "var(--bg-card)",
            borderColor: "var(--border-strong)",
          }}
        >
          <div>
            <label className="text-xs font-medium block mb-1">Preset Name</label>
            <input
              type="text"
              value={presetName}
              onChange={(e) => setPresetName(e.target.value)}
              placeholder="e.g. Camera SD → NAS Archive"
              className="w-full px-3 py-2 rounded-xl border text-sm bg-transparent outline-none focus:border-emerald-500"
              style={{ borderColor: "var(--border-subtle)" }}
              required
            />
          </div>
          <div>
            <label className="text-xs font-medium block mb-1">Description (optional)</label>
            <input
              type="text"
              value={presetDesc}
              onChange={(e) => setPresetDesc(e.target.value)}
              placeholder="Year/MonthName + BLAKE3 Safe Move"
              className="w-full px-3 py-2 rounded-xl border text-sm bg-transparent outline-none focus:border-emerald-500"
              style={{ borderColor: "var(--border-subtle)" }}
            />
          </div>
          <div className="flex gap-2">
            <button
              type="submit"
              className="flex-1 py-2 rounded-xl text-xs font-bold bg-emerald-500 text-slate-950 hover:bg-emerald-400"
            >
              Save Preset
            </button>
            <button
              type="button"
              onClick={() => setShowPresetForm(false)}
              className="px-3 py-2 rounded-xl text-xs border"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              Cancel
            </button>
          </div>
        </form>
      )}

      {/* Card 1: Locations + Drag & Drop */}
      <section
        className="rounded-2xl border p-5 space-y-4"
        style={{
          backgroundColor: "var(--bg-card)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <div className="flex items-center justify-between">
          <h3 className="text-sm font-semibold uppercase tracking-wider font-mono text-emerald-400 flex items-center gap-2">
            <FolderInput className="w-4 h-4" /> Locations
          </h3>
          <span className="text-xs font-mono" style={{ color: "var(--text-muted)" }}>
            Drag & Drop Supported
          </span>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          {/* Source */}
          <div
            data-drop-zone="source"
            className={`rounded-xl border p-3.5 transition-all ${
              dropTarget === "source"
                ? "border-emerald-400 bg-emerald-500/10 ring-2 ring-emerald-500/30"
                : ""
            }`}
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: dropTarget === "source" ? undefined : "var(--border-subtle)",
            }}
          >
            <div className="flex items-center justify-between mb-2">
              <span className="text-xs font-semibold flex items-center gap-1.5">
                <FolderInput className="w-3.5 h-3.5 text-emerald-400" /> Source Folder
              </span>
              <button
                onClick={onBrowseSource}
                className="text-xs font-semibold text-emerald-400 hover:text-emerald-300"
              >
                Browse…
              </button>
            </div>
            <input
              type="text"
              value={config.source_dir}
              onChange={(e) =>
                onChange((prev) => ({ ...prev, source_dir: e.target.value }))
              }
              placeholder="Drop messy photos folder or paste path…"
              className="w-full px-3 py-2 rounded-lg border text-xs font-mono bg-transparent outline-none focus:border-emerald-500"
              style={{ borderColor: "var(--border-subtle)" }}
            />
          </div>

          {/* Destination */}
          <div
            data-drop-zone="dest"
            className={`rounded-xl border p-3.5 transition-all ${
              dropTarget === "dest"
                ? "border-emerald-400 bg-emerald-500/10 ring-2 ring-emerald-500/30"
                : ""
            }`}
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: dropTarget === "dest" ? undefined : "var(--border-subtle)",
            }}
          >
            <div className="flex items-center justify-between mb-2">
              <span className="text-xs font-semibold flex items-center gap-1.5">
                <FolderOutput className="w-3.5 h-3.5 text-teal-400" /> Destination Root
              </span>
              <button
                onClick={onBrowseDest}
                className="text-xs font-semibold text-emerald-400 hover:text-emerald-300"
              >
                Browse…
              </button>
            </div>
            <input
              type="text"
              value={config.destination_dir}
              onChange={(e) =>
                onChange((prev) => ({ ...prev, destination_dir: e.target.value }))
              }
              placeholder="Drop destination archive folder or paste path…"
              className="w-full px-3 py-2 rounded-lg border text-xs font-mono bg-transparent outline-none focus:border-emerald-500"
              style={{ borderColor: "var(--border-subtle)" }}
            />
          </div>
        </div>

        {pathError && (
          <div className="flex items-center gap-2 text-xs text-rose-400 bg-rose-500/10 border border-rose-500/30 rounded-xl px-3.5 py-2.5">
            <AlertTriangle className="w-4 h-4 shrink-0" />
            <span>{pathError}</span>
          </div>
        )}
      </section>

      {/* Card 2: Folder Layout & Transfer Mode */}
      <section
        className="rounded-2xl border p-5 space-y-5"
        style={{
          backgroundColor: "var(--bg-card)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <h3 className="text-sm font-semibold uppercase tracking-wider font-mono text-emerald-400 flex items-center gap-2">
          <FolderTree className="w-4 h-4" /> Structure & Transfer Mode
        </h3>

        <div className="grid grid-cols-2 sm:grid-cols-4 gap-2.5">
          {STRUCTURE_PRESETS.map((preset) => {
            const active = config.folder_structure.type === preset.key;
            return (
              <button
                key={preset.key}
                onClick={() =>
                  onChange((prev) => ({ ...prev, folder_structure: preset.build() }))
                }
                className={`text-left rounded-xl border p-3 transition-all ${
                  active
                    ? "border-emerald-500 bg-emerald-500/15 shadow-sm"
                    : "hover:border-emerald-500/40"
                }`}
                style={!active ? { borderColor: "var(--border-subtle)" } : undefined}
              >
                <div className="text-xs font-semibold">{preset.label}</div>
                <div
                  className="text-[11px] font-mono mt-1 truncate"
                  style={{ color: active ? "var(--accent-bright)" : "var(--text-muted)" }}
                >
                  {preset.example}
                </div>
              </button>
            );
          })}

          <button
            onClick={() =>
              onChange((prev) => ({
                ...prev,
                folder_structure: { type: "CUSTOM", value: customTemplateValue },
              }))
            }
            className={`text-left rounded-xl border p-3 transition-all ${
              isCustomTemplate
                ? "border-emerald-500 bg-emerald-500/15 shadow-sm"
                : "hover:border-emerald-500/40"
            }`}
            style={!isCustomTemplate ? { borderColor: "var(--border-subtle)" } : undefined}
          >
            <div className="text-xs font-semibold flex items-center gap-1">
              <Sparkles className="w-3.5 h-3.5 text-emerald-400" /> Custom Template
            </div>
            <div
              className="text-[11px] font-mono mt-1 truncate"
              style={{
                color: isCustomTemplate ? "var(--accent-bright)" : "var(--text-muted)",
              }}
            >
              {"{YYYY}/{Camera}"}
            </div>
          </button>
        </div>

        {isCustomTemplate && (
          <div
            className="rounded-xl border p-4 space-y-2.5"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <label className="text-xs font-semibold block">Custom Folder Path Template</label>
            <input
              type="text"
              value={customTemplateValue}
              onChange={(e) =>
                onChange((prev) => ({
                  ...prev,
                  folder_structure: { type: "CUSTOM", value: e.target.value },
                }))
              }
              className="w-full px-3 py-2 rounded-lg border text-xs font-mono bg-transparent outline-none focus:border-emerald-500"
              style={{ borderColor: "var(--border-strong)" }}
            />
            <div className="flex flex-wrap gap-1.5">
              {TEMPLATE_TOKENS.map((tok) => (
                <button
                  key={tok}
                  type="button"
                  onClick={() =>
                    onChange((prev) => ({
                      ...prev,
                      folder_structure: {
                        type: "CUSTOM",
                        value: `${customTemplateValue}/${tok}`.replace(/\/+/g, "/"),
                      },
                    }))
                  }
                  className="px-2 py-0.5 rounded-md text-[11px] font-mono border hover:border-emerald-400 hover:text-emerald-400 transition-colors"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  {tok}
                </button>
              ))}
            </div>
          </div>
        )}

        {/* Mode + Prefix + Filename Template + Dry Run */}
        <div className="grid grid-cols-1 md:grid-cols-3 gap-4 pt-1">
          <div>
            <label className="text-xs font-semibold block mb-2">Process Mode</label>
            <div
              className="grid grid-cols-2 p-1 rounded-xl border"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: "var(--border-subtle)",
              }}
            >
              <button
                onClick={() => onChange((p) => ({ ...p, process_mode: "copy" }))}
                className={`flex items-center justify-center gap-1.5 py-2 rounded-lg text-xs font-semibold transition-all ${
                  config.process_mode === "copy"
                    ? "bg-emerald-500 text-slate-950"
                    : "text-slate-400"
                }`}
              >
                <Copy className="w-3.5 h-3.5" /> Copy
              </button>
              <button
                onClick={() => onChange((p) => ({ ...p, process_mode: "move" }))}
                className={`flex items-center justify-center gap-1.5 py-2 rounded-lg text-xs font-semibold transition-all ${
                  config.process_mode === "move"
                    ? "bg-emerald-500 text-slate-950"
                    : "text-slate-400"
                }`}
              >
                <Truck className="w-3.5 h-3.5" /> Safe Move
              </button>
            </div>
            <p className="text-[11px] mt-1.5" style={{ color: "var(--text-muted)" }}>
              Safe Move verifies BLAKE3 hashes before removing source files.
            </p>
          </div>

          <div>
            <label className="text-xs font-semibold block mb-2">Custom Naming Prefix</label>
            <input
              type="text"
              value={config.custom_prefix}
              onChange={(e) =>
                onChange((prev) => ({ ...prev, custom_prefix: e.target.value }))
              }
              placeholder="e.g. Vacation (optional)"
              className="w-full px-3 py-2.5 rounded-xl border text-xs font-mono bg-transparent outline-none focus:border-emerald-500"
              style={{ borderColor: "var(--border-subtle)" }}
            />
            <p className="text-[11px] mt-1.5" style={{ color: "var(--text-muted)" }}>
              Preserved on collision renames (e.g. Prefix_IMG_1.jpg).
            </p>
          </div>

          <div>
            <label className="text-xs font-semibold block mb-2">
              Custom Filename Template (Optional)
            </label>
            <input
              type="text"
              value={config.filename_template ?? ""}
              onChange={(e) =>
                onChange((prev) => ({
                  ...prev,
                  filename_template: e.target.value ? e.target.value : null,
                }))
              }
              placeholder="{Date}_{Original}"
              className="w-full px-3 py-2.5 rounded-xl border text-xs font-mono bg-transparent outline-none focus:border-emerald-500"
              style={{ borderColor: "var(--border-subtle)" }}
            />
            <label className="flex items-center gap-2 mt-2 cursor-pointer text-xs font-medium">
              <input
                type="checkbox"
                checked={config.dry_run}
                onChange={(e) =>
                  onChange((prev) => ({ ...prev, dry_run: e.target.checked }))
                }
                className="accent-emerald-500 w-4 h-4 rounded"
              />
              Dry Run (Simulation Mode — don&apos;t modify disk)
            </label>
          </div>
        </div>
      </section>

      {/* Card 3: Edge-Case Policies */}
      <section
        className="rounded-2xl border p-5 space-y-4"
        style={{
          backgroundColor: "var(--bg-card)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <h3 className="text-sm font-semibold uppercase tracking-wider font-mono text-emerald-400 flex items-center gap-2">
          <ShieldAlert className="w-4 h-4" /> Handling Missing Dates &amp; Duplicates
        </h3>

        <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
          <div>
            <label className="text-xs font-semibold block mb-1.5">
              When Photo Date Is Missing
            </label>
            <select
              value={config.date_fallback}
              onChange={(e) =>
                onChange((p) => ({
                  ...p,
                  date_fallback: e.target.value as DateFallbackPolicy,
                }))
              }
              className="w-full px-3 py-2 rounded-xl border text-xs outline-none focus:border-emerald-500"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: "var(--border-subtle)",
                color: "var(--text-primary)",
              }}
            >
              <option value="exif_then_mtime_then_unknown">
                Use file date, else &ldquo;Unknown Date&rdquo; folder (Recommended)
              </option>
              <option value="exif_then_mtime_then_now">
                Use file date, else today&apos;s date
              </option>
              <option value="exif_only_else_unsorted">
                Camera/video date only — keep others in &ldquo;Unsorted&rdquo;
              </option>
            </select>
          </div>

          <div>
            <label className="text-xs font-semibold block mb-1.5">
              When Different Photos Share a Name
            </label>
            <select
              value={config.collision_policy}
              onChange={(e) =>
                onChange((p) => ({
                  ...p,
                  collision_policy: e.target.value as CollisionPolicy,
                }))
              }
              className="w-full px-3 py-2 rounded-xl border text-xs outline-none focus:border-emerald-500"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: "var(--border-subtle)",
                color: "var(--text-primary)",
              }}
            >
              <option value="auto_rename">Keep both with numbering (_1, _2) (Recommended)</option>
              <option value="skip">Skip the incoming file</option>
              <option value="overwrite">Replace the existing file</option>
            </select>
          </div>

          <div>
            <label className="text-xs font-semibold block mb-1.5">
              When Identical Copies Are Found
            </label>
            <select
              value={config.duplicate_policy}
              onChange={(e) =>
                onChange((p) => ({
                  ...p,
                  duplicate_policy: e.target.value as DuplicatePolicy,
                }))
              }
              className="w-full px-3 py-2 rounded-xl border text-xs outline-none focus:border-emerald-500"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: "var(--border-subtle)",
                color: "var(--text-primary)",
              }}
            >
              <option value="skip">Skip exact duplicates (Recommended)</option>
              <option value="quarantine">Move/Copy to a &ldquo;_Duplicates&rdquo; folder</option>
            </select>
          </div>
        </div>
      </section>

      {/* Card 4: Filters */}
      <section
        className="rounded-2xl border p-5 space-y-4"
        style={{
          backgroundColor: "var(--bg-card)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h3 className="text-sm font-semibold uppercase tracking-wider font-mono text-emerald-400 flex items-center gap-2">
            <Filter className="w-4 h-4" /> File &amp; Directory Filters
          </h3>
          <div className="flex gap-2">
            <button
              type="button"
              onClick={() =>
                onChange((p) => ({
                  ...p,
                  filters: { ...p.filters, enabled_extensions: [...allExtensions] },
                }))
              }
              className="text-xs text-emerald-400 hover:underline"
            >
              Select All
            </button>
            <span className="text-xs" style={{ color: "var(--text-muted)" }}>
              ·
            </span>
            <button
              type="button"
              onClick={() =>
                onChange((p) => ({
                  ...p,
                  filters: { ...p.filters, enabled_extensions: [] },
                }))
              }
              className="text-xs text-slate-400 hover:underline"
            >
              Clear
            </button>
          </div>
        </div>

        <div className="flex flex-wrap gap-1.5">
          {mergedExtensions.map((ext) => {
            const active = config.filters.enabled_extensions.includes(ext);
            return (
              <button
                key={ext}
                type="button"
                onClick={() => toggleExtension(ext)}
                className={`px-2.5 py-1 rounded-lg text-[11px] font-mono uppercase border transition-all flex items-center gap-1 ${
                  active
                    ? "border-emerald-500/50 bg-emerald-500/15 text-emerald-400"
                    : "opacity-55 hover:opacity-90"
                }`}
                style={!active ? { borderColor: "var(--border-subtle)" } : undefined}
              >
                {active && <CheckCircle2 className="w-3 h-3" />}
                .{ext}
              </button>
            );
          })}
        </div>

        <div className="grid grid-cols-1 md:grid-cols-3 gap-4 pt-1">
          <div className="flex gap-2">
            <input
              type="text"
              value={customExtInput}
              onChange={(e) => setCustomExtInput(e.target.value)}
              placeholder="Add ext (e.g. m4v)"
              className="flex-1 px-3 py-2 rounded-xl border text-xs font-mono bg-transparent outline-none focus:border-emerald-500"
              style={{ borderColor: "var(--border-subtle)" }}
            />
            <button
              type="button"
              onClick={addCustomExtension}
              className="px-3 py-2 rounded-xl text-xs font-semibold border hover:border-emerald-500/50"
              style={{ borderColor: "var(--border-strong)" }}
            >
              Add
            </button>
          </div>

          <div className="flex items-center gap-2">
            <input
              type="number"
              min={0}
              value={config.filters.min_size_bytes ? Math.round(config.filters.min_size_bytes / 1024) : ""}
              onChange={(e) =>
                onChange((p) => ({
                  ...p,
                  filters: {
                    ...p.filters,
                    min_size_bytes: e.target.value ? Number(e.target.value) * 1024 : null,
                  },
                }))
              }
              placeholder="Min KB"
              className="w-1/2 px-3 py-2 rounded-xl border text-xs font-mono bg-transparent outline-none focus:border-emerald-500"
              style={{ borderColor: "var(--border-subtle)" }}
            />
            <input
              type="number"
              min={0}
              value={config.filters.max_size_bytes ? Math.round(config.filters.max_size_bytes / 1024) : ""}
              onChange={(e) =>
                onChange((p) => ({
                  ...p,
                  filters: {
                    ...p.filters,
                    max_size_bytes: e.target.value ? Number(e.target.value) * 1024 : null,
                  },
                }))
              }
              placeholder="Max KB"
              className="w-1/2 px-3 py-2 rounded-xl border text-xs font-mono bg-transparent outline-none focus:border-emerald-500"
              style={{ borderColor: "var(--border-subtle)" }}
            />
          </div>

          <div className="flex items-center gap-4 text-xs">
            <label className="flex items-center gap-2 cursor-pointer">
              <input
                type="checkbox"
                checked={config.filters.skip_hidden}
                onChange={(e) =>
                  onChange((p) => ({
                    ...p,
                    filters: { ...p.filters, skip_hidden: e.target.checked },
                  }))
                }
                className="accent-emerald-500 w-4 h-4"
              />
              Skip hidden dotfiles
            </label>
            <label className="flex items-center gap-2 cursor-pointer">
              <input
                type="checkbox"
                checked={config.filters.skip_symlinks}
                onChange={(e) =>
                  onChange((p) => ({
                    ...p,
                    filters: { ...p.filters, skip_symlinks: e.target.checked },
                  }))
                }
                className="accent-emerald-500 w-4 h-4"
              />
              Skip symlinks
            </label>
          </div>
        </div>

        <div>
          <label className="text-xs font-semibold block mb-1.5">
            Excluded Directory Names (comma-separated)
          </label>
          <input
            type="text"
            value={config.filters.exclude_dirs.join(", ")}
            onChange={(e) =>
              onChange((p) => ({
                ...p,
                filters: {
                  ...p.filters,
                  exclude_dirs: e.target.value
                    .split(",")
                    .map((s) => s.trim())
                    .filter(Boolean),
                },
              }))
            }
            className="w-full px-3 py-2 rounded-xl border text-xs font-mono bg-transparent outline-none focus:border-emerald-500"
            style={{ borderColor: "var(--border-subtle)" }}
          />
        </div>
      </section>
    </div>
  );
}
