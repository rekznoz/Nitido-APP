import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef } from "react";
import { useStore } from "./store";

/** Reads at the chosen interval, but not while the window is hidden or minimized. */
export function usePoll<T>(read: () => Promise<T>, receive: (value: T) => void) {
  const seconds = useStore((s) => s.settings.refreshSeconds);
  const fail = useStore((s) => s.fail);
  const latest = useRef({ read, receive });
  latest.current = { read, receive };

  useEffect(() => {
    let active = true;
    let timer: number | undefined;
    const tick = async (first: boolean) => {
      try {
        if (!document.hidden && !(await getCurrentWindow().isMinimized())) {
          const value = await latest.current.read();
          if (!active) return;
          latest.current.receive(value);
        }
      } catch (error) {
        fail(error);
      }
      // Rates need two samples, so the second reading comes quickly.
      if (active) timer = window.setTimeout(() => tick(false), first ? 700 : seconds * 1000);
    };
    tick(true);
    return () => { active = false; window.clearTimeout(timer); };
  }, [seconds, fail]);
}
