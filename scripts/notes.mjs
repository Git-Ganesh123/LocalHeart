// Release notes, read from CHANGELOG.md. Used by the app (Settings > What's new)
// and by the Release workflow (GitHub release notes), so both always match.

/**
 * Sections look like "## 0.1.9 · 2026-12-21", followed by "- " lines.
 * Anything before the first section (title, comments) is ignored.
 */
export function parseNotes(md) {
  const text = md.replace(/\r\n?/g, '\n').replace(/<!--[\s\S]*?-->/g, '');
  const out = [];
  let cur = null;
  for (const line of text.split('\n')) {
    const head = line.match(/^##\s+v?(\d+\.\d+\.\d+)\s*(?:[·—-]\s*(\d{4}-\d{2}-\d{2}))?\s*$/);
    if (head) {
      cur = { version: head[1], date: head[2] ?? '', items: [] };
      out.push(cur);
    } else if (!cur) {
      continue;
    } else if (/^\s*[-*]\s+/.test(line)) {
      cur.items.push(line.replace(/^\s*[-*]\s+/, '').trim());
    } else if (line.trim() && cur.items.length) {
      cur.items[cur.items.length - 1] += ' ' + line.trim();
    }
  }
  return out;
}

/** The notes for one version as Markdown, or null if it has none. */
export function notesFor(md, version) {
  const v = String(version).replace(/^v/, '');
  const rel = parseNotes(md).find((r) => r.version === v);
  return rel && rel.items.length ? rel.items.map((i) => `- ${i}`).join('\n') : null;
}

/** Problems that would make a release go out without notes, or with mismatched versions. */
export function checkRelease(md, versions) {
  const problems = [];
  const all = Object.values(versions);
  if (new Set(all).size !== 1) {
    problems.push(`Versions differ: ${Object.entries(versions).map(([f, v]) => `${f} ${v}`).join(', ')}`);
  }
  const notes = parseNotes(md);
  const v = all[0];
  if (!notesFor(md, v)) problems.push(`CHANGELOG.md has no notes for ${v}. Add "## ${v} · YYYY-MM-DD" at the top.`);
  else if (notes[0].version !== v) problems.push(`The newest section in CHANGELOG.md should be ${v}, not ${notes[0].version}.`);
  const seen = new Set();
  for (const n of notes) {
    if (seen.has(n.version)) problems.push(`CHANGELOG.md lists ${n.version} twice.`);
    seen.add(n.version);
  }
  return problems;
}
