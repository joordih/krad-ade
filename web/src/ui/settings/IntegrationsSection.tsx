import { useState } from "react";
import type { AcpAgent } from "../../protocol/AcpAgent";
import type { AppEventKind } from "../../protocol/AppEventKind";
import type { McpServer } from "../../protocol/McpServer";
import type { McpVariable } from "../../protocol/McpVariable";
import type { Settings } from "../../protocol/Settings";
import type { SkillKey } from "../../protocol/SkillKey";
import type { SkillKind } from "../../protocol/SkillKind";
import type { Webhook } from "../../protocol/Webhook";
import { testWebhookCommand } from "../../state/commands/settings";
import { acpOf, mcpOf, nextWebhookId, skillsOf, webhooksOf } from "../../state/settings";
import { LOCAL, type AppStore } from "../../state/store";
import { sendCommand } from "../primitives/send";
import { SelectRow, SettingsCard, SettingsRow, TextRow, ToggleRow } from "./SettingsControls";

const EVENT_KINDS: readonly { kind: AppEventKind; label: string }[] = [
  { kind: "agent_started", label: "Agent started" },
  { kind: "agent_waiting", label: "Agent waiting" },
  { kind: "agent_finished", label: "Agent finished" },
  { kind: "worktree_created", label: "Worktree created" },
  { kind: "worktree_removed", label: "Worktree removed" },
  { kind: "session_opened", label: "Session opened" },
  { kind: "session_closed", label: "Session closed" },
  { kind: "git_changed", label: "Git changed" },
  { kind: "review_sent", label: "Review sent" },
  { kind: "ci_failed", label: "CI failed" },
  { kind: "ci_passed", label: "CI passed" },
  { kind: "merge_request_opened", label: "Merge request opened" },
  { kind: "variants_started", label: "Variants started" },
  { kind: "variants_finished", label: "Variants finished" },
  { kind: "variant_winner_chosen", label: "Variant winner chosen" },
  { kind: "ping", label: "Ping" },
];

const SKILL_KINDS = [
  { value: "skill", label: "Skill" },
  { value: "agent", label: "Agent" },
  { value: "command", label: "Command" },
] as const;

type Props = {
  part: "mcp" | "acp" | "skills" | "webhooks";
  store: AppStore;
  environment: string | undefined;
  settings: Settings;
  onChange: (patch: Partial<Settings>) => void;
};

function transportSummary(server: McpServer): string {
  if (server.transport.type === "http") return server.transport.url;
  return [server.transport.command, ...(server.transport.args ?? [])].join(" ");
}

function parseEnv(text: string): McpVariable[] {
  return text
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line.includes("="))
    .map((line) => {
      const at = line.indexOf("=");
      return { name: line.slice(0, at).trim(), value: { plain: line.slice(at + 1).trim() } };
    });
}

function showEnv(env: McpVariable[] | undefined): string {
  return (env ?? [])
    .map((entry) => `${entry.name}=${entry.value === "secret" ? "********" : entry.value.plain}`)
    .join("\n");
}

function McpPart({ settings, onChange }: Pick<Props, "settings" | "onChange">) {
  const mcp = mcpOf(settings);
  const servers = mcp.servers ?? [];
  const [name, setName] = useState("");
  const [kind, setKind] = useState<"stdio" | "http">("stdio");
  const [command, setCommand] = useState("");
  const [address, setAddress] = useState("");
  const [args, setArgs] = useState("");

  function update(next: McpServer[]): void {
    onChange({ mcp: { ...mcp, servers: next } });
  }

  function add(): void {
    if (name.trim() === "") return;
    const server: McpServer =
      kind === "http"
        ? { name: name.trim(), transport: { type: "http", url: address.trim() }, state: "enabled" }
        : {
            name: name.trim(),
            transport: { type: "stdio", command: command.trim(), args: args.split(/\s+/).filter(Boolean) },
            state: "enabled",
          };
    update([...servers.filter((known) => known.name !== server.name), server]);
    setName("");
    setCommand("");
    setAddress("");
    setArgs("");
  }

  return (
    <>
      <SettingsCard title="Servers" hint="MCP servers start with every Gateway chat.">
        {servers.map((server) => (
          <SettingsRow key={server.name} label={server.name} hint={transportSummary(server)}>
            <div className="settings-actions">
              <button
                className="button"
                type="button"
                onClick={() =>
                  update(
                    servers.map((known) =>
                      known.name === server.name
                        ? { ...known, state: known.state === "enabled" ? "disabled" : "enabled" }
                        : known,
                    ),
                  )
                }
              >
                {server.state === "enabled" ? "Disable" : "Enable"}
              </button>
              <button
                className="button"
                type="button"
                onClick={() => update(servers.filter((known) => known.name !== server.name))}
              >
                Remove
              </button>
            </div>
          </SettingsRow>
        ))}
        {servers.length === 0 ? <p className="settings-note">No MCP servers configured.</p> : null}
      </SettingsCard>
      <SettingsCard title="Add server">
        <TextRow label="Name" value={name} onChange={setName} placeholder="context7" />
        <SelectRow
          label="Transport"
          value={kind}
          options={[
            { value: "stdio", label: "Command (stdio)" },
            { value: "http", label: "Address (HTTP)" },
          ]}
          onChange={(value) => setKind(value as "stdio" | "http")}
        />
        {kind === "stdio" ? (
          <>
            <TextRow label="Command" value={command} onChange={setCommand} placeholder="npx" />
            <TextRow label="Arguments" value={args} onChange={setArgs} placeholder="-y package" />
          </>
        ) : (
          <TextRow label="Address" value={address} onChange={setAddress} placeholder="https://example.test/mcp" />
        )}
        <SettingsRow label="Add">
          <button className="button primary" type="button" disabled={name.trim() === ""} onClick={add}>
            Add server
          </button>
        </SettingsRow>
      </SettingsCard>
    </>
  );
}

