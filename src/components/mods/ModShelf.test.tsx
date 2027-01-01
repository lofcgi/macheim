import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import ModShelf from "./ModShelf";
import type { ThunderstorePackage } from "../../lib/types";

const mods = Array.from({ length: 120 }, (_, i) => ({ full_name: `A-Mod${i}`, name: `Mod${i}`, owner: "A", source: "thunderstore", version_number: "1.0.0", downloads: 1, rating_score: 1, date_updated: "2026-12-31T00:00:00Z" })) as unknown as ThunderstorePackage[];
let seen: (() => void) | undefined;

afterEach(() => { cleanup(); seen = undefined; vi.unstubAllGlobals(); });

function show(pack: boolean) {
  vi.stubGlobal("IntersectionObserver", class {
    constructor(report: (e: { isIntersecting: boolean }[]) => void) { seen = () => report([{ isIntersecting: true }]); }
    observe() {}
    disconnect() { seen = undefined; }
  });
  render(<ModShelf mods={mods} view="" pack={pack} />);
}
const rows = () => screen.getAllByRole("article").length;

it("goes on with the modpacks while scrolling, up to the last one", () => {
  show(true);
  expect(rows()).toBe(48);
  act(() => seen!());
  expect(rows()).toBe(96);
  act(() => seen!());
  expect(rows()).toBe(120);
  expect(seen).toBeUndefined();
});

it("waits for Load More in Browse Mods", () => {
  show(false);
  expect(seen).toBeUndefined();
  act(() => screen.getByRole("button", { name: /Load More/ }).click());
  expect(rows()).toBe(96);
});
