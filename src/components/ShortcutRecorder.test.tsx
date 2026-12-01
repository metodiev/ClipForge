// @vitest-environment jsdom
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import { ShortcutRecorder } from "./ShortcutRecorder";

afterEach(cleanup);

describe("ShortcutRecorder", () => {
  it("shows the current accelerator formatted for the platform", () => {
    render(<ShortcutRecorder value="CmdOrCtrl+Shift+V" onChange={vi.fn()} />);
    const button = screen.getByRole("button", { name: "Change global shortcut" });
    expect(button.textContent).not.toBe("");
    expect(button.getAttribute("aria-pressed")).toBe("false");
  });

  it("records a combination and closes the recording state", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<ShortcutRecorder value="Ctrl+Shift+V" onChange={onChange} />);
    await user.click(screen.getByRole("button", { name: "Change global shortcut" }));
    expect(screen.getByRole("button", { name: "Change global shortcut" }).getAttribute("aria-pressed")).toBe("true");

    await user.keyboard("{Alt>}p{/Alt}");
    expect(onChange).toHaveBeenCalledWith("Alt+P");
    expect(screen.getByRole("button", { name: "Change global shortcut" }).getAttribute("aria-pressed")).toBe("false");
  });

  it("cancels with Escape without changing the value", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<ShortcutRecorder value="Ctrl+Shift+V" onChange={onChange} />);
    await user.click(screen.getByRole("button", { name: "Change global shortcut" }));
    await user.keyboard("{Escape}");
    expect(onChange).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Change global shortcut" }).getAttribute("aria-pressed")).toBe("false");
  });

  it("keeps recording and explains a bare key", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<ShortcutRecorder value="Ctrl+Shift+V" onChange={onChange} />);
    await user.click(screen.getByRole("button", { name: "Change global shortcut" }));
    await user.keyboard("k");
    expect(onChange).not.toHaveBeenCalled();
    expect(await screen.findByRole("alert")).toHaveProperty(
      "textContent",
      expect.stringContaining("at least one modifier"),
    );
  });
});
