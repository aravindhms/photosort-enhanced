import { invoke } from "@tauri-apps/api/core";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { ExternalLink, FileImage, X } from "lucide-react";
import { useEffect, useState } from "react";
import { PlannedItem, ThumbnailPayload } from "../types";
import { baseName, formatBytes } from "../utils/format";

interface ThumbnailPeekModalProps {
  item: PlannedItem | null;
  onClose: () => void;
}

export function ThumbnailPeekModal({ item, onClose }: ThumbnailPeekModalProps) {
  const [srcThumb, setSrcThumb] = useState<ThumbnailPayload | null>(null);
  const [conflictThumb, setConflictThumb] = useState<ThumbnailPayload | null>(null);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!item) return;
    let active = true;
    setLoading(true);
    setSrcThumb(null);
    setConflictThumb(null);

    Promise.all([
      invoke<ThumbnailPayload>("get_thumbnail", { path: item.source_path }).catch(() => null),
      item.existing_conflict_path
        ? invoke<ThumbnailPayload>("get_thumbnail", {
            path: item.existing_conflict_path,
          }).catch(() => null)
        : Promise.resolve(null),
    ]).then(([s, c]) => {
      if (!active) return;
      setSrcThumb(s);
      setConflictThumb(c);
      setLoading(false);
    });

    return () => {
      active = false;
    };
  }, [item]);

  if (!item) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-4xl rounded-2xl border shadow-2xl overflow-hidden"
        style={{
          backgroundColor: "var(--bg-card)",
          borderColor: "var(--border-strong)",
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          className="px-5 py-4 border-b flex items-center justify-between"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <div>
            <h3 className="font-display text-lg font-bold">
              Side-by-Side Inspection · {baseName(item.source_path)}
            </h3>
            <p className="text-xs font-mono mt-0.5" style={{ color: "var(--text-muted)" }}>
              Disposition: <span className="text-emerald-400">{item.disposition}</span> · Date
              Source: {item.date_source} {item.date_taken ? `(${item.date_taken})` : ""}
            </p>
          </div>
          <button
            onClick={onClose}
            className="p-2 rounded-xl hover:bg-slate-500/15"
            aria-label="Close modal"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 grid grid-cols-1 md:grid-cols-2 gap-4">
          <ThumbPane
            title="Incoming Source File"
            path={item.source_path}
            thumb={srcThumb}
            loading={loading}
            hash={item.source_hash}
          />

          {item.existing_conflict_path ? (
            <ThumbPane
              title="Existing Destination File"
              path={item.existing_conflict_path}
              thumb={conflictThumb}
              loading={loading}
              hash={null}
            />
          ) : (
            <div
              className="rounded-xl border p-4 flex flex-col justify-between"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: "var(--border-subtle)",
              }}
            >
              <div>
                <div className="text-xs font-mono uppercase tracking-wider text-emerald-400 mb-2">
                  Planned Target Path
                </div>
                <div className="text-xs font-mono break-all leading-relaxed">
                  {item.destination_path}
                </div>
              </div>
              <div className="text-xs space-y-1 pt-4" style={{ color: "var(--text-muted)" }}>
                <div>Camera: {item.camera ?? "Unknown"}</div>
                <div>Size: {formatBytes(item.file_size)}</div>
                {item.source_hash && (
                  <div className="font-mono break-all">BLAKE3: {item.source_hash}</div>
                )}
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

function ThumbPane({
  title,
  path,
  thumb,
  loading,
  hash,
}: {
  title: string;
  path: string;
  thumb: ThumbnailPayload | null;
  loading: boolean;
  hash: string | null;
}) {
  return (
    <div
      className="rounded-xl border p-4 flex flex-col gap-3"
      style={{
        backgroundColor: "var(--bg-elevated)",
        borderColor: "var(--border-subtle)",
      }}
    >
      <div className="flex items-center justify-between">
        <span className="text-xs font-mono uppercase tracking-wider text-emerald-400">
          {title}
        </span>
        <button
          onClick={() => revealItemInDir(path)}
          className="text-xs flex items-center gap-1 hover:text-emerald-400"
          style={{ color: "var(--text-muted)" }}
        >
          <ExternalLink className="w-3.5 h-3.5" /> Reveal
        </button>
      </div>

      <div
        className="h-56 rounded-lg border flex items-center justify-center overflow-hidden"
        style={{
          backgroundColor: "var(--bg-canvas)",
          borderColor: "var(--border-subtle)",
        }}
      >
        {loading ? (
          <span className="text-xs font-mono" style={{ color: "var(--text-muted)" }}>
            Decoding thumbnail…
          </span>
        ) : thumb?.data_url ? (
          <img src={thumb.data_url} alt={title} className="max-h-full max-w-full object-contain" />
        ) : (
          <div className="text-center px-4 space-y-1.5" style={{ color: "var(--text-muted)" }}>
            <FileImage className="w-8 h-8 mx-auto opacity-60" />
            <div className="text-xs font-mono">
              {thumb?.preview_note ?? "No visual preview"}
            </div>
          </div>
        )}
      </div>

      <div className="text-[11px] font-mono space-y-1">
        <div className="break-all" style={{ color: "var(--text-secondary)" }}>
          {path}
        </div>
        <div className="flex flex-wrap gap-3" style={{ color: "var(--text-muted)" }}>
          {thumb?.width && thumb?.height && (
            <span>
              {thumb.width}×{thumb.height}px
            </span>
          )}
          {thumb && <span>{formatBytes(thumb.file_size)}</span>}
          {thumb?.ext && <span>{thumb.ext}</span>}
        </div>
        {hash && (
          <div className="truncate" style={{ color: "var(--text-muted)" }}>
            BLAKE3: {hash}
          </div>
        )}
      </div>
    </div>
  );
}
