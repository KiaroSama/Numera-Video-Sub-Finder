"use client";

import { ChevronDown, Search } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { useNativeInput } from "@/lib/nativeInput";
import { useModalsStore } from "@/store/modalsStore";

export interface SelectOption {
  value: string;
  label: string;
  meta?: string;
}

interface CustomSelectProps {
  id?: string;
  triggerId?: string;
  searchId?: string;
  resultsId?: string;
  optionIdPrefix?: string;
  value: string;
  options: ReadonlyArray<SelectOption>;
  onChange: (value: string) => void;
  searchable?: boolean;
  placeholder?: string;
  ariaLabel?: string;
  className?: string;
  dropdownWidth?: string;
  align?: "left" | "right";
}

export function CustomSelect({
  id,
  triggerId,
  searchId,
  resultsId,
  optionIdPrefix,
  value,
  options,
  onChange,
  searchable = false,
  placeholder = "Select...",
  ariaLabel,
  className = "",
  dropdownWidth = "min-w-[180px]",
  align = "left",
}: CustomSelectProps) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const rootRef = useRef<HTMLDivElement>(null);
  const searchRef = useRef<HTMLInputElement>(null);
  const pushPopover = useModalsStore((s) => s.pushPopover);
  const popPopover = useModalsStore((s) => s.popPopover);

  const searchNativeRef = useNativeInput<HTMLInputElement>((val) => setQuery(val), {
    onNode: (node) => {
      searchRef.current = node;
    },
  });
  const selectNativeRef = useNativeInput<HTMLSelectElement>((val) => {
    if (options.some((o) => o.value === val)) {
      onChange(val);
    }
  });

  useEffect(() => {
    if (!open) {
      return;
    }
    pushPopover();
    if (searchable) {
      requestAnimationFrame(() => searchRef.current?.focus());
    }
    const onDown = (e: MouseEvent) => {
      if (rootRef.current && !rootRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setOpen(false);
      }
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      popPopover();
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [open, searchable, pushPopover, popPopover]);

  const current = useMemo(() => options.find((o) => o.value === value), [options, value]);
  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) {
      return options;
    }
    return options.filter(
      (o) =>
        o.label.toLowerCase().includes(q) ||
        o.value.toLowerCase().includes(q) ||
        (o.meta?.toLowerCase().includes(q) ?? false),
    );
  }, [options, query]);

  return (
    <div
      id={!searchable && id ? `${id}-wrap` : id}
      data-value={value}
      ref={rootRef}
      className={`relative ${className}`}
    >
      {!searchable && id && (
        <select
          id={id}
          ref={selectNativeRef}
          aria-label={ariaLabel ?? id}
          value={value}
          onChange={(e) => onChange(e.target.value)}
          tabIndex={-1}
          className="sr-only"
        >
          {options.map((opt) => (
            <option key={opt.value} value={opt.value}>
              {opt.label}
            </option>
          ))}
        </select>
      )}
      <button
        id={triggerId}
        type="button"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-label={ariaLabel}
        onClick={() => {
          setQuery("");
          setOpen((v) => !v);
        }}
        style={{
          background: "var(--input)",
          borderColor: open ? "var(--studio)" : "var(--strong-border)",
          color: "var(--text)",
        }}
        className="flex h-7 w-full items-center justify-between gap-2 rounded border px-2 text-xs transition-colors hover:border-[var(--muted)]"
      >
        <span className="truncate">{current?.label ?? placeholder}</span>
        <ChevronDown className="h-3.5 w-3.5 shrink-0 opacity-70" />
      </button>

      {open && (
        <div
          style={{
            background: "var(--surface)",
            borderColor: "var(--strong-border)",
          }}
          className={`absolute top-full z-50 mt-1 overflow-hidden rounded-md border shadow-2xl ${dropdownWidth} ${align === "right" ? "right-0" : "left-0"}`}
        >
          {searchable && (
            <div
              style={{ borderColor: "var(--border)", background: "var(--chrome)" }}
              className="flex items-center gap-1.5 border-b px-2 py-1.5"
            >
              <Search className="h-3.5 w-3.5 shrink-0 opacity-60" />
              <input
                id={searchId}
                ref={searchNativeRef}
                type="text"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Escape") {
                    e.stopPropagation();
                    setOpen(false);
                  }
                }}
                placeholder="Search..."
                style={{ color: "var(--text)" }}
                className="w-full bg-transparent text-xs outline-none placeholder:text-[var(--muted)]"
              />
            </div>
          )}
          <div
            id={resultsId}
            role="listbox"
            className="max-h-60 overflow-y-auto overscroll-contain py-1"
          >
            {filtered.length === 0 ? (
              <div className="ss-empty px-3 py-2 text-xs text-[var(--muted)]">No matches</div>
            ) : (
              filtered.map((opt) => {
                const active = opt.value === value;
                return (
                  <button
                    key={opt.value}
                    id={optionIdPrefix ? `${optionIdPrefix}${opt.value}` : undefined}
                    type="button"
                    role="option"
                    aria-selected={active}
                    onClick={() => {
                      onChange(opt.value);
                      setOpen(false);
                    }}
                    style={{
                      background: active ? "var(--studio-soft)" : "transparent",
                      color: active ? "var(--text-bright)" : "var(--text)",
                    }}
                    className="flex w-full items-center justify-between gap-2 px-2.5 py-1.5 text-left text-xs transition-colors hover:bg-[var(--surface-2)]"
                  >
                    <span className="truncate font-medium">{opt.label}</span>
                    {opt.meta && (
                      <span className="shrink-0 text-[10px] text-[var(--muted)]">{opt.meta}</span>
                    )}
                  </button>
                );
              })
            )}
          </div>
        </div>
      )}
    </div>
  );
}

