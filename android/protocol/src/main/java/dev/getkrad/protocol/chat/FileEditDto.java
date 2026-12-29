package dev.getkrad.protocol.chat;

import com.fasterxml.jackson.annotation.JsonProperty;
import dev.getkrad.protocol.json.Absent;
import java.util.List;

public record FileEditDto(@JsonProperty("path") String path, @JsonProperty("lines") List<Line> lines) {
    public FileEditDto {
        path = Absent.text(path);
        lines = Absent.list(lines);
    }

    public record Line(@JsonProperty("change") String change, @JsonProperty("text") String text) {
        public Line {
            text = Absent.text(text);
        }
    }
}
