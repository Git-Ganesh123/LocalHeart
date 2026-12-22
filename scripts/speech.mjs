// Turns an answer (Markdown, often still being written) into sentences to read aloud.

const FENCE = /^[ \t]*(```|~~~)/m;
const SHORT = /(^|[\s(])(Mr|Mrs|Ms|Dr|Prof|St|vs|etc|No|e\.g|i\.e)$/i;

/** One piece of Markdown as you would say it. '' when there is nothing to say. */
export function spoken(md) {
  const t = md
    .replace(/<[^>\n]+>/g, ' ')
    .replace(/!\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
    // Page numbers like [1] are for the eye.
    .replace(/ ?\[\d+(?:, ?\d+)*\]/g, '')
    .replace(/https?:\/\/([^\s/)]+)\S*/g, '$1')
    .replace(/^[ \t]*\|?[ \t]*:?-{2,}:?[ \t]*(\|[ \t]*:?-*:?[ \t]*)*$/gm, ' ')
    .replace(/^[ \t]*([-*_][ \t]*){3,}$/gm, ' ')
    .replace(/^[ \t]*(#{1,6}|>|[-*+•])[ \t]+/gm, '')
    .replace(/[ \t]*\|[ \t]*/g, ', ')
    .replace(/(\*\*|__|~~|`)/g, '')
    .replace(/(^|[^\p{L}\p{N}*])[*_]([^\s*_][^*_\n]*)[*_](?![\p{L}\p{N}])/gu, '$1$2')
    .replace(/(\p{Extended_Pictographic}|\p{Emoji_Modifier}|[\u200d\ufe0e\ufe0f\u20e3])/gu, (c) => (/[©®™]/.test(c) ? c : ''))
    .replace(/\s+/g, ' ')
    .replace(/^[,\s]+|[,\s]+$/g, '');
  return /[\p{L}\p{N}]/u.test(t) ? t : '';
}

/** Where the first sentence in `s` ends, or -1 if it isn't finished yet. */
function end(s) {
  for (const m of s.matchAll(/\n|[.!?…]+["'”’)\]*_]*(?=\s)|[。！？]+/g)) {
    const before = s.slice(0, m.index);
    // "1." starts a list and "Dr." starts a name: neither ends a sentence.
    if (m[0][0] === '.' && (/(^|\n)\s*\d+$/.test(before) || SHORT.test(before))) continue;
    return m.index + m[0].length;
  }
  return -1;
}

/**
 * Feed it the answer so far, as often as you like; it gives back the sentences
 * that are new and finished. Code is skipped: nobody wants to hear brackets.
 * Short sentences are joined, so the voice flows and doesn't start over each time.
 */
export class Sentences {
  used = 0;
  held = '';
  first = true;

  push(text, done = false) {
    const out = [];
    const give = (min) => {
      if (this.held.length < min || !this.held) return;
      out.push(this.held);
      this.held = '';
      this.first = false;
    };
    text = text.trimStart();
    for (;;) {
      const rest = text.slice(this.used);
      const fence = FENCE.exec(rest);
      if (fence && !rest.slice(0, fence.index).trim()) {
        const from = fence.index + fence[0].length;
        const close = rest.slice(from).search(new RegExp(`^[ \\t]*${fence[1]}`, 'm'));
        if (close < 0) {
          if (done) this.used = text.length;
          break;
        }
        const line = rest.indexOf('\n', from + close);
        if (line < 0 && !done) break;
        this.used += line < 0 ? rest.length : line + 1;
        continue;
      }
      const open = fence ? rest.slice(0, fence.index) : rest;
      let cut = end(open);
      if (cut < 0) {
        if (!fence && !done) break;
        cut = open.length;
      }
      if (!cut) break;
      const s = spoken(open.slice(0, cut));
      this.used += cut;
      if (s) {
        // A line without a full stop, like a heading, still needs a pause.
        const said = /[.!?…。！？:;,]["'”’)\]]*$/.test(s) ? s : `${s}.`;
        this.held = this.held ? `${this.held} ${said}` : said;
        // Start talking soon, then in longer breaths.
        give(this.first ? 12 : 80);
      }
    }
    if (done) give(0);
    return out;
  }
}
