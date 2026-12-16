import DOMPurify from 'dompurify';
import { marked } from 'marked';
import { useMemo } from 'react';

marked.setOptions({ gfm: true, breaks: true });

/** Renders an answer as safe Markdown, with a copy button on code. */
export function Markdown({ text, caret }: { text: string; caret?: boolean }) {
  const html = useMemo(() => {
    const raw = marked.parse(text, { async: false }) as string;
    const clean = DOMPurify.sanitize(raw, { FORBID_TAGS: ['img', 'style', 'iframe', 'form', 'input'] });
    return clean.replace(/<pre>/g, '<pre><button class="copy" type="button">Copy</button>');
  }, [text]);

  const onClick = (e: React.MouseEvent<HTMLDivElement>) => {
    const t = e.target as HTMLElement;
    if (t.classList.contains('copy')) {
      const code = t.parentElement?.querySelector('code')?.textContent ?? '';
      navigator.clipboard.writeText(code);
      t.textContent = 'Copied';
      setTimeout(() => (t.textContent = 'Copy'), 1500);
    } else if (t.tagName === 'A') {
      e.preventDefault(); // links open nowhere: answers stay on this computer
    }
  };

  return (
    <div className="md" onClick={onClick}>
      <div dangerouslySetInnerHTML={{ __html: html }} />
      {caret && <span className="caret" />}
    </div>
  );
}
