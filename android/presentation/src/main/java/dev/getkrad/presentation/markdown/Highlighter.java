package dev.getkrad.presentation.markdown;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

final class Highlighter {
    private static final int LONGEST = 40_000;
    private static final Set<String> PLAIN = Set.of("", "text", "txt", "plain", "plaintext", "markdown", "md");
    private static final Set<String> HASH_COMMENTS = Set.of(
            "sh", "bash", "zsh", "shell", "console", "python", "py", "ruby", "rb", "yaml", "yml", "toml", "ini",
            "dockerfile", "make", "makefile", "perl", "r", "elixir");
    private static final Set<String> DASH_COMMENTS = Set.of("sql", "lua", "haskell", "hs");
    private static final Set<String> KEYWORDS = Set.of(
            "abstract", "and", "as", "async", "await", "break", "case", "catch", "class", "const", "continue",
            "crate", "def", "default", "defer", "do", "done", "elif", "else", "end", "enum", "export", "extends",
            "extern", "false", "fi", "final", "finally", "fn", "for", "from", "fun", "func", "function", "go",
            "guard", "if", "impl", "implements", "import", "in", "instanceof", "interface", "is", "lambda", "let",
            "loop", "match", "mod", "move", "mut", "new", "nil", "none", "not", "null", "object", "or", "override",
            "package", "pass", "private", "protected", "pub", "public", "raise", "record", "ref", "return", "sealed",
            "select", "self", "static", "struct", "super", "switch", "then", "this", "throw", "throws", "trait",
            "true", "try", "type", "undefined", "union", "unsafe", "use", "using", "val", "var", "void", "when",
            "where", "while", "with", "yield", "insert", "update", "delete", "create", "table", "join");
    private static final String STRINGS = "\"(?:\\\\.|[^\"\\\\\\n])*+\"|'(?:\\\\.|[^'\\\\\\n])*+'|`[^`]*+`";
    private static final String NUMBERS = "\\b\\d[\\w.]*+";
    private static final String WORDS = "[A-Za-z_][A-Za-z0-9_]*+";
    private static final String SLASH = "//[^\\n]*+|/\\*(?s:.*?)(?:\\*/|\\z)";
    private static final String HASH = "(?<![^\\s])#[^\\n]*+";
    private static final String DASH = "--[^\\n]*+";
    private static final Pattern WITH_SLASH = pattern(SLASH);
    private static final Pattern WITH_HASH = pattern(HASH);
    private static final Pattern WITH_DASH = pattern(DASH);

    private Highlighter() {}

    private static Pattern pattern(String comment) {
        return Pattern.compile("(?<comment>" + comment + ")|(?<string>" + STRINGS + ")|(?<number>" + NUMBERS
                + ")|(?<word>" + WORDS + ")");
    }

    static List<CodeSpan> spans(String language, String code) {
        String name = language.toLowerCase(Locale.ROOT);
        if (PLAIN.contains(name) || code.length() > LONGEST) {
            return List.of();
        }
        Pattern pattern = HASH_COMMENTS.contains(name)
                ? WITH_HASH : DASH_COMMENTS.contains(name) ? WITH_DASH : WITH_SLASH;
        List<CodeSpan> spans = new ArrayList<>();
        Matcher matcher = pattern.matcher(code);
        while (matcher.find()) {
            CodeSpan.Kind kind = kind(matcher, name);
            if (kind != null) {
                spans.add(new CodeSpan(matcher.start(), matcher.end(), kind));
            }
        }
        return spans;
    }

    private static CodeSpan.Kind kind(Matcher matcher, String language) {
        if (matcher.start("comment") >= 0) {
            return CodeSpan.Kind.COMMENT;
        }
        if (matcher.start("string") >= 0) {
            return CodeSpan.Kind.STRING;
        }
        if (matcher.start("number") >= 0) {
            return CodeSpan.Kind.NUMBER;
        }
        String word = matcher.group();
        if (KEYWORDS.contains(language.equals("sql") ? word.toLowerCase(Locale.ROOT) : word)) {
            return CodeSpan.Kind.KEYWORD;
        }
        return Character.isUpperCase(word.charAt(0)) ? CodeSpan.Kind.TYPE : null;
    }
}
