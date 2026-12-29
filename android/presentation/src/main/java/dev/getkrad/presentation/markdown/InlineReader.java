package dev.getkrad.presentation.markdown;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import org.commonmark.ext.gfm.strikethrough.Strikethrough;
import org.commonmark.node.AbstractVisitor;
import org.commonmark.node.Code;
import org.commonmark.node.CustomNode;
import org.commonmark.node.Emphasis;
import org.commonmark.node.HardLineBreak;
import org.commonmark.node.HtmlInline;
import org.commonmark.node.Image;
import org.commonmark.node.Link;
import org.commonmark.node.Node;
import org.commonmark.node.SoftLineBreak;
import org.commonmark.node.StrongEmphasis;
import org.commonmark.node.Text;

final class InlineReader extends AbstractVisitor {
    private static final List<String> OPENABLE = List.of("https://", "http://");

    private final StringBuilder text = new StringBuilder();
    private final List<Mark> marks = new ArrayList<>();

    static RichText read(Node parent) {
        InlineReader reader = new InlineReader();
        reader.visitChildren(parent);
        return new RichText(reader.text.toString(), reader.marks);
    }

    private void marked(Node node, Mark.Style style, String link) {
        int start = text.length();
        visitChildren(node);
        mark(start, style, link);
    }

    private void mark(int start, Mark.Style style, String link) {
        if (text.length() > start) {
            marks.add(new Mark(start, text.length(), style, link));
        }
    }

    @Override
    public void visit(Text node) {
        text.append(node.getLiteral());
    }

    @Override
    public void visit(Code node) {
        int start = text.length();
        text.append(node.getLiteral());
        mark(start, Mark.Style.CODE, null);
    }

    @Override
    public void visit(HtmlInline node) {
        text.append(node.getLiteral());
    }

    @Override
    public void visit(SoftLineBreak node) {
        text.append(' ');
    }

    @Override
    public void visit(HardLineBreak node) {
        text.append('\n');
    }

    @Override
    public void visit(StrongEmphasis node) {
        marked(node, Mark.Style.BOLD, null);
    }

    @Override
    public void visit(Emphasis node) {
        marked(node, Mark.Style.ITALIC, null);
    }

    @Override
    public void visit(CustomNode node) {
        if (node instanceof Strikethrough) {
            marked(node, Mark.Style.STRIKE, null);
        } else {
            visitChildren(node);
        }
    }

    @Override
    public void visit(Link node) {
        String target = node.getDestination();
        String scheme = target.toLowerCase(Locale.ROOT);
        if (OPENABLE.stream().anyMatch(scheme::startsWith)) {
            marked(node, Mark.Style.LINK, target);
        } else {
            marked(node, Mark.Style.CODE, null);
        }
    }

    @Override
    public void visit(Image node) {
        visitChildren(node);
    }
}
