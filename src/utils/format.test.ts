import { describe, expect, it } from "vitest";
import { baseName, dirName, formatBytes, formatDuration } from "./format";

describe("format utilities", () => {
  it("formats byte sizes cleanly across units", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(1536)).toBe("1.5 KB");
    expect(formatBytes(15 * 1024 * 1024)).toBe("15 MB");
  });

  it("formats durations cleanly", () => {
    expect(formatDuration(450)).toBe("450 ms");
    expect(formatDuration(3200)).toBe("3.2s");
    expect(formatDuration(125_000)).toBe("2m 5s");
  });

  it("extracts baseName and dirName across Windows and POSIX separators", () => {
    expect(baseName("D:\\Photos\\2024\\img.jpg")).toBe("img.jpg");
    expect(baseName("/home/user/photos/img.jpg")).toBe("img.jpg");
    expect(dirName("D:\\Photos\\2024\\img.jpg")).toBe("D:\\Photos\\2024");
  });
});
