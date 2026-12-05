import { describe, expect, it } from "vitest";

import { filterItems, type PaletteItem } from "./palette";
import { formatOffset, formatUptime, shortHash } from "./format";

describe("format helpers", () => {
  it("formats UTC offsets", () => {
    expect(formatOffset(60)).toBe("UTC+01:00");
    expect(formatOffset(-300)).toBe("UTC-05:00");
    expect(formatOffset(330)).toBe("UTC+05:30");
  });

  it("formats uptime as hh:mm:ss", () => {
    expect(formatUptime(0)).toBe("00:00:00");
    expect(formatUptime(3725)).toBe("01:02:05");
    expect(formatUptime(-4)).toBe("00:00:00");
  });

  it("shortens hashes", () => {
    expect(shortHash("abcdef0123456789")).toBe("abcdef01…");
    expect(shortHash("short")).toBe("short");
  });
});

describe("palette filtering", () => {
  const items: PaletteItem[] = [
    { id: "arm", label: "Arm Aegis", group: "Shield", run: () => undefined },
    { id: "verify", label: "Run verification", group: "Proof", run: () => undefined },
    { id: "audit", label: "Open audit journal", group: "Navigate", keywords: ["log", "telegraph"], run: () => undefined },
  ];

  it("returns everything for an empty query", () => {
    expect(filterItems(items, "  ")).toHaveLength(3);
  });

  it("ranks prefix matches first", () => {
    expect(filterItems(items, "arm")[0]?.id).toBe("arm");
  });

  it("matches keywords", () => {
    expect(filterItems(items, "telegraph")[0]?.id).toBe("audit");
  });

  it("finds subsequences", () => {
    expect(filterItems(items, "run ver")[0]?.id).toBe("verify");
  });

  it("returns nothing for nonsense", () => {
    expect(filterItems(items, "zzzzqqq")).toHaveLength(0);
  });
});
