"use client";

import { useCallback, useEffect, useRef } from "react";
import { api, decodeBinaryFrame, isTauriAvailable } from "@/lib/ipc";
import type { DestinationGrant, SourceGrant } from "@/lib/types";
import { useStudioStore } from "@/store/studioStore";

export interface SeekOptions {
  initial?: boolean;
  playback?: boolean;
}

interface QueuedSeek {
  ms: number;
  step: number;
  sourceToken: string;
  gen: number;
  initial: boolean;
  playback: boolean;
}

/**
 * Single-owner serialized preview decoder & wall-clock playback controller.
 * Guarantees at most ONE in-flight `preview_transport` / `preview_initial_frame`
 * call across the entire app, revokes superseded/stale blob URLs exactly once,
 * and never lets an earlier source publish over a newly admitted source.
 */
export function usePreviewController() {
  const source = useStudioStore((s) => s.source);
  const isPlaying = useStudioStore((s) => s.isPlaying);
  const playbackRate = useStudioStore((s) => s.playbackRate);

  const seekInFlight = useRef(false);
  const queuedSeek = useRef<QueuedSeek | null>(null);
  const previewGenRef = useRef(0);

  const performSeek = useCallback(async (targetMs: number, step = 0, opts?: SeekOptions) => {
    const state = useStudioStore.getState();
    const src = state.source;
    if (!src || !isTauriAvailable()) {
      return;
    }
    const req: QueuedSeek = {
      ms: targetMs,
      step,
      sourceToken: src.token,
      gen: previewGenRef.current,
      initial: Boolean(opts?.initial),
      playback: Boolean(opts?.playback),
    };
    if (seekInFlight.current) {
      queuedSeek.current = req;
      return;
    }
    seekInFlight.current = true;
    state.setPreviewBusy(true);
    let current: QueuedSeek | null = req;
    try {
      while (current) {
        const {
          ms,
          step: curStep,
          sourceToken: curToken,
          gen: curGen,
          initial,
          playback,
        } = current;
        current = null;
        const s = useStudioStore.getState();
        if (s.source && s.source.token === curToken && previewGenRef.current === curGen) {
          let resolvedMs = ms;
          if (initial) {
            resolvedMs = await api.previewInitialFrame(curToken).catch(() => 0);
          }
          if (
            previewGenRef.current === curGen &&
            useStudioStore.getState().source?.token === curToken
          ) {
            try {
              const latest = useStudioStore.getState();
              if (latest.wgpu.active) {
                const reply = await api.previewTransportWgpu(
                  curToken,
                  Math.max(0, Math.round(resolvedMs)),
                  curStep,
                );
                if (
                  previewGenRef.current === curGen &&
                  useStudioStore.getState().source?.token === curToken
                ) {
                  const curState = useStudioStore.getState();
                  curState.setDisplayedTimeMs(reply.time_ms);
                  if (!playback) {
                    curState.setCurrentTimeMs(reply.time_ms);
                  }
                }
              } else {
                const buf = await api.previewTransportRaw(
                  curToken,
                  Math.max(0, Math.round(resolvedMs)),
                  curStep,
                  curStep !== 0 || playback,
                );
                const pkt = decodeBinaryFrame(buf);
                if (
                  previewGenRef.current !== curGen ||
                  useStudioStore.getState().source?.token !== curToken
                ) {
                  if (pkt.url.startsWith("blob:")) {
                    URL.revokeObjectURL(pkt.url);
                  }
                } else {
                  const curState = useStudioStore.getState();
                  curState.setFrame(pkt.url, 0, 0);
                  curState.setDisplayedTimeMs(pkt.timeMs);
                  if (pkt.durationMs > 0) {
                    curState.setFrameDurationMs(pkt.durationMs);
                  }
                  if (!playback) {
                    curState.setCurrentTimeMs(pkt.timeMs);
                  }
                }
              }
            } catch {
              // Transient preview decode cancellation during fast scrub or source switch.
            }
          }
        }
        const pending = queuedSeek.current;
        queuedSeek.current = null;
        if (pending) {
          current = pending;
        }
      }
    } finally {
      seekInFlight.current = false;
      queuedSeek.current = null;
      useStudioStore.getState().setPreviewBusy(false);
    }
  }, []);

  const admitSource = useCallback(
    (grant: SourceGrant, output: DestinationGrant | null, raw: boolean, deferPreview = false) => {
      previewGenRef.current += 1;
      queuedSeek.current = null;
      const st = useStudioStore.getState();
      st.admitSourceState(grant, output, raw);
      st.setAdmitting(false);
      if (!deferPreview) {
        st.setRoute("Extract");
        void performSeek(0, 0, { initial: true });
      }
    },
    [performSeek],
  );

  // Wall-clock playback loop preserving play state smoothly across CTI seeks.
  useEffect(() => {
    if (!isPlaying || !source) {
      return;
    }
    const playOriginMs = useStudioStore.getState().currentTimeMs;
    const playStartPerf = performance.now();
    let timer = 0;
    let cancelled = false;
    const tick = (now: number) => {
      if (cancelled) {
        return;
      }
      const st = useStudioStore.getState();
      const dur = source.media.duration_ms ?? playOriginMs + 1000;
      const lastFrameMs = Math.max(0, dur - st.frameDurationMs);
      const elapsedTarget = playOriginMs + Math.max(0, now - playStartPerf) * playbackRate;
      if (elapsedTarget >= lastFrameMs) {
        st.setPlaying(false);
        st.setCurrentTimeMs(lastFrameMs);
        void performSeek(lastFrameMs, 0);
        return;
      }
      const rounded = Math.round(elapsedTarget);
      st.setCurrentTimeMs(rounded);
      void performSeek(rounded, 2, { playback: true });
      timer = requestAnimationFrame(tick);
    };
    timer = requestAnimationFrame(tick);
    return () => {
      cancelled = true;
      cancelAnimationFrame(timer);
    };
  }, [isPlaying, source, playbackRate, performSeek]);

  const togglePlay = useCallback(() => {
    const st = useStudioStore.getState();
    const dur = st.source?.media.duration_ms ?? 0;
    const lastFrameMs = dur > 0 ? Math.max(0, dur - st.frameDurationMs) : 0;
    if (st.isPlaying) {
      st.setPlaying(false);
      const settleMs = Math.min(lastFrameMs || st.currentTimeMs, Math.round(st.currentTimeMs));
      void performSeek(settleMs, 0);
      return;
    }
    if (dur > 0 && st.currentTimeMs >= lastFrameMs) {
      st.setCurrentTimeMs(0);
      st.setPlaying(true);
      void performSeek(0, 2, { playback: true });
      return;
    }
    st.setPlaying(true);
  }, [performSeek]);

  const stop = useCallback(() => {
    useStudioStore.getState().setPlaying(false);
    void performSeek(0, 0);
  }, [performSeek]);

  const manualSeek = useCallback(
    (ms: number) => {
      useStudioStore.getState().setPlaying(false);
      void performSeek(ms, 0);
    },
    [performSeek],
  );

  return { performSeek, admitSource, togglePlay, stop, manualSeek };
}
