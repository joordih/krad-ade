use super::{
    appearance_label, cycle, cycle_cloud_sessions, cycle_gitlab_sign_in, cycle_home,
    cycle_java_engine, cycle_model_picker, cycle_offered_twin, cycle_problem_lens, finished_label,
    font_value, material_label, on, permissions_label, read_only, sound_label, toggle,
    toggle_api_discovery, toggle_code_tools, toggle_extension_tools, toggle_minimap,
    toggle_performance, toggle_toolchain_activation, toggle_updates, toggle_usage,
    ApiDiscoveryFile, AppUpdateCheck, Category, CodeTools, Control, ExtensionTools, GitlabSignIn,
    Minimap, ModelPickerLayout, OfferedTwin, PerformanceMode, Row, Section, Settings,
    WebhookSigning,
};

fn notifications(settings: &Settings) -> Section {
    let hours = &settings.attention.quiet_hours;
    let quiet = if hours.switch.is_on() {
        format!("{} to {}", hours.start, hours.end)
    } else {
        "Off".into()
    };
    Section {
        name: "Notifications",
        category: Category::System,
        subtitle: "What reaches you while Krad is in the background",
        rows: vec![
            read_only(
                "Permissions and questions",
                "Notify when Krad is in the background",
                permissions_label(settings),
            ),
            read_only(
                "Finished turns",
                "Only for chats you have not seen",
                finished_label(settings),
            ),
            read_only(
                "Quiet hours",
                "No notification or sound, the inbox still fills",
                quiet,
            ),
            read_only(
                "Attention sound",
                "For permissions and questions",
                sound_label(settings.attention.rules.permissions.sound),
            ),
            #[cfg(target_os = "macos")]
            read_only(
                "Dock badge",
                "Count pending alerts from unmuted sessions",
                on(settings.attention.badge.is_on()),
            ),
        ],
    }
}

fn appearance(settings: &Settings) -> Section {
    let size = settings
        .editor_font
        .size
        .map_or(13, krad_domain::FontSize::points);
    Section {
        name: "Appearance",
        category: Category::App,
        subtitle: "Theme, window material, icons and fonts",
        rows: vec![
            read_only(
                "Appearance",
                "Preferred color scheme",
                appearance_label(settings.appearance),
            ),
            read_only(
                "Window material",
                "Liquid Glass on macOS, Mica on Windows",
                material_label(settings.window_material),
            ),
            toggle(
                "Sidebar island",
                "Show the sidebar as a card like the other panels",
                settings.sidebar.surface.is_island(),
                |settings| settings.sidebar.surface = settings.sidebar.surface.toggled(),
            ),
            read_only(
                "Interface scale",
                "Size of the whole interface, also with ⌘ or Ctrl and the mouse wheel",
                format!("{}%", settings.theme_tuning.interface_scale.percent()),
            ),
            read_only(
                "Icons",
                "The library the interface draws its icons from",
                settings.icon_set.label(),
            ),
            read_only(
                "UI font",
                "Used throughout the interface",
                font_value(&settings.interface_font),
            ),
            read_only(
                "Code font",
                "File tabs, diffs and code blocks",
                font_value(&settings.editor_font),
            ),
            read_only(
                "Code font size",
                "Font size in file tabs and diffs",
                format!("{size} pt"),
            ),
        ],
    }
}

