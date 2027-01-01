import { useSyncExternalStore } from "react";
import type { Ink } from "./core";

export interface Theme {
  dark: boolean;
  inks: Record<Ink, string>;
}

// The four data inks pass contrast and colour-vision checks on both surfaces.
export const LIGHT: Theme = {
  dark: false,
  inks: {
    primary: "#2456e6",
    secondary: "#cf7b00",
    tertiary: "#00a389",
    warm: "#b23a8e",
    muted: "#5b6478",
    faint: "#d9deea",
    text: "#0d1426",
  },
};
export const DARK: Theme = {
  dark: true,
  inks: {
    primary: "#5b8cff",
    secondary: "#d48a18",
    tertiary: "#1db39a",
    warm: "#bf4a9a",
    muted: "#9aa5bd",
    faint: "#28324a",
    text: "#eef2fb",
  },
};

const query = matchMedia("(prefers-color-scheme: dark)");

export function useTheme(): Theme {
  const dark = useSyncExternalStore(
    (changed) => {
      query.addEventListener("change", changed);
      return () => query.removeEventListener("change", changed);
    },
    () => query.matches,
  );
  return dark ? DARK : LIGHT;
}
