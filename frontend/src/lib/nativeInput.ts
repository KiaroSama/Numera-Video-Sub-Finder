import { useCallback, useEffect, useRef } from "react";

type NativeInputEvent = "input" | "change";

export interface NativeInputOptions<T extends HTMLElement = HTMLElement> {
  events?: ReadonlyArray<NativeInputEvent>;
  onNode?: (node: T | null) => void;
}

const DEFAULT_EVENTS: ReadonlyArray<NativeInputEvent> = ["input", "change"];

/**
 * Returns a stable callback ref that attaches native DOM `input` and/or `change`
 * listeners whenever the target element mounts or unmounts. Works reliably on
 * conditionally rendered controls (popovers, modals, selects) and ensures React 19
 * receives synthetic WebDriver mutations that set `el.value` directly before
 * dispatching events.
 */
export function useNativeInput<
  T extends HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement,
>(
  onValue: (value: string, el: T) => void,
  options?: NativeInputOptions<T>,
): (node: T | null) => void {
  const cbRef = useRef(onValue);
  const onNodeRef = useRef(options?.onNode);
  const eventsRef = useRef<ReadonlyArray<NativeInputEvent>>(options?.events ?? DEFAULT_EVENTS);
  const cleanupRef = useRef<(() => void) | null>(null);

  useEffect(() => {
    cbRef.current = onValue;
  }, [onValue]);

  useEffect(() => {
    onNodeRef.current = options?.onNode;
  }, [options?.onNode]);

  useEffect(() => {
    eventsRef.current = options?.events ?? DEFAULT_EVENTS;
  }, [options?.events]);

  useEffect(() => {
    return () => {
      cleanupRef.current?.();
      cleanupRef.current = null;
    };
  }, []);

  return useCallback((node: T | null) => {
    cleanupRef.current?.();
    cleanupRef.current = null;
    onNodeRef.current?.(node);
    if (!node) {
      return;
    }
    const events = [...eventsRef.current];
    const handler = () => {
      cbRef.current(node.value, node);
    };
    for (const evt of events) {
      node.addEventListener(evt, handler);
    }
    cleanupRef.current = () => {
      for (const evt of events) {
        node.removeEventListener(evt, handler);
      }
    };
  }, []);
}