pub(in crate::features::settings) fn sections(s: &Settings) -> Vec<Section> {
    let mut sections = vec![
        Section {
            name: "General",
            category: Category::App,
            subtitle: "Application behavior and default agent",
            rows: vec![
                toggle(
                    "Automatic updates",
                    "Krad desktop only · Rune checks on request",
                    s.app_updates == AppUpdateCheck::Automatic,
                    toggle_updates,
                ),
                Row {
                    title: "Default harness",
                    detail: "Default agent for new chats and terminals",
                    value: super::super::defaults::harness_name(s, s.default_harness),
                    control: Control::DefaultHarness,
                },
                toggle(
                    "Usage shortcut",
                    "Show Usage in the window toolbar",
                    s.plan_usage.indicator == krad_domain::UsageIndicator::Shown,
                    toggle_usage,
                ),
                toggle(
                    "Performance mode",
                    "Reduce motion and background work",
                    s.performance_mode == PerformanceMode::On,
                    toggle_performance,
                ),
                toggle(
                    "Arcade",
                    "Show mini-games above the new chat composer",
                    s.arcade.is_visible(),
                    |settings| settings.arcade = settings.arcade.toggle(),
                ),
            ],
        },
        appearance(s),
    ];
    sections.extend(agents(s));
    sections.extend(tools(s));
    sections.extend(integrations(s));
    sections.push(notifications(s));
    sections.push(Section {
        name: "Terminal",
        category: Category::System,
        subtitle: "Text and clipboard behavior in terminal panes",
        rows: vec![
            read_only(
                "Copy mode",
                "Copy terminal text by shortcut, on select or both",
                s.copy_mode.display_name(),
            ),
            read_only(
                "Terminal font",
                "Monospace font family and size",
                font_value(&s.terminal_font),
            ),
        ],
    });
    sections.push(beta(s));
    sections
}

fn agents(s: &Settings) -> [Section; 5] {
    [
        harnesses_section(s),
        models_section(s),
        gateway_section(s),
        mcp_section(s),
        skills_section(s),
    ]
}

fn harnesses_section(s: &Settings) -> Section {
    Section {
        name: "Harnesses",
        category: Category::Agents,
        subtitle: "Agent CLIs Krad finds on PATH and starts in chats and terminals",
        rows: vec![
            read_only(
                "Default harness for new chats",
                "Used when a session opens without a template",
                s.default_harness.display_name(),
            ),
            read_only(
                "Agent integration",
                "Teaches Claude Code, Codex and opencode the agents bus through the krad skill",
                "Install",
            ),
            read_only(
                "Custom commands",
                "Configured command overrides",
                s.harness_commands.len().to_string(),
            ),
            read_only(
                "ACP agents",
                "Configured agent integrations",
                s.acp.agents.len().to_string(),
            ),
        ],
    }
}

fn models_section(s: &Settings) -> Section {
    let favorites: usize = s.model_preferences.favorites.values().map(Vec::len).sum();
    let twin = match s.offered_twin {
        OfferedTwin::Native => "Native CLI",
        OfferedTwin::Acp => "ACP twin",
    };
    Section {
        name: "Models",
        category: Category::Agents,
        subtitle: "Model choices across harnesses",
        rows: vec![
            read_only(
                "Favorites",
                "Starred models across harnesses",
                favorites.to_string(),
            ),
            read_only(
                "Default models",
                "Harnesses with a preferred model",
                s.model_preferences.defaults.len().to_string(),
            ),
            cycle(
                "Offered twin",
                "Run Claude Code over its native CLI or ACP twin",
                twin,
                cycle_offered_twin,
            ),
        ],
    }
}

fn gateway_section(s: &Settings) -> Section {
    Section {
        name: "Gateway",
        category: Category::Agents,
        subtitle: "Connection preferences and available overrides",
        rows: vec![
            read_only(
                "Custom endpoint",
                "A server address has been set",
                on(s.gateway.url.is_some()),
            ),
            Row {
                title: "Gateway status",
                detail: "Check reachability through the runtime",
                value: String::new(),
                control: Control::GatewayCheck,
            },
            read_only(
                "Models",
                "Saved model entries",
                s.gateway.models.len().to_string(),
            ),
            read_only(
                "Context windows",
                "Per-model overrides",
                s.gateway.context_windows.len().to_string(),
            ),
        ],
    }
}

fn mcp_section(s: &Settings) -> Section {
    Section {
        name: "MCP servers",
        category: Category::Agents,
        subtitle: "Tool servers that start with every Gateway chat",
        rows: vec![
            read_only(
                "Project trust",
                "Projects with a trust decision",
                s.mcp.projects.len().to_string(),
            ),
            toggle(
                "Code tools",
                "Built-in workspace tools for agent chats",
                s.code_tools == CodeTools::On,
                toggle_code_tools,
            ),
        ],
    }
}

