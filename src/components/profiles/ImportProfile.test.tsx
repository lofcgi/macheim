import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { open } from "@tauri-apps/plugin-dialog";
import { cancelProfileImport, importProfile, previewProfileImport } from "../../lib/tauri";
import type { ProfileImportPreview } from "../../lib/types";
import ImportProfile from "./ImportProfile";
vi.mock("../../lib/tauri", () => ({ cancelProfileImport: vi.fn(async () => undefined), importProfile: vi.fn(), previewProfileImport: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
const preview: ProfileImportPreview = {
  id: 4,
  name: "Viking night 2",
  mods: [
    { full_name: "Team-Mod", version: "1.2.3", enabled: true, keep_version: false, source: "thunderstore", other_source: false },
    { full_name: "Team-Hex", version: "3.0.0", enabled: false, keep_version: true, source: "hexium", other_source: true },
  ],
  unavailable: [{ full_name: "Team-Gone", version: "0.1.0", reason: "not on Thunderstore or Hexium", needed_by: ["Team-Mod"] }],
  manual: ["Handmade"],
  config_files: ["mod.cfg"],
  config_bytes: 2048,
  left_out: [{ path: "evil.dll", reason: "not a settings file type" }],
};
const created = { name: "Friends", description: "", mods: [{} as never], created_at: "", updated_at: "" };
const props = { onClose: vi.fn(), onImported: vi.fn(async () => undefined), onSwitch: vi.fn(async () => undefined) };
beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(open).mockResolvedValue("/tmp/friend.r2z");
  vi.mocked(previewProfileImport).mockResolvedValue(preview);
  vi.mocked(importProfile).mockResolvedValue({ profile: created, config_files: 1, failed: [] });
});
afterEach(cleanup);

test("shows everything first and imports into a new profile only when asked", async () => {
  render(<ImportProfile {...props} />);
  fireEvent.click(screen.getByText("Choose file…"));
  const name = await screen.findByDisplayValue("Viking night 2");
  expect(previewProfileImport).toHaveBeenCalledWith({ path: "/tmp/friend.r2z" });
  expect(importProfile).not.toHaveBeenCalled();
  for (const text of ["1 mod cannot be downloaded", /Team-Gone/, "Needed by Team-Mod", /Handmade/, "from Hexium instead", "off", "version kept", /evil\.dll/]) {
    expect(screen.getByText(text)).toBeTruthy();
  }
  fireEvent.change(name, { target: { value: " Friends " } });
  fireEvent.click(screen.getByLabelText(/Use the settings/));
  fireEvent.click(screen.getByText("Create profile with 2 mods"));
  await screen.findByText(/Created "Friends"/);
  expect(importProfile).toHaveBeenCalledWith(4, "Friends", false);
  expect(props.onImported).toHaveBeenCalled();
  expect(props.onSwitch).not.toHaveBeenCalled();
  expect(screen.getByText("1 mod could not be installed")).toBeTruthy();
  fireEvent.click(screen.getByText("Switch to it now"));
  await waitFor(() => expect(props.onSwitch).toHaveBeenCalledWith("Friends"));
});
test("a profile code is looked up, and going back forgets it", async () => {
  render(<ImportProfile {...props} />);
  fireEvent.change(screen.getByLabelText("Profile code"), { target: { value: " 01234567-89ab-cdef-0123-456789abcdef " } });
  fireEvent.click(screen.getByText("Look up"));
  await screen.findByDisplayValue("Viking night 2");
  expect(previewProfileImport).toHaveBeenCalledWith({ code: "01234567-89ab-cdef-0123-456789abcdef" });
  fireEvent.click(screen.getByText("Back"));
  await waitFor(() => expect(cancelProfileImport).toHaveBeenCalledWith(4));
  expect(screen.getByText("Choose file…")).toBeTruthy();
});
test("a refused file and a failed import say why and can be tried again", async () => {
  vi.mocked(previewProfileImport).mockRejectedValueOnce("it holds an unsafe file path");
  render(<ImportProfile {...props} />);
  fireEvent.click(screen.getByText("Choose file…"));
  expect((await screen.findByRole("alert")).textContent).toContain("unsafe file path");
  fireEvent.click(screen.getByText("Choose file…"));
  await screen.findByDisplayValue("Viking night 2");
  vi.mocked(importProfile).mockRejectedValueOnce("Network error: offline");
  fireEvent.click(screen.getByText("Create profile with 2 mods"));
  expect((await screen.findByRole("alert")).textContent).toContain("offline");
  expect(props.onImported).not.toHaveBeenCalled();
  fireEvent.click(screen.getByText("Create profile with 2 mods"));
  await screen.findByText(/Created "Friends"/);
});
