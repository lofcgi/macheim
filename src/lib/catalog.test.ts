import { beforeEach, expect, test, vi } from "vitest";
import { fetchPackages, savedPackages } from "./tauri";
import { loadCatalog } from "./catalog";
import { useModStore } from "../store/modStore";
vi.mock("./tauri", () => ({ fetchPackages: vi.fn(), savedPackages: vi.fn() }));
const list = (name: string) => [{ full_name: name }] as never;
const shown = () => useModStore.getState().packages.map((p) => p.full_name);
beforeEach(() => {
  vi.resetAllMocks();
  useModStore.setState({ packages: [], packageError: null, isLoadingPackages: false });
});
test("shows the old list while the new one downloads", async () => {
  let finish = (_: never) => {};
  vi.mocked(savedPackages).mockResolvedValue({ packages: list("Old"), recent: false });
  vi.mocked(fetchPackages).mockReturnValue(new Promise((resolve) => { finish = resolve as never; }));
  const loading = loadCatalog();
  await vi.waitFor(() => expect(shown()).toEqual(["Old"]));
  expect(useModStore.getState().isLoadingPackages).toBe(true);
  finish(list("New"));
  await loading;
  expect(shown()).toEqual(["New"]);
  expect(useModStore.getState().isLoadingPackages).toBe(false);
});
test("a recent list needs no download, and a failed one keeps the old list", async () => {
  vi.mocked(savedPackages).mockResolvedValueOnce({ packages: list("Recent"), recent: true });
  await loadCatalog();
  expect(fetchPackages).not.toHaveBeenCalled();
  vi.mocked(fetchPackages).mockRejectedValue("offline");
  await loadCatalog(true);
  expect(shown()).toEqual(["Recent"]);
  expect(useModStore.getState().packageError).toBe("offline");
});
test("works without a saved list", async () => {
  vi.mocked(savedPackages).mockRejectedValue("broken file");
  vi.mocked(fetchPackages).mockResolvedValue(list("New"));
  await loadCatalog();
  expect(shown()).toEqual(["New"]);
});
