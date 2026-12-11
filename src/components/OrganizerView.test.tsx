import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { SortConfig } from "../types";
import { OrganizerView } from "./OrganizerView";

const BASE_CONFIG: SortConfig = {
  source_dir: "D:\\Unsorted",
  destination_dir: "D:\\Archive",
  process_mode: "copy",
  folder_structure: { type: "YM" },
  filename_template: null,
  custom_prefix: "",
  dry_run: false,
  date_fallback: "exif_then_mtime_then_unknown",
  collision_policy: "auto_rename",
  duplicate_policy: "skip",
  filters: {
    enabled_extensions: ["jpg", "png", "mp4"],
    min_size_bytes: null,
    max_size_bytes: null,
    exclude_dirs: [".git"],
    skip_hidden: true,
    skip_symlinks: true,
  },
  worker_threads: null,
};

function Harness({
  onSavePreset = vi.fn().mockResolvedValue(undefined),
}: {
  onSavePreset?: (name: string, desc: string) => Promise<void>;
}) {
  const [config, setConfig] = useState<SortConfig>(BASE_CONFIG);
  return (
    <OrganizerView
      config={config}
      allExtensions={["jpg", "png", "mp4", "raw"]}
      pathError={null}
      dropTarget={null}
      onChange={setConfig}
      onBrowseSource={() => {}}
      onBrowseDest={() => {}}
      onSavePreset={onSavePreset}
    />
  );
}

describe("OrganizerView", () => {
  it("renders plain-language missing-date and duplicate policy labels", () => {
    render(<Harness />);
    expect(screen.getByText("Handling Missing Dates & Duplicates")).toBeInTheDocument();
    expect(screen.getByText("When Photo Date Is Missing")).toBeInTheDocument();
    expect(
      screen.getByRole("option", {
        name: /Use file date, else “Unknown Date” folder/i,
      })
    ).toBeInTheDocument();
    expect(
      screen.getByRole("option", {
        name: /Keep both with numbering \(_1, _2\)/i,
      })
    ).toBeInTheDocument();
  });

  it("switches to Custom Template and appends clicked tokens", () => {
    render(<Harness />);
    fireEvent.click(screen.getByText("Custom Template"));
    const input = screen.getByDisplayValue("{YYYY}/{MM}-{MonthName}/{Camera}") as HTMLInputElement;
    expect(input).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "{Ext}" }));
    expect(input.value).toContain("{Ext}");
  });

  it("submits Save as Preset form", async () => {
    const saveSpy = vi.fn().mockResolvedValue(undefined);
    render(<Harness onSavePreset={saveSpy} />);
    fireEvent.click(screen.getByRole("button", { name: /Save as Preset/i }));
    fireEvent.change(screen.getByPlaceholderText(/Camera SD/i), {
      target: { value: "Trip Import" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save Preset" }));
    await waitFor(() => {
      expect(saveSpy).toHaveBeenCalledWith("Trip Import", "");
    });
  });
});
