import { afterEach, expect, test, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import Sidebar from "./Sidebar";
import { useAppStore } from "../../store/appStore";
import { useLaunchStore } from "../../store/launchStore";
import { useModStore } from "../../store/modStore";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("../profiles/ProfileSelector", () => ({ default: () => null }));
afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  useLaunchStore.setState({ appleSilicon: false, withoutRosetta: false, needRosetta: [] });
  useModStore.setState({ installedMods: [] });
  useAppStore.setState({ currentPage: "browse", toasts: [] });
});

/** The Mac, and whether its game and BepInEx can run without Rosetta. */
const mac = (appleSilicon: boolean, ready: boolean, needRosetta: string[] = []) =>
  vi.mocked(invoke).mockImplementation(((command: string, args?: { native?: boolean | null }) => Promise.resolve(
    command === "native_launch_available" ? appleSilicon
    : command === "native_launch_ready" ? ready
    : command === "mods_that_need_rosetta" ? needRosetta
    : command === "launch_modded" ? args?.native ?? ready
    : undefined)) as typeof invoke);
const playButtons = () => screen.getAllByRole("button", { name: /^Play / }).map((b) => b.textContent);
const press = (name: string) => fireEvent.click(screen.getByRole("button", { name }));
const lastToast = () => useAppStore.getState().toasts.slice(-1)[0]?.message;

test("on Apple Silicon the big first button starts the game without Rosetta, Rosetta is the small one below", async () => {
  mac(true, true);
  render(<Sidebar />);
  await screen.findByRole("button", { name: "Play Modded (Rosetta)" });
  expect(playButtons()).toEqual(["Play Modded", "Play Modded (Rosetta)", "Play Vanilla"]);
  expect(document.querySelectorAll(".plank-big")).toHaveLength(1);
  expect(screen.getByRole("button", { name: "Play Modded" }).className).toContain("plank-big");

  press("Play Modded");
  await waitFor(() => expect(lastToast()).toBe("Launching Valheim (modded, no Rosetta)..."));
  expect(invoke).toHaveBeenCalledWith("launch_modded", { native: null });
  press("Play Modded (Rosetta)");
  await waitFor(() => expect(lastToast()).toBe("Launching Valheim (modded, with Rosetta)..."));
  expect(invoke).toHaveBeenCalledWith("launch_modded", { native: false });
});

test("Rosetta comes first when BepInEx or the game can't run without it", async () => {
  mac(true, false);
  render(<Sidebar />);
  await screen.findByRole("button", { name: "Play Modded (no Rosetta)" });
  expect(playButtons()).toEqual(["Play Modded", "Play Modded (no Rosetta)", "Play Vanilla"]);
  expect(screen.getByRole("button", { name: "Play Modded" }).className).toContain("plank-big");

  press("Play Modded");
  await waitFor(() => expect(lastToast()).toBe("Launching Valheim (modded, with Rosetta)..."));
  press("Play Modded (no Rosetta)"); // answers with what is missing
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("launch_modded", { native: true }));
});

test("Intel Macs have one way to play modded, and Rosetta isn't mentioned", async () => {
  mac(false, false);
  render(<Sidebar />);
  await waitFor(() => expect(invoke).toHaveBeenCalledTimes(2));
  expect(playButtons()).toEqual(["Play Modded", "Play Vanilla"]);
  press("Play Modded");
  await waitFor(() => expect(lastToast()).toBe("Launching Valheim (modded)..."));
});

test("the order follows a BepInEx that was updated outside the app", async () => {
  mac(true, false);
  render(<Sidebar />);
  await screen.findByRole("button", { name: "Play Modded (no Rosetta)" });
  mac(true, true);
  act(() => useAppStore.getState().setCurrentPage("installed"));
  await screen.findByRole("button", { name: "Play Modded (Rosetta)" });
  expect(playButtons()).toEqual(["Play Modded", "Play Modded (Rosetta)", "Play Vanilla"]);
});

test("mods with Intel-only code are named above the Rosetta button until they are gone", async () => {
  mac(true, true, ["Team-Intel"]);
  render(<Sidebar />);
  const note = await screen.findByText("Team-Intel can't work without Rosetta. Use this button for it:");
  expect(note.nextElementSibling?.textContent).toBe("Play Modded (Rosetta)");
  mac(true, true, ["Team-Intel", "Team-Other"]);
  act(() => useAppStore.getState().setCurrentPage("profiles"));
  expect((await screen.findByText("2 mods can't work without Rosetta. Use this button for them:")).title).toBe("Team-Intel, Team-Other");
  mac(true, true);
  act(() => useModStore.getState().setInstalledMods([])); // as after turning them off
  await waitFor(() => expect(screen.queryByText(/can't work without Rosetta/)).toBeNull());
});
