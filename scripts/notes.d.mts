export interface Release { version: string; date: string; items: string[] }
export function parseNotes(md: string): Release[];
export function notesFor(md: string, version: string): string | null;
export function checkRelease(md: string, versions: Record<string, string>): string[];
