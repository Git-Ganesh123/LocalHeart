export function spoken(md: string): string;
export class Sentences {
  /** Characters of the answer already dealt with. */
  used: number;
  push(text: string, done?: boolean): string[];
}
