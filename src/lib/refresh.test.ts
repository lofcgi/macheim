import { beforeEach, expect, test, vi } from "vitest";
import { useAppStore } from "../store/appStore";
import { useModStore } from "../store/modStore";
import { useProfileStore } from "../store/profileStore";
import { refreshFromDisk } from "./refresh";
import { getGameStatus, getInstalledMods, listProfiles } from "./tauri";
vi.mock("./tauri", () => ({ getGameStatus: vi.fn(), getInstalledMods: vi.fn(), listProfiles: vi.fn() }));
const status = { installed: true, bepinex_installed: true, active_profile: "Default" } as never;
const mod = { full_name: "Team-Boats", version: "1.0.0" } as never;
beforeEach(() => {
  vi.clearAllMocks();
  useAppStore.setState({ isInitialized: true, gameStatus: status, toasts: [] });
  useProfileStore.setState({ activeProfile: "Default", profiles: [] });
  useModStore.setState({ installedMods: [] });
  vi.mocked(getGameStatus).mockResolvedValue(status);
  vi.mocked(getInstalledMods).mockResolvedValue([mod]);
  vi.mocked(listProfiles).mockResolvedValue([]);
});
test("mods installed with macheim-cli show up", async () => {
  await refreshFromDisk();
  expect(useModStore.getState().installedMods).toEqual([mod]);
  const shown = useModStore.getState().installedMods;
  await refreshFromDisk();
  expect(useModStore.getState().installedMods).toBe(shown);
  expect(useAppStore.getState().toasts).toEqual([]);
});
test("a profile switched elsewhere becomes the active one, with a notice", async () => {
  vi.mocked(getGameStatus).mockResolvedValue({ ...(status as object), active_profile: "Test" } as never);
  await refreshFromDisk();
  expect(useProfileStore.getState().activeProfile).toBe("Test");
  expect(useAppStore.getState().toasts[0].message).toContain('"Test" is the active profile now');
});
test("setup and errors are left alone", async () => {
  useAppStore.setState({ isInitialized: false });
  await refreshFromDisk();
  expect(getGameStatus).not.toHaveBeenCalled();
  useAppStore.setState({ isInitialized: true });
  vi.spyOn(console, "warn").mockImplementation(() => undefined);
  vi.mocked(getGameStatus).mockRejectedValue("busy");
  await refreshFromDisk();
  expect(useAppStore.getState().toasts).toEqual([]);
});