interface ZoomControlProps {
  id: string;
  selectValue: string;
  label: string;
  numericPercent: number;
  options: ReadonlyArray<SelectOption>;
  onSelect: (value: string) => void;
  onCommitPercent: (pct: number) => void;
}

/**
 * Custom zoom picker where double-clicking opens an inline numeric input
 * pre-filled with the live numeric percentage (e.g. `100`, never `"fit"`) (#33).
 * Also maintains a synced native `<select>` for keyboard/accessibility/E2E compatibility.
 */
export function ZoomControl({
  id,
  selectValue,
  label,
  numericPercent,
  options,
  onSelect,
  onCommitPercent,
}: ZoomControlProps) {
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState("");
  const [open, setOpen] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const rootRef = useRef<HTMLDivElement>(null);
  const pushPopover = useModalsStore((s) => s.pushPopover);
  const popPopover = useModalsStore((s) => s.popPopover);

  const selectNativeRef = useNativeInput<HTMLSelectElement>((val) => onSelect(val));

  useEffect(() => {
    if (!open) {
      return;
    }
    pushPopover();
    const onDown = (e: MouseEvent) => {
      if (rootRef.current && !rootRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setOpen(false);
      }
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      popPopover();
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [open, pushPopover, popPopover]);

  useEffect(() => {
    if (editing) {
      requestAnimationFrame(() => {
        inputRef.current?.focus();
        inputRef.current?.select();
      });
    }
  }, [editing]);

  const beginEdit = () => {
    setOpen(false);
    const rounded = Math.max(1, Math.min(10_000, Math.round(numericPercent || 100)));
    setDraft(String(rounded));
    setEditing(true);
  };

  const commit = () => {
    setEditing(false);
    const parsed = Number.parseFloat(draft.replaceAll("%", "").trim());
    if (Number.isFinite(parsed) && parsed >= 1 && parsed <= 10_000) {
      onCommitPercent(parsed);
    }
  };

  const allValues = useMemo(() => {
    const vals = new Set(options.map((o) => o.value));
    if (selectValue && !vals.has(selectValue)) {
      return [{ value: selectValue, label: `${selectValue}%` }, ...options];
    }
    return options;
  }, [options, selectValue]);

  return (
    <div ref={rootRef} className="relative flex items-center">
      <select
        id={id}
        ref={selectNativeRef}
        aria-label="Preview zoom"
        value={selectValue}
        onChange={(e) => onSelect(e.target.value)}
        tabIndex={-1}
        className="sr-only"
      >
        {allValues.map((opt) => (
          <option key={opt.value} value={opt.value}>
            {opt.label}
          </option>
        ))}
        {!allValues.some((o) => o.value === "1") && <option value="1">1%</option>}
        {!allValues.some((o) => o.value === "10000") && <option value="10000">10000%</option>}
      </select>

      {editing ? (
        <input
          id={`${id}-input`}
          ref={inputRef}
          type="text"
          inputMode="numeric"
          value={draft}
          aria-label="Zoom percentage"
          onChange={(e) => setDraft(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              commit();
            }
            if (e.key === "Escape") {
              setEditing(false);
            }
          }}
          style={{
            background: "var(--input)",
            borderColor: "var(--studio)",
            color: "var(--text-bright)",
          }}
          className="num-tabular h-6 w-[74px] rounded border px-1.5 text-center text-xs outline-none"
        />
      ) : (
        <button
          id={`${id}-trigger`}
          type="button"
          aria-haspopup="listbox"
          aria-expanded={open}
          onDoubleClick={(e) => {
            e.preventDefault();
            beginEdit();
          }}
          onClick={() => setOpen((v) => !v)}
          style={{
            background: "var(--input)",
            borderColor: open ? "var(--studio)" : "var(--strong-border)",
            color: "var(--text)",
          }}
          className="num-tabular flex h-6 min-w-[78px] items-center justify-between gap-1 rounded border px-2 text-xs hover:border-[var(--muted)]"
        >
          <span>{label}</span>
          <ChevronDown className="h-3 w-3 shrink-0 opacity-70" />
        </button>
      )}

      {open && !editing && (
        <div
          role="listbox"
          style={{ background: "var(--surface)", borderColor: "var(--strong-border)" }}
          className="absolute bottom-full right-0 z-50 mb-1 min-w-[100px] overflow-hidden rounded-md border py-1 shadow-2xl"
        >
          {options.map((opt) => (
            <button
              key={opt.value}
              type="button"
              role="option"
              aria-selected={opt.value === selectValue}
              onClick={() => {
                onSelect(opt.value);
                setOpen(false);
              }}
              style={{ color: "var(--text)" }}
              className="num-tabular flex w-full items-center px-2.5 py-1 text-left text-xs hover:bg-[var(--surface-2)]"
            >
              {opt.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
