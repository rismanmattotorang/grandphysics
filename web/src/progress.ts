// Which questions this browser has answered. Nothing leaves the machine.
const KEY = "grandphysics.answered";

function load(): string[] {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(v) ? v.filter((x) => typeof x === "string") : [];
  } catch {
    return [];
  }
}

export const answered = (id: string): boolean => load().includes(id);

export function remember(id: string): void {
  try {
    localStorage.setItem(KEY, JSON.stringify([...new Set([...load(), id])]));
  } catch {
    // Private windows may refuse storage. The question still works.
  }
}
