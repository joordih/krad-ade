package dev.getkrad.protocol.theme;

import com.fasterxml.jackson.annotation.JsonInclude;
import com.fasterxml.jackson.annotation.JsonProperty;
import java.util.List;

@JsonInclude(JsonInclude.Include.NON_NULL)
public record ThemeDto(
        @JsonProperty("id") String id,
        @JsonProperty("name") String name,
        @JsonProperty("appearance") String appearance,
        @JsonProperty("credit") Credit credit,
        @JsonProperty("interface") Interface colors,
        @JsonProperty("terminal") Terminal terminal,
        @JsonProperty("syntax") Syntax syntax) {

    public record Credit(
            @JsonProperty("author") String author,
            @JsonProperty("license") String license,
            @JsonProperty("url") String url) {}

    public record Interface(
            @JsonProperty("background") String background,
            @JsonProperty("surface") String surface,
            @JsonProperty("panel") String panel,
            @JsonProperty("text") String text,
            @JsonProperty("muted_text") String mutedText,
            @JsonProperty("accent") String accent,
            @JsonProperty("on_accent") String onAccent,
            @JsonProperty("success") String success,
            @JsonProperty("warning") String warning,
            @JsonProperty("error") String error,
            @JsonProperty("info") String info) {}

    public record Terminal(
            @JsonProperty("background") String background,
            @JsonProperty("foreground") String foreground,
            @JsonProperty("cursor") String cursor,
            @JsonProperty("selection") String selection,
            @JsonProperty("ansi") List<String> ansi) {}

    public record Syntax(
            @JsonProperty("comment") String comment,
            @JsonProperty("keyword") String keyword,
            @JsonProperty("string") String string,
            @JsonProperty("escape") String escape,
            @JsonProperty("number") String number,
            @JsonProperty("constant") String constant,
            @JsonProperty("attribute") String attribute,
            @JsonProperty("type") String type,
            @JsonProperty("operator") String operator,
            @JsonProperty("function") String function,
            @JsonProperty("property") String property,
            @JsonProperty("tag") String tag,
            @JsonProperty("variable") String variable,
            @JsonProperty("punctuation") String punctuation) {}
}
