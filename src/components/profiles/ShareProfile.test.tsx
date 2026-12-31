import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { confirm, save } from "@tauri-apps/plugin-dialog";
import { createProfileCode, exportProfile, previewProfileExport } from "../../lib/tauri";
import ShareProfile from "./ShareProfile";
vi.mock("../../lib/tauri", () => ({ createProfileCode: vi.fn(), exportProfile: vi.fn(), previewProfileExport: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ confirm: vi.fn(), save: vi.fn() }));
const profile = { name: "Viking night", description: "", mods: [], created_at: "", updated_at: "" };
const file = (path: string, warning: string | null = null) => ({ path, size: 1024, warning });
const onClose = vi.fn();
beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(previewProfileExport).mockResolvedValue({
    mods: 3,
    manual: ["Handmade"],
    files: [file("EpicLoot/a.json"), file("EpicLoot/b.json"), file("mod.cfg"), file("server.cfg", "May hold a password or key: ServerPassword")],
    left_out: [{ path: "BepInEx.cfg", reason: "loader settings, set up on each computer" }],
  });
  vi.mocked(save).mockResolvedValue("/tmp/Viking night.r2z");
});
afterEach(cleanup);
const shared = () => vi.mocked(exportProfile).mock.calls[0];

test("files that may hold a password are left out until they are ticked", async () => {
  render(<ShareProfile profile={profile} onClose={onClose} />);
  await screen.findByText("Settings can hold private things");
  expect((screen.getByRole("checkbox", { name: /server\.cfg/ }) as HTMLInputElement).checked).toBe(false);
  expect(screen.getByText(/3 settings files/)).toBeTruthy();
  expect(screen.getByText("Handmade", { exact: false })).toBeTruthy();
  fireEvent.click(screen.getByText("Save file…"));
  await waitFor(() => expect(exportProfile).toHaveBeenCalled());
  expect(shared()).toEqual(["Viking night", "/tmp/Viking night.r2z", ["EpicLoot/a.json", "EpicLoot/b.json", "mod.cfg"]]);
  await waitFor(() => expect(onClose).toHaveBeenCalled());
});
test("whole folders, single files and all settings can be left out", async () => {
  render(<ShareProfile profile={profile} onClose={onClose} />);
  const folder = await screen.findByRole("checkbox", { name: "EpicLoot" }) as HTMLInputElement;
  fireEvent.click(screen.getByRole("button", { name: "EpicLoot" }));
  fireEvent.click(screen.getByRole("checkbox", { name: /EpicLoot\/a\.json/ }));
  expect(folder.indeterminate).toBe(true);
  fireEvent.click(screen.getByRole("checkbox", { name: /server\.cfg/ }));
  fireEvent.click(screen.getByText("Save file…"));
  await waitFor(() => expect(exportProfile).toHaveBeenCalled());
  expect(shared()[2].sort()).toEqual(["EpicLoot/b.json", "mod.cfg", "server.cfg"]);
  fireEvent.click(await screen.findByText("Untick all"));
  expect(screen.getByText(/0 settings files/)).toBeTruthy();
});
test("canceling the save dialog writes nothing, and a failure stays visible", async () => {
  vi.mocked(save).mockResolvedValueOnce(null);
  render(<ShareProfile profile={profile} onClose={onClose} />);
  await screen.findByText("Settings can hold private things");
  fireEvent.click(screen.getByText("Save file…"));
  await waitFor(() => expect(save).toHaveBeenCalled());
  expect(exportProfile).not.toHaveBeenCalled();
  vi.mocked(exportProfile).mockRejectedValueOnce("disk full");
  fireEvent.click(screen.getByText("Save file…"));
  expect((await screen.findByRole("alert")).textContent).toContain("disk full");
  expect(onClose).not.toHaveBeenCalled();
});
test("a code is only made after agreeing to the upload", async () => {
  vi.mocked(confirm).mockResolvedValueOnce(false).mockResolvedValue(true);
  vi.mocked(createProfileCode).mockResolvedValue("01234567-89ab-cdef-0123-456789abcdef");
  render(<ShareProfile profile={profile} onClose={onClose} />);
  await screen.findByText("Settings can hold private things");
  fireEvent.click(screen.getByText("Make a code…"));
  await waitFor(() => expect(confirm).toHaveBeenCalledTimes(1));
  expect(createProfileCode).not.toHaveBeenCalled();
  fireEvent.click(screen.getByText("Make a code…"));
  await screen.findByText("01234567-89ab-cdef-0123-456789abcdef");
  expect(createProfileCode).toHaveBeenCalledWith("Viking night", ["EpicLoot/a.json", "EpicLoot/b.json", "mod.cfg"]);
});
