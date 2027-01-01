import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { fetchPackages, getInstalledMods, installMod, nativeLaunchAvailable } from "../../lib/tauri";
import type { InstalledMod, ThunderstorePackage } from "../../lib/types";
import { useAppStore } from "../../store/appStore";
import { useModStore } from "../../store/modStore";
import { SHADER_HELPER, ShaderHelperBanner, ShaderHelperCard } from "./ShaderHelper";

vi.mock("../../lib/tauri", () => ({ savedPackages: vi.fn(async () => null), fetchPackages: vi.fn(), getInstalledMods: vi.fn(), installMod: vi.fn(), nativeLaunchAvailable: vi.fn() }));

const mod = (version = "4.0.17", enabled = true): InstalledMod => ({
  full_name: SHADER_HELPER, name: "ShaderHelperForMac", author: "DrummerCraig", version, enabled,
  description: "", icon: "", dependencies: [], installed_at: "", source: "thunderstore",
});
const pkg = (source: "thunderstore" | "hexium", version_number: string) =>
  ({ full_name: SHADER_HELPER, name: "ShaderHelperForMac", owner: "DrummerCraig", source, version_number }) as ThunderstorePackage;
const button = () => screen.queryByRole("button", { name: /Install ShaderHelperForMac/ });

beforeEach(() => {
  vi.clearAllMocks();
  const saved = new Map<string, string>();
  vi.stubGlobal("localStorage", { getItem: (k: string) => saved.get(k) ?? null, setItem: (k: string, v: string) => saved.set(k, v) });
  useModStore.setState({ installedMods: [], packages: [], packageError: null, isInstallingMod: null });
  useAppStore.setState({ toasts: [] });
  vi.mocked(nativeLaunchAvailable).mockResolvedValue(true);
  vi.mocked(getInstalledMods).mockResolvedValue([]);
  vi.mocked(fetchPackages).mockResolvedValue([pkg("hexium", "4.0.99"), pkg("thunderstore", "4.0.17")]);
});
afterEach(cleanup);

test("nothing is installed until the button is clicked, then it is a normal Thunderstore install", async () => {
  render(<ShaderHelperCard />);
  await screen.findByText(/This profile doesn't have it yet/);
  expect(installMod).not.toHaveBeenCalled();
  vi.mocked(getInstalledMods).mockResolvedValue([mod()]);
  fireEvent.click(button()!);
  await screen.findByText("ShaderHelperForMac 4.0.17 is installed in this profile.");
  expect(installMod).toHaveBeenCalledTimes(1);
  expect(installMod).toHaveBeenCalledWith(SHADER_HELPER, "4.0.17", "thunderstore");
  expect(button()).toBeNull();
});

test("a profile that already has it, even turned off, gets no install button", async () => {
  vi.mocked(getInstalledMods).mockResolvedValue([mod("4.0.17", false)]);
  render(<><ShaderHelperCard /><ShaderHelperBanner /></>);
  await screen.findByText(/installed but turned off/);
  expect(button()).toBeNull();
});

test("someone who kept the old required 3.3.0 is told it can be updated", async () => {
  vi.mocked(getInstalledMods).mockResolvedValue([mod("3.3.0")]);
  render(<ShaderHelperCard />);
  expect((await screen.findByRole("status")).textContent).toContain("no longer asks for 3.3.0");
});

test("Intel Macs get no recommendation", async () => {
  vi.mocked(nativeLaunchAvailable).mockResolvedValue(false);
  render(<><ShaderHelperCard /><ShaderHelperBanner /></>);
  await screen.findByText(/only recommends it on Apple Silicon/);
  expect(button()).toBeNull();
  expect(screen.queryByRole("region", { name: "Recommended mod" })).toBeNull();
});

test("a failed catalog or install is shown and leaves the button usable", async () => {
  vi.mocked(fetchPackages).mockRejectedValue("offline");
  render(<ShaderHelperBanner />);
  fireEvent.click(await screen.findByRole("button", { name: /Install ShaderHelperForMac/ }));
  await waitFor(() => expect(useAppStore.getState().toasts[0]?.message).toContain("offline"));
  expect(installMod).not.toHaveBeenCalled();
  expect((button() as HTMLButtonElement).disabled).toBe(false);
});

test("dismissing the banner is remembered", async () => {
  const first = render(<ShaderHelperBanner />);
  fireEvent.click(await screen.findByRole("button", { name: "Dismiss recommendation" }));
  expect(button()).toBeNull();
  first.unmount();
  render(<ShaderHelperBanner />);
  await waitFor(() => expect(nativeLaunchAvailable).toHaveBeenCalledTimes(2));
  expect(button()).toBeNull();
});
