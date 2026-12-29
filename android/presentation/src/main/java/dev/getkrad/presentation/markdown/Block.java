package dev.getkrad.presentation.markdown;

import java.util.List;
import java.util.stream.Collectors;

public sealed interface Block {
    record Paragraph(RichText text) implements Block {}

    record Heading(int level, RichText text) implements Block {}

    record Code(String language, String text, List<CodeSpan> spans) implements Block {
        public Code {
            spans = List.copyOf(spans);
        }
    }

    record Quote(List<Block> blocks) implements Block {
        public Quote {
            blocks = List.copyOf(blocks);
        }
    }

    record Listing(List<Item> items) implements Block {
        public Listing {
            items = List.copyOf(items);
        }
    }

    record Item(String marker, List<Block> blocks) {
        public Item {
            blocks = List.copyOf(blocks);
        }
    }

    record Table(List<List<RichText>> rows) implements Block {
        public Table {
            rows = rows.stream().map(List::copyOf).collect(Collectors.toList());
        }
    }

    record Rule() implements Block {}
}
