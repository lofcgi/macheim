import { afterEach, expect, test, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { getBepinexStatus, installBepinex, nativeLaunchAvailable, nativeLaunchReady } from "../../lib/tauri";
import BepInExSettings from "./BepInExSettings";
import { useLaunchStore } from "../../store/launchStore";

vi.mock("../../lib/tauri", () => ({ getBepinexStatus: vi.fn(), installBepinex: vi.fn(async () => undefined), nativeLaunchAvailable: vi.fn(async () => true), nativeLaunchReady: vi.fn(), modsThatNeedRosetta: vi.fn(async () => []) }));
afterEach(() => { cleanup(); useLaunchStore.setState({ appleSilicon: false, withoutRosetta: false }); });

const status = (native_ready: boolean) => ({ installed: true, version: "5.4", doorstop_found: true, config_patched: true, native_ready });
async function update(before: boolean) {
  vi.mocked(getBepinexStatus).mockResolvedValue(status(before));
  vi.mocked(nativeLaunchReady).mockResolvedValue(before);
  await useLaunchStore.getState().refresh();
  render(<BepInExSettings />);
  const button = await screen.findByRole("button", { name: "Update BepInEx" });
  vi.mocked(getBepinexStatus).mockResolvedValue(status(true));
  vi.mocked(nativeLaunchReady).mockResolvedValue(true);
  fireEvent.click(button);
  const said = (await screen.findByRole("status")).textContent;
  expect(installBepinex).toHaveBeenCalled();
  expect(nativeLaunchAvailable).toHaveBeenCalled();
  return said;
}

test("an update that changes how Play Modded starts the game says so", async () => {
  expect(await update(false)).toContain("Play Modded starts the game without Rosetta now.");
  expect(useLaunchStore.getState().withoutRosetta).toBe(true);
});

test("an update that changes nothing about it doesn't mention Rosetta", async () => {
  expect(await update(true)).toBe("BepInEx is up to date. Your mods and BepInEx settings were kept.");
});
