package dev.getkrad.presentation.markdown;

import java.util.ArrayList;
import java.util.List;
import org.commonmark.ext.gfm.strikethrough.StrikethroughExtension;
import org.commonmark.ext.gfm.tables.TableBlock;
import org.commonmark.ext.gfm.tables.TableRow;
import org.commonmark.ext.gfm.tables.TablesExtension;
import org.commonmark.node.BlockQuote;
import org.commonmark.node.BulletList;
import org.commonmark.node.FencedCodeBlock;
import org.commonmark.node.Heading;
import org.commonmark.node.HtmlBlock;
import org.commonmark.node.IndentedCodeBlock;
import org.commonmark.node.LinkReferenceDefinition;
import org.commonmark.node.Node;
import org.commonmark.node.OrderedList;
import org.commonmark.node.ThematicBreak;
import org.commonmark.parser.Parser;

public final class Markdown {
    private static final String BULLET = "•";
    private static final int DEEPEST = 12;
    private static final Parser PARSER = Parser.builder()
            .extensions(List.of(TablesExtension.create(), StrikethroughExtension.create()))
            .maxOpenBlockParsers(DEEPEST * 2)
            .build();

    private Markdown() {}

    public static List<Block> blocks(String text) {
        return children(PARSER.parse(text), 0);
    }

    private static List<Block> children(Node parent, int depth) {
        List<Block> blocks = new ArrayList<>();
        for (Node node = parent.getFirstChild(); node != null; node = node.getNext()) {
            if (!(node instanceof LinkReferenceDefinition)) {
                blocks.add(block(node, depth));
            }
        }
        return blocks;
    }

    private static Block block(Node node, int depth) {
        if (node instanceof Heading heading) {
            return new Block.Heading(heading.getLevel(), InlineReader.read(heading));
        }
        if (node instanceof FencedCodeBlock code) {
            String info = code.getInfo() == null ? "" : code.getInfo().strip();
            return code(info.split("\\s", 2)[0], code.getLiteral());
        }
        if (node instanceof IndentedCodeBlock code) {
            return code("", code.getLiteral());
        }
        if (node instanceof HtmlBlock html) {
            return code("html", html.getLiteral());
        }
        if (node instanceof ThematicBreak) {
            return new Block.Rule();
        }
        if (node instanceof TableBlock table) {
            return table(table);
        }
        if (depth < DEEPEST) {
            if (node instanceof BlockQuote quote) {
                return new Block.Quote(children(quote, depth + 1));
            }
            if (node instanceof BulletList list) {
                return new Block.Listing(items(list, 0, depth));
            }
            if (node instanceof OrderedList list) {
                Integer first = list.getMarkerStartNumber();
                return new Block.Listing(items(list, first == null ? 1 : first, depth));
            }
        }
        return new Block.Paragraph(InlineReader.read(node));
    }

    private static Block code(String language, String literal) {
        String text = literal.stripTrailing();
        return new Block.Code(language, text, Highlighter.spans(language, text));
    }

    private static List<Block.Item> items(Node list, int first, int depth) {
        List<Block.Item> items = new ArrayList<>();
        boolean ordered = list instanceof OrderedList;
        for (Node item = list.getFirstChild(); item != null; item = item.getNext()) {
            String marker = ordered ? (first + items.size()) + "." : BULLET;
            items.add(new Block.Item(marker, children(item, depth + 1)));
        }
        return items;
    }

    private static Block table(TableBlock table) {
        List<List<RichText>> rows = new ArrayList<>();
        for (Node part = table.getFirstChild(); part != null; part = part.getNext()) {
            for (Node row = part.getFirstChild(); row != null; row = row.getNext()) {
                if (row instanceof TableRow) {
                    List<RichText> cells = new ArrayList<>();
                    for (Node cell = row.getFirstChild(); cell != null; cell = cell.getNext()) {
                        cells.add(InlineReader.read(cell));
                    }
                    rows.add(cells);
                }
            }
        }
        return new Block.Table(rows);
    }
}
