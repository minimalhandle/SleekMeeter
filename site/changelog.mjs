// Turns CHANGELOG.md into the body of the site's changelog page (dist/changelog/index.html).
// It understands what the changelog uses: "## <version>" sections, paragraphs, "- " lists (nested by
// two spaces), **bold**, *italic*, `code` and [links](url).

const escape = text => text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

function inline(text) {
  const code = [];
  let html = escape(text).replace(/`([^`]+)`/g, (_, inner) => `\u0000${code.push(inner) - 1}\u0000`);
  html = html
    .replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (_, label, url) => {
      const absolute = url.replace(/^(?:\.\.?\/)+/, 'https://github.com/minimalhandle/SleekMeeter/blob/main/');
      return `<a href="${absolute}">${label}</a>`;
    })
    .replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>')
    .replace(/(^|[^*\w])\*([^*\s][^*]*?)\*(?=[^*\w]|$)/g, '$1<em>$2</em>');
  return html.replace(/\u0000(\d+)\u0000/g, (_, i) => `<code>${code[i]}</code>`);
}

export const versionId = version => 'v' + version.replace(/[^\w.-]+/g, '-');

export function renderChangelog(markdown) {
  const versions = [];
  let html = '';
  let listDepth = 0;
  let paragraph = [];

  const flushParagraph = () => {
    if (paragraph.length) html += `<p>${inline(paragraph.join(' '))}</p>\n`;
    paragraph = [];
  };
  const closeLists = (to = 0) => {
    while (listDepth > to) {
      html += '</li></ul>\n';
      listDepth--;
    }
  };

  for (const line of markdown.replace(/\r\n?/g, '\n').split('\n')) {
    const item = /^(\s*)[-*] (.*)$/.exec(line);
    const heading = /^(#{1,4}) (.*)$/.exec(line);
    if (heading) {
      flushParagraph();
      closeLists();
      if (heading[1].length === 1) continue; // "# Changelog": the page has its own title
      if (heading[1].length === 2) {
        const version = heading[2].trim();
        versions.push(version);
        if (versions.length > 1) html += '</section>\n';
        const tag = version.includes('-') ? ' <span class="new-tag">TEST VERSION</span>' : '';
        html += `<section class="release" id="${versionId(version)}" aria-labelledby="${versionId(version)}-title">\n`;
        html += `<h2 id="${versionId(version)}-title"><a href="#${versionId(version)}">${escape(version)}</a>${tag}</h2>\n`;
      } else {
        html += `<h3>${inline(heading[2])}</h3>\n`;
      }
    } else if (item) {
      flushParagraph();
      const depth = Math.floor(item[1].length / 2) + 1;
      if (depth > listDepth) {
        while (listDepth < depth) {
          html += '<ul>\n<li>';
          listDepth++;
        }
      } else {
        closeLists(depth);
        html += '</li>\n<li>';
      }
      html += inline(item[2]);
    } else if (!line.trim()) {
      flushParagraph();
      closeLists();
    } else if (listDepth && /^\s+\S/.test(line)) {
      html += ' ' + inline(line.trim()); // a wrapped list item
    } else {
      closeLists();
      paragraph.push(line.trim());
    }
  }
  flushParagraph();
  closeLists();
  if (versions.length) html += '</section>\n';
  return { html, versions };
}
