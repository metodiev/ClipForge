// @vitest-environment jsdom
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { Settings } from "../lib/types";

const SETTINGS: Settings = {
  monitoring_enabled: true,
  history_limit: 500,
  retention_days: null,
  store_images: true,
  capture_html: true,
  start_at_login: false,
  minimize_to_tray: true,
  theme: "system",
  sensitive_policy: "flag",
  poll_interval_ms: 500,
  max_image_bytes: 8 * 1024 * 1024,
  max_text_bytes: 1024 * 1024,
  global_shortcut: "CmdOrCtrl+Shift+V",
};

const backend = vi.hoisted(() => ({
  loadSettings: vi.fn(),
  saveSettings: vi.fn(),
  listExcludedApps: vi.fn(),
  addExcludedApp: vi.fn(),
  removeExcludedApp: vi.fn(),
}));

vi.mock("../lib/backend", () => backend);

import { SettingsDialog } from "./SettingsDialog";

beforeEach(() => {
  backend.loadSettings.mockResolvedValue({ ...SETTINGS });
  backend.saveSettings.mockResolvedValue({ warnings: [] });
  backend.listExcludedApps.mockResolvedValue([
    { id: 1, match_kind: "bundle_id" as const, pattern: "com.1password.1password" },
  ]);
  backend.addExcludedApp.mockResolvedValue(true);
  backend.removeExcludedApp.mockResolvedValue(true);
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

function renderDialog(onSaved = vi.fn(), onClose = vi.fn()) {
  render(
    <SettingsDialog
      open
      theme="system"
      onThemeChange={vi.fn()}
      onClose={onClose}
      onSaved={onSaved}
    />,
  );
  return { onSaved, onClose };
}

describe("SettingsDialog", () => {
  it("loads settings and existing exclusions", async () => {
    renderDialog();
    const limit = (await screen.findByLabelText("Maximum entries")) as HTMLInputElement;
    expect(limit.value).toBe("500");
    expect(await screen.findByText("com.1password.1password")).toBeTruthy();
  });

  it("saves edited values as a full settings payload", async () => {
    const user = userEvent.setup();
    const { onSaved, onClose } = renderDialog();
    const history = await screen.findByLabelText("Maximum entries");
    await user.clear(history);
    await user.type(history, "1234");
    await user.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => expect(backend.saveSettings).toHaveBeenCalledTimes(1));
    const saved = backend.saveSettings.mock.calls[0][0] as Settings;
    expect(saved.history_limit).toBe(1234);
    expect(saved.retention_days).toBeNull();
    expect(saved.theme).toBe("system");
    expect(onSaved).toHaveBeenCalledWith(saved, []);
    expect(onClose).toHaveBeenCalled();
  });

  it("converts a finite retention period into days", async () => {
    const user = userEvent.setup();
    renderDialog();
    const forever = await screen.findByRole("checkbox", { name: "Keep forever" });
    expect((forever as HTMLInputElement).checked).toBe(true);

    await user.click(forever);
    const days = screen.getByLabelText("Keep for (days)") as HTMLInputElement;
    await user.clear(days);
    await user.type(days, "14");
    await user.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => expect(backend.saveSettings).toHaveBeenCalled());
    expect((backend.saveSettings.mock.calls[0][0] as Settings).retention_days).toBe(14);
  });

  it("blocks saving and explains invalid input", async () => {
    const user = userEvent.setup();
    renderDialog();
    const limit = await screen.findByLabelText("Maximum entries");
    await user.clear(limit);
    await user.type(limit, "5");
    await user.click(screen.getByRole("button", { name: "Save" }));

    expect(await screen.findByText(/Must be between 10/)).toBeTruthy();
    expect(backend.saveSettings).not.toHaveBeenCalled();
  });

  it("saves an unchecked monitoring toggle", async () => {
    const user = userEvent.setup();
    renderDialog();
    await user.click(await screen.findByRole("checkbox", { name: "Monitor the clipboard" }));
    await user.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => expect(backend.saveSettings).toHaveBeenCalled());
    const saved = backend.saveSettings.mock.calls[0][0] as Settings;
    expect(saved.monitoring_enabled).toBe(false);
  });

  it("adds and removes exclusions through the backend", async () => {
    const user = userEvent.setup();
    renderDialog();
    const pattern = await screen.findByLabelText("Exclusion pattern");
    await user.type(pattern, "KeePass.exe");
    backend.listExcludedApps.mockResolvedValue([
      { id: 1, match_kind: "bundle_id" as const, pattern: "com.1password.1password" },
      { id: 2, match_kind: "exe_name" as const, pattern: "KeePass.exe" },
    ]);
    await user.click(screen.getByRole("button", { name: "Add" }));

    await waitFor(() =>
      expect(backend.addExcludedApp).toHaveBeenCalledWith("bundle_id", "KeePass.exe"),
    );
    expect(await screen.findByText("KeePass.exe")).toBeTruthy();

    await user.click(
      screen.getByRole("button", { name: "Remove exclusion com.1password.1password" }),
    );
    await waitFor(() => expect(backend.removeExcludedApp).toHaveBeenCalled());
  });

  it("surfaces OS warnings while still reporting the save", async () => {
    const user = userEvent.setup();
    backend.saveSettings.mockResolvedValue({
      warnings: ['the system refused the shortcut "Super+Q": already in use'],
    });
    const { onSaved } = renderDialog();
    await screen.findByLabelText("Maximum entries");
    await user.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => expect(onSaved).toHaveBeenCalledTimes(1));
    const [saved, warnings] = onSaved.mock.calls[0];
    expect((saved as Settings).history_limit).toBe(500);
    expect(warnings).toEqual(['the system refused the shortcut "Super+Q": already in use']);
  });

  it("records a new global shortcut", async () => {
    const user = userEvent.setup();
    renderDialog();
    const recorder = await screen.findByRole("button", { name: "Change global shortcut" });
    await user.click(recorder);
    await user.keyboard("{Control>}{Shift>}k{/Shift}{/Control}");
    expect(screen.getByRole("button", { name: "Change global shortcut" }).textContent).toBe(
      "Ctrl+Shift+K",
    );

    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(backend.saveSettings).toHaveBeenCalled());
    const saved = backend.saveSettings.mock.calls[0][0] as Settings;
    expect(saved.global_shortcut).toBe("Ctrl+Shift+K");
  });

  it("explains why a bare key cannot be used as a shortcut", async () => {
    const user = userEvent.setup();
    renderDialog();
    await user.click(await screen.findByRole("button", { name: "Change global shortcut" }));
    await user.keyboard("k");
    expect(await screen.findByText(/at least one modifier/)).toBeTruthy();
  });

  it("saves the tray and autostart preferences", async () => {
    const user = userEvent.setup();
    renderDialog();
    await user.click(
      await screen.findByRole("checkbox", {
        name: "Keep running in the tray when the window is closed",
      }),
    );
    await user.click(
      screen.getByRole("checkbox", { name: /Start ClipForge when I log in/ }),
    );
    await user.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => expect(backend.saveSettings).toHaveBeenCalled());
    const saved = backend.saveSettings.mock.calls[0][0] as Settings;
    expect(saved.minimize_to_tray).toBe(false);
    expect(saved.start_at_login).toBe(true);
  });

  it("reports load failures without crashing", async () => {
    backend.loadSettings.mockRejectedValue(new Error("database is locked"));
    renderDialog();
    expect(await screen.findByText(/database is locked/)).toBeTruthy();
  });
});
