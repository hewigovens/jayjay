import { useSyncExternalStore } from "react";
import imageModes from "../wasm/imageModes.json";

const storageKey = "jayjay.review.imageMode";
const listeners = new Set<() => void>();
let current = stored();

function stored(): string {
  try {
    const saved = localStorage.getItem(storageKey);
    if (saved && imageModes.includes(saved)) return saved;
  } catch {}
  return imageModes[0];
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function setImageMode(mode: string) {
  current = mode;
  try {
    localStorage.setItem(storageKey, mode);
  } catch {}
  listeners.forEach((listener) => listener());
}

/** The image comparison mode shared by every image file on the page. */
export function useImageMode(): string {
  return useSyncExternalStore(subscribe, () => current);
}
