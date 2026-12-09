import { afterEach, expect, test, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import Sidebar from "./Sidebar";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("../profiles/ProfileSelector", () => ({ default: () => null }));
afterEach(() => { cleanup(); vi.clearAllMocks(); });

const answer = (appleSilicon: boolean) => (command: string) =>
  Promise.resolve(command === "native_launch_available" ? appleSilicon : undefined);

test("Apple Silicon gets a no-Rosetta launch next to the Rosetta one", async () => {
  vi.mocked(invoke).mockImplementation(answer(true) as typeof invoke);
  render(<Sidebar />);
  fireEvent.click(await screen.findByRole("button", { name: /Play Modded \(no Rosetta\)/ }));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("launch_modded", { native: true }));
  fireEvent.click(screen.getByRole("button", { name: /^Play Modded$/ }));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("launch_modded", { native: false }));
});

test("Intel Macs only see the regular launch", async () => {
  vi.mocked(invoke).mockImplementation(answer(false) as typeof invoke);
  render(<Sidebar />);
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("native_launch_available"));
  expect(screen.queryByRole("button", { name: /no Rosetta/ })).toBeNull();
  expect(screen.getByRole("button", { name: /^Play Modded$/ })).toBeTruthy();
});
