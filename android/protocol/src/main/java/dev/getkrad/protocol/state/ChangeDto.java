package dev.getkrad.protocol.state;

import com.fasterxml.jackson.annotation.JsonProperty;
import com.fasterxml.jackson.annotation.JsonSubTypes;
import com.fasterxml.jackson.annotation.JsonTypeInfo;
import com.fasterxml.jackson.databind.JsonNode;

@JsonTypeInfo(use = JsonTypeInfo.Id.NAME, property = "change", defaultImpl = ChangeDto.Unknown.class)
@JsonSubTypes({
    @JsonSubTypes.Type(value = ChangeDto.Node.class, name = "node"),
    @JsonSubTypes.Type(value = ChangeDto.NodeRemoved.class, name = "node_removed"),
    @JsonSubTypes.Type(value = ChangeDto.Group.class, name = "group"),
    @JsonSubTypes.Type(value = ChangeDto.GroupRemoved.class, name = "group_removed"),
    @JsonSubTypes.Type(value = ChangeDto.Session.class, name = "session"),
    @JsonSubTypes.Type(value = ChangeDto.SessionRemoved.class, name = "session_removed"),
    @JsonSubTypes.Type(value = ChangeDto.NextId.class, name = "next_id"),
    @JsonSubTypes.Type(value = ChangeDto.Title.class, name = "title"),
    @JsonSubTypes.Type(value = ChangeDto.Host.class, name = "host"),
})
public sealed interface ChangeDto {
    record Node(@JsonProperty("index") int index, @JsonProperty(value = "node", required = true) NodeDto node)
            implements ChangeDto {}

    record NodeRemoved(@JsonProperty("id") long id) implements ChangeDto {}

    record Group(@JsonProperty("index") int index, @JsonProperty(value = "group", required = true) GroupDto group)
            implements ChangeDto {}

    record GroupRemoved(@JsonProperty("id") long id) implements ChangeDto {}

    record Session(
            @JsonProperty("index") int index,
            @JsonProperty(value = "session", required = true) SessionDto session) implements ChangeDto {}

    record SessionRemoved(@JsonProperty("id") long id) implements ChangeDto {}

    record NextId(@JsonProperty("next") long next) implements ChangeDto {}

    record Title(@JsonProperty("title") String title) implements ChangeDto {}

    record Host(@JsonProperty("host") JsonNode host) implements ChangeDto {}

    record Unknown() implements ChangeDto {}
}