function AcpPart({ settings, onChange }: Pick<Props, "settings" | "onChange">) {
  const acp = acpOf(settings);
  const agents = acp.agents ?? [];
  const [form, setForm] = useState({ id: "", name: "", program: "", args: "", terminal: "", env: "" });

  function update(next: AcpAgent[]): void {
    onChange({ acp: { ...acp, agents: next } });
  }

  function edit(agent: AcpAgent): void {
    setForm({
      id: agent.id,
      name: agent.name,
      program: agent.program,
      args: (agent.args ?? []).join(" "),
      terminal: agent.terminal ?? "",
      env: showEnv(agent.env),
    });
  }

  function save(): void {
    if (form.id.trim() === "" || form.name.trim() === "" || form.program.trim() === "") return;
    const agent: AcpAgent = {
      id: form.id.trim(),
      name: form.name.trim(),
      program: form.program.trim(),
      args: form.args.split(/\s+/).filter(Boolean),
      terminal: form.terminal.trim() === "" ? null : form.terminal,
      env: parseEnv(form.env),
    };
    update([...agents.filter((known) => known.id !== agent.id), agent]);
    setForm({ id: "", name: "", program: "", args: "", terminal: "", env: "" });
  }

  return (
    <>
      <SettingsCard title="Your agents" hint="ACP agents the runtime can start. Run over ACP where a built-in agent supports it.">
        {agents.map((agent) => (
          <SettingsRow key={agent.id} label={agent.name} hint={`${agent.program} ${(agent.args ?? []).join(" ")}`}>
            <div className="settings-actions">
              <button className="button" type="button" onClick={() => edit(agent)}>
                Edit
              </button>
              <button className="button" type="button" onClick={() => update(agents.filter((known) => known.id !== agent.id))}>
                Remove
              </button>
            </div>
          </SettingsRow>
        ))}
        {agents.length === 0 ? <p className="settings-note">No ACP agents configured.</p> : null}
      </SettingsCard>
      <SettingsCard title={agents.some((agent) => agent.id === form.id) ? "Edit agent" : "Add agent"}>
        <TextRow label="Id" value={form.id} onChange={(id) => setForm({ ...form, id })} placeholder="gemini-cli" />
        <TextRow label="Name" value={form.name} onChange={(name) => setForm({ ...form, name })} placeholder="Gemini CLI" />
        <TextRow label="Program" value={form.program} onChange={(program) => setForm({ ...form, program })} placeholder="gemini" />
        <TextRow label="Arguments" value={form.args} onChange={(args) => setForm({ ...form, args })} placeholder="--acp" />
        <TextRow
          label="Terminal command"
          hint="Leave empty to run the agent headless."
          value={form.terminal}
          onChange={(terminal) => setForm({ ...form, terminal })}
        />
        <TextRow
          label="Environment"
          hint="One NAME=value per line. Secrets are stored with the settings."
          value={form.env}
          onChange={(env) => setForm({ ...form, env })}
        />
        <SettingsRow label="Save agent">
          <button
            className="button primary"
            type="button"
            disabled={form.id.trim() === "" || form.name.trim() === "" || form.program.trim() === ""}
            onClick={save}
          >
            {agents.some((agent) => agent.id === form.id) ? "Save agent" : "Add agent"}
          </button>
        </SettingsRow>
      </SettingsCard>
    </>
  );
}

