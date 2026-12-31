import { useState } from "react";
import { afterEach, expect, test } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import SidePanel from "./SidePanel";
afterEach(cleanup);

function Page({ busy = false }: { busy?: boolean }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button onClick={() => setOpen(true)}>Open</button>
      {open && (
        <SidePanel title="Panel" busy={busy} onClose={() => setOpen(false)} footer={<button>Last</button>}>
          <ul tabIndex={0} aria-label="List" />
        </SidePanel>
      )}
    </>
  );
}
const open = () => { const button = screen.getByText("Open"); button.focus(); fireEvent.click(button); return button; };

test("the keyboard stays in the panel, and Escape returns to the button that opened it", () => {
  render(<Page />);
  const button = open();
  screen.getByText("Last").focus();
  fireEvent.keyDown(document.activeElement!, { key: "Tab" });
  expect(document.activeElement).toBe(screen.getByLabelText("Close"));
  fireEvent.keyDown(document.activeElement!, { key: "Tab", shiftKey: true });
  expect(document.activeElement).toBe(screen.getByText("Last"));
  // A scrolling list is a stop too: Tab goes on from it instead of starting over.
  screen.getByLabelText("List").focus();
  expect(fireEvent.keyDown(document.activeElement!, { key: "Tab" })).toBe(true);
  fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(document.activeElement).toBe(button);
});

test("Escape does not close a panel that is still working", () => {
  render(<Page busy />);
  open();
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(screen.getByRole("dialog")).toBeTruthy();
});
