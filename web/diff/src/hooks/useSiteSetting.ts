import { useState } from "react";

export function readSiteSetting(name: string): boolean {
  try {
    return localStorage.getItem(`jayjay.diff.${name}`) === "on";
  } catch {
    return false;
  }
}

export function writeSiteSetting(name: string, on: boolean): void {
  try {
    localStorage.setItem(`jayjay.diff.${name}`, on ? "on" : "off");
  } catch {
    return;
  }
}

/** A site-wide on/off setting kept in the browser, off until the reader turns it on. */
export function useSiteSetting(name: string): [boolean, () => void] {
  const [on, setOn] = useState(() => readSiteSetting(name));
  return [
    on,
    () => {
      setOn(!on);
      writeSiteSetting(name, !on);
    },
  ];
}
