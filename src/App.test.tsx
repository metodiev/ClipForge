// @vitest-environment jsdom
import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";

import { invokeMock } from "./lib/mock-backend";

// The App is rendered against the in-memory mock backend through the real
// `backend.ts` wrapper, so this exercises the IPC contract end to end.
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (command: string, args?: Record<string, unknown>) => invokeMock(command, args ?? {}),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async () => () => {},
}));

import App from "./App";

beforeAll(() => {
  Object.defineProperty(window, "__TAURI_INTERNALS__", { value: {}, configurable: true });
  Object.defineProperty(window, "matchMedia", {
    configurable: true,
    value: () => ({
      matches: false,
      addEventListener: () => {},
      removeEventListener: () => {},
    }),
  });
  Element.prototype.scrollIntoView = vi.fn();
  window.confirm = () => true;
});

afterEach(cleanup);

async function renderApp() {
  render(<App />);
  // Wait for the first page and the sidebar statistics.
  await waitFor(() => expect(screen.getByRole("list", { name: "Clipboard history" })).toBeTruthy());
  return screen.getByRole("list", { name: "Clipboard history" });
}

function selectedRow(): HTMLElement | null {
  const pressed = document.querySelector('[aria-pressed="true"][data-entry-id]');
  return pressed as HTMLElement | null;
}

describe("App", () => {
  it("renders captured entries with categories and day groups", async () => {
    const list = await renderApp();
    const rows = within(list).getAllByRole("button");
    expect(rows.length).toBeGreaterThan(5);
    expect(screen.getByText("Today")).toBeTruthy();
    // Sidebar statistics come from history_stats.
    expect(screen.getByRole("button", { name: /All items/ })).toBeTruthy();
  });

  it("navigates with the arrow keys and copies the selected entry with Enter", async () => {
    const user = userEvent.setup();
    await renderApp();
    // The first row becomes selected after the feed resolves.
    await waitFor(() => expect(selectedRow()).not.toBeNull());
    const firstId = Number(selectedRow()!.dataset.entryId);

    await user.keyboard("{ArrowDown}");
    await waitFor(() => expect(selectedRow()!.dataset.entryId).not.toBe(String(firstId)));

    await user.keyboard("{Enter}");
    expect(await screen.findByRole("status")).toHaveProperty(
      "textContent",
      "Copied to clipboard",
    );
  });

  it("filters the list as you type and clears with Escape", async () => {
    const user = userEvent.setup();
    await renderApp();
    const search = screen.getByRole("searchbox", { name: "Search clipboard history" });
    await user.type(search, "tauri");
    await waitFor(() => expect(screen.getAllByText(/tauri/i).length).toBeGreaterThan(0));
    await waitFor(() => {
      const rows = document.querySelectorAll("[data-entry-id]");
      expect(rows.length).toBe(1);
    });

    await user.keyboard("{Escape}");
    await waitFor(() => expect((search as HTMLInputElement).value).toBe(""));
    await waitFor(() =>
      expect(document.querySelectorAll("[data-entry-id]").length).toBeGreaterThan(5),
    );
  });

  it("switches to the pinned view and shows only pinned entries", async () => {
    const user = userEvent.setup();
    await renderApp();
    await user.click(screen.getByRole("button", { name: /Pinned/ }));
    await waitFor(() => {
      const rows = [...document.querySelectorAll<HTMLElement>("[data-entry-id]")];
      expect(rows.length).toBe(1);
      expect(within(rows[0]).getByLabelText("Pinned")).toBeTruthy();
    });
    expect(screen.getByRole("heading", { name: "Pinned" })).toBeTruthy();
  });

  it("deletes the selected entry with the Delete key", async () => {
    const user = userEvent.setup();
    await renderApp();
    const before = document.querySelectorAll("[data-entry-id]").length;
    await user.keyboard("{Delete}");
    expect(await screen.findByRole("status")).toHaveProperty("textContent", "Entry deleted");
    await waitFor(() =>
      expect(document.querySelectorAll("[data-entry-id]").length).toBe(before - 1),
    );
  });

  it("opens settings and shows loaded values", async () => {
    const user = userEvent.setup();
    await renderApp();
    await user.click(screen.getByRole("button", { name: /Settings/ }));
    const dialog = await screen.findByRole("dialog", { name: "Settings" });
    expect(within(dialog).getByText("Capture")).toBeTruthy();
    expect((within(dialog).getByLabelText("Maximum entries") as HTMLInputElement).value).toBe("500");
  });

  it("creates a collection from the sidebar and lists it", async () => {
    const user = userEvent.setup();
    await renderApp();
    await user.click(screen.getByRole("button", { name: "New collection" }));
    await user.type(screen.getByLabelText("Collection name"), "Recipes");
    await user.click(screen.getByRole("button", { name: "Create collection" }));
    // It appears both in the sidebar and in the preview panel's collection list.
    await waitFor(() => expect(screen.getAllByText("Recipes").length).toBeGreaterThan(0));
    expect(await screen.findByRole("status")).toHaveProperty("textContent", "Created “Recipes”");
  });
});
