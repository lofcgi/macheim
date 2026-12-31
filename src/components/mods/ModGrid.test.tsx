import { StrictMode } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { fetchPackages } from "../../lib/tauri";
import { useModStore } from "../../store/modStore";
import type { ThunderstorePackage } from "../../lib/types";
import ModGrid from "./ModGrid";
vi.mock("../../lib/tauri", () => ({ savedPackages: vi.fn(async () => null), fetchPackages: vi.fn() }));
beforeEach(() => { useModStore.setState({ packages: [], isLoadingPackages: false }); vi.clearAllMocks(); });
afterEach(cleanup);
test("catalog failure stays visible instead of looking like an empty search", async () => {
  vi.mocked(fetchPackages).mockRejectedValue(new Error("server unavailable"));
  render(<StrictMode><ModGrid /></StrictMode>);
  expect(await screen.findByRole("alert")).toHaveProperty("textContent", expect.stringContaining("server unavailable"));
  await waitFor(() => expect(useModStore.getState().isLoadingPackages).toBe(false));
});
test("leaving while fetching never leaves the shared refreshing flag stuck", async () => {
  let resolve!: (value: []) => void;
  vi.mocked(fetchPackages).mockReturnValue(new Promise(r => { resolve = r; }));
  const view = render(<ModGrid />);
  view.unmount(); resolve([]);
  await waitFor(() => expect(useModStore.getState().isLoadingPackages).toBe(false));
});
const pkg = (name: string, downloads: number): ThunderstorePackage => ({ name, full_name: `Team-${name}`, owner: "Team", source: "thunderstore", version_number: "1.0.0", description: "", downloads, rating_score: 0, is_deprecated: false, icon: "", categories: [], date_updated: "" });
const names = () => screen.getAllByRole("heading").map((h) => h.textContent);
test("choosing another order changes the list right away", async () => {
  useModStore.setState({ packages: [pkg("Alpha", 1), pkg("Zulu", 9)], sortBy: "downloads" });
  render(<ModGrid />);
  expect(names()).toEqual(["Zulu", "Alpha"]);
  fireEvent.click(screen.getByRole("button", { name: "A-Z" }));
  expect(names()).toEqual(["Alpha", "Zulu"]);
  useModStore.setState({ sortBy: "downloads" });
});
test("a mod opens from the keyboard, through its name", async () => {
  useModStore.setState({ packages: [pkg("Alpha", 1)], selectedPackage: null });
  render(<ModGrid />);
  fireEvent.click(screen.getByRole("button", { name: "Alpha" }));
  expect(useModStore.getState().selectedPackage?.name).toBe("Alpha");
  useModStore.setState({ selectedPackage: null });
});
