import type { ReactNode } from 'react';

/** `{tên}` in a label stands for a name, so it is shown as one, in italics. */
const slots = (text: string): ReactNode[] =>
  text
    .split(/\{([^}]*)\}/)
    .map((part, i) => (i % 2 ? <i key={i}>{part}</i> : part));

/**
 * The little Markdown the help articles use: headings, paragraphs, lists,
 * tables, quotes, bold, code and links. It builds elements, never HTML.
 */
function inline(text: string): ReactNode[] {
  return text
    .split(/(\*\*[^*]+\*\*|`[^`]+`|\[[^\]]+\]\([^)\s]+\))/)
    .map((part, i) => {
      if (part.startsWith('**') && part.endsWith('**'))
        return <b key={i}>{slots(part.slice(2, -2))}</b>;
      if (part.startsWith('`') && part.endsWith('`') && part.length > 1)
        return <kbd key={i}>{part.slice(1, -1)}</kbd>;
      const link = /^\[([^\]]+)\]\(((?:https?:\/\/|\/|#)[^)\s]*)\)$/.exec(part);
      if (link)
        return (
          <a key={i} href={link[2]}>
            {link[1]}
          </a>
        );
      return part;
    });
}

const cells = (line: string) =>
  line
    .replace(/^\||\|$/g, '')
    .split('|')
    .map((c) => c.trim());

export function markdown(source: string): ReactNode[] {
  const out: ReactNode[] = [];
  const blocks = source.replace(/\r/g, '').split(/\n{2,}|\n(?=#)/);
  blocks.forEach((block, key) => {
    const lines = block.split('\n').filter((l) => l.trim());
    const first = lines[0];
    if (!first) return;
    const heading = /^(#{1,3}) (.*)$/.exec(first);
    if (heading) {
      const Tag = `h${heading[1]!.length}` as 'h1' | 'h2' | 'h3';
      out.push(<Tag key={key}>{inline(heading[2]!)}</Tag>);
      const rest = lines.slice(1).join('\n');
      if (rest) out.push(<div key={`${key}-rest`}>{markdown(rest)}</div>);
    } else if (/^(-|\d+\.) /.test(first)) {
      const List = first.startsWith('-') ? 'ul' : 'ol';
      const items: string[] = [];
      /** Indented list lines, rendered under their item. */
      const nested: string[][] = [];
      for (const line of lines) {
        const item = /^(?:-|\d+\.) (.*)$/.exec(line);
        const child = /^\s+((?:-|\d+\.) .*)$/.exec(line);
        if (item) {
          items.push(item[1]!);
          nested.push([]);
        } else if (child) nested.at(-1)!.push(child[1]!);
        else if (nested.at(-1)!.length) nested.at(-1)!.push(`  ${line.trim()}`);
        else items[items.length - 1] += ` ${line.trim()}`;
      }
      out.push(
        <List key={key}>
          {items.map((item, i) => (
            <li key={i}>
              {inline(item)}
              {nested[i]!.length > 0 && markdown(nested[i]!.join('\n'))}
            </li>
          ))}
        </List>,
      );
    } else if (first.startsWith('|')) {
      const rows = lines.filter((l) => !/^[|\s:-]+$/.test(l)).map(cells);
      out.push(
        <table key={key}>
          <thead>
            <tr>
              {rows[0]?.map((c, i) => (
                <th key={i}>{inline(c)}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.slice(1).map((row, r) => (
              <tr key={r}>
                {row.map((c, i) => (
                  <td key={i}>{inline(c)}</td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>,
      );
    } else if (first.startsWith('> ')) {
      out.push(
        <blockquote key={key}>
          {inline(lines.map((l) => l.replace(/^> ?/, '')).join(' '))}
        </blockquote>,
      );
    } else out.push(<p key={key}>{inline(lines.join(' '))}</p>);
  });
  return out;
}