fn skills_section(s: &Settings) -> Section {
    Section {
        name: "Skills & plugins",
        category: Category::Agents,
        subtitle: "Skills, agents and commands offered in chats",
        rows: vec![read_only(
            "Turned off",
            "Entries kept on disk but not offered",
            s.skills.disabled.len().to_string(),
        )],
    }
}

fn tools(s: &Settings) -> [Section; 3] {
    let enabled = s.extensions.iter().filter(|e| e.enabled).count();
    [
        Section {
            name: "Languages",
            category: Category::Development,
            subtitle: "Editor features and language support",
            rows: vec![
                cycle(
                    "Java engine",
                    "Preferred language service",
                    s.java_engine.display_name(),
                    cycle_java_engine,
                ),
                cycle(
                    "Problem lens",
                    "Inline diagnostics",
                    s.editor.problem_lens.display_name(),
                    cycle_problem_lens,
                ),
                toggle(
                    "Minimap",
                    "Source overview",
                    s.editor.minimap == Minimap::Shown,
                    toggle_minimap,
                ),
            ],
        },
        Section {
            name: "Toolchains",
            category: Category::Development,
            subtitle: "Project toolchain preferences",
            rows: vec![toggle(
                "Activation",
                "Activate the selected toolchain",
                s.toolchain_activation.is_on(),
                toggle_toolchain_activation,
            )],
        },
        Section {
            name: "Extensions",
            category: Category::Development,
            subtitle: "Installed extension preferences",
            rows: vec![
                read_only(
                    "Extensions",
                    "Registered extensions",
                    s.extensions.len().to_string(),
                ),
                read_only("Enabled", "Enabled in preferences", enabled.to_string()),
                toggle(
                    "Extension tools",
                    "Expose extension tools to agent chats",
                    s.extension_tools == ExtensionTools::On,
                    toggle_extension_tools,
                ),
            ],
        },
    ]
}

fn integrations(s: &Settings) -> [Section; 4] {
    let sign_in = match s.gitlab.sign_in {
        GitlabSignIn::Browser => "Browser",
        GitlabSignIn::DeviceCode => "Device code",
    };
    let signed = s
        .webhooks
        .hooks
        .iter()
        .filter(|h| h.signing == WebhookSigning::Signed)
        .count();
    [
        Section {
            name: "Krad Connect",
            category: Category::Integrations,
            subtitle: "Use the agents of this computer from Krad on your phone or in a browser",
            rows: Vec::new(),
        },
        Section {
            name: "Code hosts",
            category: Category::Integrations,
            subtitle: "Code host preferences",
            rows: vec![cycle(
                "GitLab sign-in",
                "Authentication method",
                sign_in,
                cycle_gitlab_sign_in,
            )],
        },
        Section {
            name: "Cloud runners",
            category: Category::Integrations,
            subtitle: "Remote execution preferences",
            rows: vec![cycle(
                "Session limit",
                "Cloud sessions that may run at once",
                s.cloud.max_sessions.to_string(),
                cycle_cloud_sessions,
            )],
        },
        Section {
            name: "Webhooks",
            category: Category::Integrations,
            subtitle: "Event delivery configuration",
            rows: vec![
                read_only(
                    "Webhooks",
                    "Configured destinations",
                    s.webhooks.hooks.len().to_string(),
                ),
                read_only(
                    "Signing",
                    "Destinations with signature verification",
                    signed.to_string(),
                ),
                toggle(
                    "API discovery file",
                    "Publish local agents API discovery file",
                    s.api_discovery_file == ApiDiscoveryFile::On,
                    toggle_api_discovery,
                ),
            ],
        },
    ]
}

fn beta(s: &Settings) -> Section {
    let layout = match s.beta.model_picker {
        ModelPickerLayout::Side => "Side",
        ModelPickerLayout::Stacked => "Stacked",
    };
    Section {
        name: "Beta",
        category: Category::System,
        subtitle: "Experimental interface preferences",
        rows: vec![
            cycle(
                "Home",
                "New chat screen with the games across the top",
                s.beta.home.display_name(),
                cycle_home,
            ),
            cycle(
                "Model picker",
                "Where the new Home shows the effort: beside the models or above them",
                layout,
                cycle_model_picker,
            ),
        ],
    }
}
