package dev.getkrad.presentation.markdown;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

import java.util.List;
import org.junit.Test;

public final class MarkdownTest {
    private static Block only(String text) {
        List<Block> blocks = Markdown.blocks(text);
        assertEquals(1, blocks.size());
        return blocks.get(0);
    }

    @Test
    public void marksInlineStyles() {
        RichText text = ((Block.Paragraph) only("A **bold** `code` [link](https://krad.dev)")).text();
        assertEquals("A bold code link", text.text());
        assertEquals(List.of(
                new Mark(2, 6, Mark.Style.BOLD, null),
                new Mark(7, 11, Mark.Style.CODE, null),
                new Mark(12, 16, Mark.Style.LINK, "https://krad.dev")), text.marks());
    }

    @Test
    public void onlyWebLinksOpen() {
        RichText text = ((Block.Paragraph) only("[run](javascript:alert(1)) [app](intent://x)")).text();
        assertTrue(text.marks().stream().allMatch(mark -> mark.link() == null));
    }

    @Test
    public void readsAnUnfinishedCodeBlock() {
        Block.Code code = (Block.Code) only("```rust\nfn main() { // go");
        assertEquals("fn main() { // go", code.text());
        assertEquals(List.of(
                new CodeSpan(0, 2, CodeSpan.Kind.KEYWORD), new CodeSpan(12, 17, CodeSpan.Kind.COMMENT)), code.spans());
    }

    @Test
    public void readsTablesAndLists() {
        assertEquals(2, ((Block.Table) only("| a | b |\n|---|---|\n| 1 | 2 |")).rows().size());
        assertEquals(List.of("3.", "4."), ((Block.Listing) only("3. x\n4. y")).items().stream()
                .map(Block.Item::marker).toList());
    }

    @Test
    public void survivesDeepNesting() {
        assertEquals(1, Markdown.blocks("> ".repeat(2_000) + "deep").size());
        assertTrue(Highlighter.spans("java", "\"".repeat(20_000)).size() > 0);
    }
}
