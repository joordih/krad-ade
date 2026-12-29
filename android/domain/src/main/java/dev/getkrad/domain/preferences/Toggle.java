package dev.getkrad.domain.preferences;

public enum Toggle {
    COMPUTER_THEME("computer_theme", true),
    REDUCE_MOTION("reduce_motion", false),
    ARCADE("arcade", false),
    SUGGESTIONS("suggestions", true),
    ENTER_SENDS("enter_sends", false),
    TOOL_DETAILS("tool_details", false),
    KEEP_AWAKE("keep_awake", false),
    HAPTICS("haptics", true),
    APP_LOCK("app_lock", false),
    HIDDEN_SCREEN("hidden_screen", false);

    public final String key;
    public final boolean initial;

    Toggle(String key, boolean initial) {
        this.key = key;
        this.initial = initial;
    }
}
