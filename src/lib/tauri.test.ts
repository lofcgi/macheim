import { beforeEach, expect, test, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { syncMods } from "./tauri";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn().mockResolvedValue({}) }));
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
