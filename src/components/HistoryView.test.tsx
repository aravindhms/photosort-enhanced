import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { RunSummary } from "../types";
import { HistoryView } from "./HistoryView";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn().mockResolvedValue([
    {
      id: 1,
      run_id: "run-1",
      original_path: "D:\\Src\\a.jpg",
      new_path: "D:\\Dest\\2024\\03\\a.jpg",
      action: "moved",
      status: "applied",
      blake3_hash: "0123456789abcdef0123",
      bytes: 2048,
      created_at: "2026-01-01T10:00:00Z",
    },
  ]),
}));

const SAMPLE_RUNS: RunSummary[] = [
  {
    id: "run-1",
    started_at: "2026-01-01T10:00:00Z",
    finished_at: "2026-01-01T10:00:05Z",
    status: "completed",
    source_dir: "D:\\Src",
    destination_dir: "D:\\Dest",
    process_mode: "move",
    folder_structure: "Year / Month (2024/03)",
    total_files: 1,
    processed_files: 1,
    skipped_files: 0,
    error_files: 0,
    bytes_processed: 2048,
    undoable_count: 1,
  },
];

describe("HistoryView", () => {
  it("displays run items and triggers undo and delete handlers", async () => {
    const onUndo = vi.fn();
    const onDelete = vi.fn();

    render(
      <HistoryView
        runs={SAMPLE_RUNS}
        historyDbPath="C:\\AppData\\PhotoSort\\history.db"
        isBusy={false}
        onRefresh={() => {}}
        onUndoRun={onUndo}
        onDeleteRun={onDelete}
      />
    );

    await waitFor(() => {
      expect(screen.getByText(/D:\\Dest\\2024\\03\\a\.jpg/)).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole("button", { name: /Undo 1 Files/i }));
    expect(onUndo).toHaveBeenCalledWith("run-1");

    fireEvent.click(screen.getByTitle("Delete history entry"));
    expect(onDelete).toHaveBeenCalledWith("run-1");
  });
});
