import { beforeEach, expect, test, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { confirm } from "@tauri-apps/plugin-dialog";
import { installMod, syncMods } from "./tauri";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn().mockResolvedValue({}) }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ confirm: vi.fn() }));
beforeEach(() => vi.clearAllMocks());
test("sync sends a boolean, never a UI event or Promise", async () => {
  await syncMods();
  expect(invoke).toHaveBeenCalledWith("sync_mods", { cleanUnmanaged: false, approvedUnmanaged: [] });
  // Guard against accidental event-handler wiring even if called outside TypeScript.
  await syncMods({} as boolean);
  expect(invoke).toHaveBeenLastCalledWith("sync_mods", { cleanUnmanaged: false, approvedUnmanaged: [] });
});
test("cleanup carries only the names approved in the confirmation", async () => {
  await syncMods(true, ["Manual-Mod"]);
  expect(invoke).toHaveBeenCalledWith("sync_mods", { cleanUnmanaged: true, approvedUnmanaged: ["Manual-Mod"] });
});

const gone = "Not offered by Thunderstore or Hexium for Valheim any more: Team-Gone 1.0.0, Team-Lost 2.0.0. Nothing was changed.";
test("a mod whose needed mods were taken down is installed without them only after asking", async () => {
  vi.mocked(invoke).mockRejectedValueOnce(gone).mockResolvedValueOnce([]);
  vi.mocked(confirm).mockResolvedValueOnce(true);
  await installMod("Team-Pack", "1.0.0", "hexium");
  expect(vi.mocked(confirm).mock.calls[0][0]).toContain("Team-Gone 1.0.0\nTeam-Lost 2.0.0");
  expect(invoke).toHaveBeenLastCalledWith("install_mod", { fullName: "Team-Pack", version: "1.0.0", source: "hexium", withoutMissing: true });
});
test("declining, or any other error, installs nothing", async () => {
  vi.mocked(invoke).mockRejectedValueOnce(gone);
  vi.mocked(confirm).mockResolvedValueOnce(false);
  await expect(installMod("Team-Pack", "1.0.0")).rejects.toBe(gone);
  vi.mocked(invoke).mockRejectedValueOnce("Download failed");
  await expect(installMod("Team-Pack", "1.0.0")).rejects.toBe("Download failed");
  expect(invoke).toHaveBeenCalledTimes(2);
  expect(confirm).toHaveBeenCalledTimes(1);
});
