import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const css = readFileSync(
  fileURLToPath(new URL("./style.css", import.meta.url)),
  "utf8",
);

function token(name: string): string {
  const match = css.match(new RegExp(`--${name}:\\s*(#[0-9a-fA-F]{3,6})`));
  if (!match) throw new Error(`--${name} not found in style.css`);
  const hex = match[1];
  // Expand a 3-digit shorthand (e.g. #333) to 6 digits.
  return hex.length === 4
    ? `#${[...hex.slice(1)].map((c) => c + c).join("")}`
    : hex;
}

function relativeLuminance(hex: string): number {
  const channel = (value: number) => {
    const c = value / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  const r = channel(parseInt(hex.slice(1, 3), 16));
  const g = channel(parseInt(hex.slice(3, 5), 16));
  const b = channel(parseInt(hex.slice(5, 7), 16));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a: string, b: string): number {
  const [l1, l2] = [relativeLuminance(a), relativeLuminance(b)].sort(
    (x, y) => y - x,
  );
  return (l1 + 0.05) / (l2 + 0.05);
}

describe("theme contrast", () => {
  it("keeps --quiet at or above the WCAG AA 4.5:1 floor for normal text, against every background it is drawn on (key hints, eyebrow labels, library health cells, empty states)", () => {
    const quiet = token("quiet");
    for (const bg of ["frame", "panel", "raised", "hover", "press"]) {
      expect(
        contrast(quiet, token(bg)),
        `--quiet ${quiet} on --${bg} ${token(bg)}`,
      ).toBeGreaterThanOrEqual(4.5);
    }
  });
});
