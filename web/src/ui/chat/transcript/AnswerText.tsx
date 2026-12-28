import { createContext, memo, useContext, useMemo } from "react";
import Markdown, { type Components } from "react-markdown";
import remarkGfm from "remark-gfm";
import { CopyButton } from "../CopyButton";
import { CodeBlock } from "./CodeBlock";
import { fencedCode, opensOutside, sourceOf } from "./markdownSource";

const REMARK_PLUGINS = [remarkGfm];
const COPY_TABLE = "Copy table";

const Answer = createContext({ text: "", live: false });

const COMPONENTS: Components = {
  pre: function Fence({ node }) {
    const { live } = useContext(Answer);
    return <CodeBlock {...fencedCode(node)} live={live} />;
  },
  table: function Table({ node, children }) {
    const { text } = useContext(Answer);
    return (
      <div className="answer-table">
        <div className="answer-table-scroll">
          <table>{children}</table>
        </div>
        <CopyButton label={COPY_TABLE} text={sourceOf(node, text)} small />
      </div>
    );
  },
  a: function Link({ href, children }) {
    const outside = opensOutside(href);
    return (
      <a href={href} target={outside ? "_blank" : undefined} rel={outside ? "noopener noreferrer" : undefined}>
        {children}
      </a>
    );
  },
};

export const AnswerText = memo(function AnswerText({ text, live }: { text: string; live: boolean }) {
  const answer = useMemo(() => ({ text, live }), [text, live]);
  return (
    <Answer.Provider value={answer}>
      <div className="answer">
        <Markdown remarkPlugins={REMARK_PLUGINS} components={COMPONENTS}>
          {text}
        </Markdown>
      </div>
    </Answer.Provider>
  );
});