function SkillsPart({ settings, onChange }: Pick<Props, "settings" | "onChange">) {
  const skills = skillsOf(settings);
  const disabled = skills.disabled ?? [];
  const [kind, setKind] = useState<SkillKind>("skill");
  const [name, setName] = useState("");

  function update(next: SkillKey[]): void {
    onChange({ skills: { ...skills, disabled: next } });
  }

  function add(): void {
    if (name.trim() === "") return;
    update([...disabled.filter((key) => key.kind !== kind || key.name !== name.trim()), { kind, name: name.trim() }]);
    setName("");
  }

  return (
    <>
      <SettingsCard title="Disabled skills" hint="Skills listed here stay hidden from agents. Skills come from Claude Code and the shared skill folder.">
        {disabled.map((key) => (
          <SettingsRow key={`${key.kind}:${key.name}`} label={key.name} hint={key.kind}>
            <button className="button" type="button" onClick={() => update(disabled.filter((known) => known !== key))}>
              Enable
            </button>
          </SettingsRow>
        ))}
        {disabled.length === 0 ? <p className="settings-note">Every skill is enabled.</p> : null}
      </SettingsCard>
      <SettingsCard title="Disable a skill">
        <SelectRow label="Kind" value={kind} options={SKILL_KINDS} onChange={(value) => setKind(value as SkillKind)} />
        <TextRow label="Name" value={name} onChange={setName} placeholder="Skill name" />
        <SettingsRow label="Disable">
          <button className="button" type="button" disabled={name.trim() === ""} onClick={add}>
            Disable skill
          </button>
        </SettingsRow>
      </SettingsCard>
    </>
  );
}

function WebhookPart({ store, environment, settings, onChange }: Omit<Props, "part">) {
  const webhooks = webhooksOf(settings);
  const hooks = webhooks.hooks ?? [];
  const [name, setName] = useState("");
  const [url, setUrl] = useState("");
  const [kinds, setKinds] = useState<AppEventKind[]>(["agent_finished"]);
  const [signed, setSigned] = useState(false);

  function update(next: Webhook[]): void {
    onChange({ webhooks: { ...webhooks, hooks: next } });
  }

  function toggleKind(kind: AppEventKind): void {
    setKinds((shown) => (shown.includes(kind) ? shown.filter((known) => known !== kind) : [...shown, kind]));
  }

  function add(): void {
    if (name.trim() === "" || url.trim() === "") return;
    const id = nextWebhookId(settings);
    const hook: Webhook = {
      id,
      name: name.trim(),
      url: url.trim(),
      kinds,
      signing: signed ? "signed" : "unsigned",
    };
    onChange({ webhooks: { ...webhooks, hooks: [...hooks, hook], last_id: id } });
    setName("");
    setUrl("");
  }

  return (
    <>
      <SettingsCard title="Webhooks" hint="Send event deliveries to an address. Test deliveries show their outcome as a toast.">
        {hooks.map((hook) => (
          <SettingsRow key={hook.id} label={hook.name} hint={`${hook.url} · ${hook.kinds.length} events · ${hook.signing}`}>
            <div className="settings-actions">
              <button
                className="button"
                type="button"
                disabled={environment === undefined}
                onClick={() => environment && sendCommand(store, LOCAL, testWebhookCommand(hook.id, environment))}
              >
                Send test
              </button>
              <button
                className="button"
                type="button"
                onClick={() => update(hooks.filter((known) => known.id !== hook.id))}
              >
                Remove
              </button>
            </div>
          </SettingsRow>
        ))}
        {hooks.length === 0 ? <p className="settings-note">No webhooks configured.</p> : null}
      </SettingsCard>
      <SettingsCard title="Add webhook">
        <TextRow label="Name" value={name} onChange={setName} placeholder="Build finished" />
        <TextRow label="Address" value={url} onChange={setUrl} placeholder="https://example.test/hook" />
        <ToggleRow label="Sign deliveries" hint="Signed deliveries include a signature the receiver can verify." checked={signed} onChange={setSigned} />
        <SettingsRow label="Events">
          <div className="settings-checks">
            {EVENT_KINDS.map((event) => (
              <label className="settings-check" key={event.kind}>
                <input type="checkbox" checked={kinds.includes(event.kind)} onChange={() => toggleKind(event.kind)} />
                <span>{event.label}</span>
              </label>
            ))}
          </div>
        </SettingsRow>
        <SettingsRow label="Add">
          <button className="button primary" type="button" disabled={name.trim() === "" || url.trim() === ""} onClick={add}>
            Add webhook
          </button>
        </SettingsRow>
      </SettingsCard>
    </>
  );
}

export function IntegrationsSection({ part, store, environment, settings, onChange }: Props) {
  if (part === "mcp") return <McpPart settings={settings} onChange={onChange} />;
  if (part === "acp") return <AcpPart settings={settings} onChange={onChange} />;
  if (part === "skills") return <SkillsPart settings={settings} onChange={onChange} />;
  return <WebhookPart store={store} environment={environment} settings={settings} onChange={onChange} />;
}
