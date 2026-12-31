import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { getAgentSetup, installAgentSkill } from "../../lib/tauri";
import AgentSettings from "./AgentSettings";
vi.mock("../../lib/tauri", () => ({ getAgentSetup: vi.fn(), installAgentSkill: vi.fn() }));
const setup = { command: "/Applications/Macheim.app/Contents/MacOS/macheim-cli", claude: false, codex: true };
beforeEach(() => vi.clearAllMocks());
afterEach(cleanup);
test("adds the skill to one agent and copies the tool's path in quotes", async () => {
  vi.mocked(getAgentSetup).mockResolvedValueOnce(setup).mockResolvedValue({ ...setup, claude: true });
  const writeText = vi.fn().mockResolvedValue(undefined);
  vi.stubGlobal("navigator", { clipboard: { writeText } });
  render(<AgentSettings />);
  expect(((await screen.findByText("Codex knows Macheim")) as HTMLButtonElement).disabled).toBe(true);
  fireEvent.click(screen.getByText("Add to Claude Code"));
  await screen.findByText("Claude Code knows Macheim");
  expect(installAgentSkill).toHaveBeenCalledWith("claude");
  fireEvent.click(screen.getByRole("button", { name: /Copy: The tool/ }));
  await screen.findByText("Copied");
  expect(writeText).toHaveBeenCalledWith(`"${setup.command}" --help`);
  vi.unstubAllGlobals();
});
test("stays away when the app has no command line tool", async () => {
  vi.mocked(getAgentSetup).mockRejectedValue("none");
  const { container } = render(<AgentSettings />);
  await Promise.resolve();
  expect(container.innerHTML).toBe("");
});
