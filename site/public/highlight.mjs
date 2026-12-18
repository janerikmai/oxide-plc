const rustTokens = /(?<comment>\/\/[^\n]*|\/\*[\s\S]*?(?:\*\/|$))|(?<string>"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\\n])')|(?<attribute>#\!?\[[^\]\n]*\])|(?<keyword>\b(?:as|const|else|enum|false|fn|for|if|impl|in|let|loop|match|mut|pub|return|self|struct|true|use|while)\b)|(?<type>\b(?:[iu](?:8|16|32|64|128|size)|bool|Self|[A-Z][A-Za-z0-9_]*)\b)|(?<number>\b(?:0x[\da-fA-F_]+|0b[01_]+|0o[0-7_]+|\d[\d_]*)(?:[iu](?:8|16|32|64|128|size))?\b)/g;
const plcTokens = /(?<comment>\/\/[^\n]*|\(\*[\s\S]*?(?:\*\)|$))|(?<string>"(?:""|[^"\n])*"|'(?:''|[^'\n])*')|(?<keyword>\b(?:FUNCTION(?:_BLOCK)?|END_FUNCTION(?:_BLOCK)?|DATA_BLOCK|END_DATA_BLOCK|VAR(?:_INPUT|_OUTPUT|_TEMP)?|END_VAR|BEGIN|IF|THEN|ELSE|ELSIF|END_IF|CASE|OF|END_CASE|FOR|TO|BY|DO|END_FOR|RETURN|STRUCT|END_STRUCT|VERSION|NON_RETAIN|AND|OR|XOR|NOT|MOD)\b)|(?<type>\b(?:BOOL|INT|DINT|UINT|UDINT|BYTE|WORD|DWORD|REAL|LREAL)\b)|(?<number>\b(?:TRUE|FALSE|\d+(?:\.\d+)?)\b)/gi;

export function highlightEditor(editor) {
  const frame = document.createElement("div");
  const layer = document.createElement("pre");
  frame.className = "code-editor";
  layer.className = "code-highlight";
  layer.setAttribute("aria-hidden", "true");
  editor.before(frame);
  frame.append(layer, editor);

  function syncScroll() {
    layer.scrollTop = editor.scrollTop;
    layer.scrollLeft = editor.scrollLeft;
  }

  editor.addEventListener("scroll", syncScroll, { passive: true });

  return (language) => {
    const text = editor.value;
    const tokens = language === "rust" ? rustTokens : language === "plc" ? plcTokens : undefined;
    if (!tokens || !text || text.length > 262_144) {
      frame.removeAttribute("data-highlighted");
      layer.replaceChildren();
      return;
    }

    const content = document.createDocumentFragment();
    let end = 0;
    for (const token of text.matchAll(tokens)) {
      content.append(text.slice(end, token.index));
      const span = document.createElement("span");
      const kind = Object.keys(token.groups).find((key) => token.groups[key] !== undefined);
      span.className = `syntax-${kind}`;
      span.textContent = token[0];
      content.append(span);
      end = token.index + token[0].length;
    }
    // Keep room for the empty line after a trailing newline in the textarea.
    content.append(text.slice(end), "\u200b");
    layer.replaceChildren(content);
    frame.dataset.highlighted = "";
    syncScroll();
  };
}
