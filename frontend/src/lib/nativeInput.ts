import { useEffect, useRef } from "react";
import type { RefObject } from "react";

/**
 * Attaches native DOM `input` and `change` listeners so React 19 controlled
 * inputs respond reliably to both real typing and synthetic WebDriver events
 * that mutate `el.value` directly before dispatching `input`/`change`.
 */
export function useNativeInput<
  T extends HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement,
>(ref: RefObject<T | null>, onValue: (value: string) => void): void {
  const cbRef = useRef(onValue);
  useEffect(() => {
    cbRef.current = onValue;
  }, [onValue]);

  useEffect(() => {
    const el = ref.current;
    if (!el) {
      return;
    }
    const handler = () => {
      cbRef.current(el.value);
    };
    el.addEventListener("input", handler);
    el.addEventListener("change", handler);
    return () => {
      el.removeEventListener("input", handler);
      el.removeEventListener("change", handler);
    };
  }, [ref]);
}
