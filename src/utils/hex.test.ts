import { describe, expect, it } from "vitest";
import { asciiChar, bytesToAscii, bytesToHex, chunkRows, formatOffset, parseHexNeedle, parseOffset } from "./hex";

describe("hex utilities", () => {
  it("formats 64-bit-capable offsets", () => {
    expect(formatOffset(0)).toBe("000000000000");
    expect(formatOffset(255)).toBe("0000000000FF");
    expect(formatOffset(5_000_000_000)).toBe("00012A05F200");
  });

  it("parses decimal and hex offsets, rejects garbage", () => {
    expect(parseOffset("0x1F")).toBe(31);
    expect(parseOffset("31")).toBe(31);
    expect(parseOffset("1fh")).toBe(31);
    expect(parseOffset("-4")).toBeNull();
    expect(parseOffset("xyz")).toBeNull();
    expect(parseOffset("")).toBeNull();
  });

  it("chunks rows of 16 with correct offsets", () => {
    const bytes = new Uint8Array(35).fill(0x41);
    const rows = chunkRows(bytes, 4096, 16);
    expect(rows).toHaveLength(3);
    expect(rows[0].offset).toBe(4096);
    expect(rows[2].bytes).toHaveLength(3);
  });

  it("maps printable ASCII and replaces control bytes", () => {
    expect(asciiChar(0x41)).toBe("A");
    expect(asciiChar(0x00)).toBe(".");
    expect(asciiChar(0x7f)).toBe(".");
    expect(bytesToAscii(new Uint8Array([0x48, 0x69, 0x00]))).toBe("Hi.");
    expect(bytesToHex(new Uint8Array([0x89, 0x50]))).toBe("89 50");
  });

  it("parses hex needles tolerantly and rejects invalid input", () => {
    expect(Array.from(parseHexNeedle("89 50 4E")!)).toEqual([0x89, 0x50, 0x4e]);
    expect(Array.from(parseHexNeedle("0x89,0x50")!)).toEqual([0x89, 0x50]);
    expect(parseHexNeedle("895")).toBeNull();
    expect(parseHexNeedle("zz")).toBeNull();
    expect(parseHexNeedle("")).toBeNull();
  });
});
