import { useEffect, useState, type CSSProperties } from "react";
import type { ThemedToken } from "shiki/core";
import { highlightCode } from "../../highlight/highlight";
import { useSyntaxTheme } from "../../highlight/useSyntaxTheme";
import { CopyButton } from "../CopyButton";
import { grammarOf, type FencedCode } from "./markdownSource";

const COPY_CODE = "Copy code";
const FONT_STYLE_ITALIC = 1;
const FONT_STYLE_BOLD = 2;
const BOLD_WEIGHT = 700;

function tokenStyle(token: ThemedToken): CSSProperties {
  const font = token.fontStyle ?? 0;
  return {
    color: token.color,
    fontStyle: font & FONT_STYLE_ITALIC ? "italic" : undefined,
    fontWeight: font & FONT_STYLE_BOLD ? BOLD_WEIGHT : undefined,
  };
}

function useTokens(code: string, language: string, live: boolean): ThemedToken[][] | undefined {
  const theme = useSyntaxTheme();
  const [painted, setPainted] = useState<{ code: string; tokens: ThemedToken[][] }>();
  const grammar = grammarOf(language);
  useEffect(() => {
    if (live || !theme || !grammar) return;
    let current = true;
    void highlightCode(code, grammar, theme).then((tokens) => {
      if (current && tokens) setPainted({ code, tokens });
    });
    return () => {
      current = false;
    };
  }, [code, grammar, live, theme]);
  return painted?.code === code ? painted.tokens : undefined;
}

export function CodeBlock({ language, code, live }: FencedCode & { live: boolean }) {
  const tokens = useTokens(code, language, live);
  return (
    <div className="code-block">
      <div className="code-block-head">
        <span>{language}</span>
        <CopyButton label={COPY_CODE} text={code} small />
      </div>
      <pre>
        <code>
          {tokens
            ? tokens.map((line, at) => (
                <span key={at}>
                  {line.map((token, index) => (
                    <span key={index} style={tokenStyle(token)}>
                      {token.content}
                    </span>
                  ))}
                  {at + 1 < tokens.length && "\n"}
                </span>
              ))
            : code}
        </code>
      </pre>
    </div>
  );
}
