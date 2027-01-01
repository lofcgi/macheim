import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import AbandonedMods from "./AbandonedMods";
import type { InstalledMod } from "../../lib/types";

const { updateMods, confirm } = vi.hoisted(() => ({ updateMods: vi.fn(), confirm: vi.fn() }));
vi.mock("../../lib/tauri", () => ({ updateMods }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ confirm }));
vi.mock("../../store/profileStore", () => ({ useProfileStore: { getState: () => ({ activeProfile: "Default" }) } }));

const mod = (full_name: string, source: string, extra = {}) => ({ full_name, name: full_name.split("-")[1], version: "1.0.0", source, enabled: true, ...extra }) as unknown as InstalledMod;
const moved = (full_name: string) => ({ full_name, name: full_name.split("-")[1], current_version: "1.0.0", latest_version: "1.2.0", source: "hexium" as const });
const props = { profile: "Default", busy: false, setBusy: vi.fn() };

beforeEach(() => vi.clearAllMocks());
afterEach(cleanup);

it("moves the listed mods only after a confirmation", async () => {
  confirm.mockResolvedValueOnce(false).mockResolvedValue(true);
  updateMods.mockResolvedValue([]);
  render(<AbandonedMods {...props} moved={[moved("A-Boats"), moved("A-Kept")]} unsupported={[]} installed={[mod("A-Boats", "thunderstore"), mod("A-Kept", "thunderstore", { keep_version: true })]} />);
  screen.getByText("1 mod is no longer updated on Thunderstore");
  fireEvent.click(screen.getByText("Move to Hexium…"));
  await waitFor(() => expect(confirm).toHaveBeenCalledTimes(1));
  expect(confirm.mock.calls[0][0]).toContain("Boats: 1.0.0 → 1.2.0");
  expect(updateMods).not.toHaveBeenCalled();
  fireEvent.click(screen.getByText("Move to Hexium…"));
  await waitFor(() => expect(updateMods).toHaveBeenCalledWith([["A-Boats", "1.2.0"]], "Default", "hexium"));
});

it("disappears once the mods have moved or are gone", () => {
  const { container } = render(<AbandonedMods {...props} moved={[moved("A-Boats")]} unsupported={["B-Old"]} installed={[mod("A-Boats", "hexium")]} />);
  expect(container.textContent).toBe("");
});

it("names mods that nobody supports", () => {
  render(<AbandonedMods {...props} moved={[]} unsupported={["B-Old"]} installed={[mod("B-Old", "thunderstore")]} />);
  screen.getByText("1 mod is no longer supported by the author");
  screen.getByText(/turn these off first: B-Old/);
});
