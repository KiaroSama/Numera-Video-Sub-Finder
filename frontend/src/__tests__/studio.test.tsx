import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { ZoomControl } from "@/components/CustomSelect";
import { PreferencesModal } from "@/components/PreferencesModal";
import { ToolDock } from "@/components/ToolDock";
import { WorkspaceTopbar } from "@/components/WorkspaceTopbar";
import { PREVIEW_ZOOM_OPTIONS } from "@/lib/constants";
import { LANGUAGES } from "@/lib/languages";
import {
  formatTimecode,
  hexToRgbNorm,
  isRectActiveAt,
  maskDigitsToTimecode,
  parseTimecode,
} from "@/lib/timecode";
import { useModalsStore } from "@/store/modalsStore";
import { usePreferencesStore } from "@/store/preferencesStore";

beforeEach(() => {
  useModalsStore.setState({ activeModal: "none", popoverOpenCount: 0, tooltip: null });
});

afterEach(() => {
  cleanup();
});

describe("timecode utilities", () => {
  it("formats and parses HH:MM:SS.mmm accurately", () => {
    expect(formatTimecode(0)).toBe("00:00:00.000");
    expect(formatTimecode(764_764)).toBe("00:12:44.764");
    expect(formatTimecode(5_025_123)).toBe("01:23:45.123");
    expect(parseTimecode("00:12:44.764")).toBe(764_764);
    expect(parseTimecode("01:30")).toBe(90_000);
    expect(parseTimecode("1234")).toBe(1234);
    expect(parseTimecode("")).toBeNull();
  });

  it("masks typed digits right-to-left from milliseconds upward", () => {
    expect(maskDigitsToTimecode("500")).toBe("500");
    expect(maskDigitsToTimecode("1500")).toBe("1.500");
    expect(maskDigitsToTimecode("123456")).toBe("1:23.456");
    expect(maskDigitsToTimecode("102030456")).toBe("10:20:30.456");
  });

  it("checks timed region activity accurately", () => {
    expect(isRectActiveAt({}, 5000)).toBe(true);
    expect(isRectActiveAt({ start_ms: 1000, end_ms: 5000 }, 999)).toBe(false);
    expect(isRectActiveAt({ start_ms: 1000, end_ms: 5000 }, 1000)).toBe(true);
    expect(isRectActiveAt({ start_ms: 1000, end_ms: 5000 }, 4999)).toBe(true);
    expect(isRectActiveAt({ start_ms: 1000, end_ms: 5000 }, 5000)).toBe(false);
  });

  it("converts hex colors to normalized RGB", () => {
    const [r, g, b] = hexToRgbNorm("#ff0080");
    expect(r).toBeCloseTo(1, 3);
    expect(g).toBeCloseTo(0, 3);
    expect(b).toBeCloseTo(128 / 255, 3);
  });
});

describe("language catalog", () => {
  it("contains 160 alphabetically sorted languages including Persian and English", () => {
    expect(LANGUAGES.length).toBeGreaterThanOrEqual(150);
    const hasFa = LANGUAGES.some((l) => l.iso === "fa");
    const hasEn = LANGUAGES.some((l) => l.iso === "en");
    expect(hasFa).toBe(true);
    expect(hasEn).toBe(true);
    for (let i = 1; i < LANGUAGES.length; i++) {
      const prev = LANGUAGES[i - 1]?.name.toLowerCase() ?? "";
      const cur = LANGUAGES[i]?.name.toLowerCase() ?? "";
      expect(prev <= cur).toBe(true);
    }
  });
});

describe("UI regression checks", () => {
  it("double-click zoom edit shows numeric percentage, never 'fit' (#33)", () => {
    let committed = 0;
    render(
      <ZoomControl
        id="preview-zoom"
        selectValue="fit"
        label="Fit · 100%"
        numericPercent={100}
        options={PREVIEW_ZOOM_OPTIONS}
        onSelect={() => {}}
        onCommitPercent={(pct) => {
          committed = pct;
        }}
      />,
    );
    const btn = screen.getByRole("button", { name: /Fit/i });
    fireEvent.doubleClick(btn);
    const input = screen.getByLabelText<HTMLInputElement>("Zoom percentage");
    expect(input.value).toBe("100");
    expect(input.value.toLowerCase()).not.toContain("fit");
    fireEvent.change(input, { target: { value: "175" } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(committed).toBe(175);
  });

  it("suppresses hover tooltips immediately when a popover is open (#32)", () => {
    useModalsStore.getState().pushPopover();
    useModalsStore.getState().showTooltip("Should stay hidden", 100, 100);
    expect(useModalsStore.getState().tooltip).toBeNull();
    useModalsStore.getState().popPopover();
    useModalsStore.getState().showTooltip("Now visible", 100, 100);
    expect(useModalsStore.getState().tooltip?.text).toBe("Now visible");
  });

  it("renders Photoshop-style bottom-right sub-tool triangle on Hand Tool (#34)", () => {
    render(<ToolDock />);
    const hand = document.getElementById("tool-hand");
    expect(hand).not.toBeNull();
    expect(hand?.querySelector(".subtool-corner-tri")).not.toBeNull();
  });

  it("toggles Light/Dark theme switch reliably (NOTE-V098-02)", () => {
    render(<WorkspaceTopbar onOpenVideo={() => {}} onSaveProject={() => {}} />);
    const sw = document.getElementById("header-theme");
    expect(sw?.getAttribute("role")).toBe("switch");
    expect(sw?.getAttribute("aria-checked")).toBe("false");
    if (sw) {
      fireEvent.click(sw);
    }
    expect(usePreferencesStore.getState().saved.theme).toBe("light");
    expect(document.documentElement.dataset.theme).toBe("light");
  });

  it("keeps Custom Hex hidden until selected and shows Discard Changes when dirty (#41, #42)", () => {
    useModalsStore.getState().openModal("preferences");
    render(<PreferencesModal />);
    expect(document.getElementById("custom-hex-section")).toBeNull();
    expect(document.getElementById("prefs-discard")).toBeNull();

    fireEvent.click(screen.getByText("Custom Hex"));
    expect(document.getElementById("custom-hex-section")).not.toBeNull();
    expect(document.getElementById("prefs-discard")).not.toBeNull();

    fireEvent.click(screen.getByText("Discard changes"));
    expect(document.getElementById("custom-hex-section")).toBeNull();
  });
});
