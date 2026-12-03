import type { Settings } from "../../protocol/Settings";
import { planUsageOf, spendingOf, worktreesOf } from "../../state/settings";
import { NumberRow, SelectRow, SettingsCard, TextRow } from "./SettingsControls";

type Part = "spending" | "worktrees";

export function WorkspaceSection({
  part,
  settings,
  onChange,
}: {
  part: Part;
  settings: Settings;
  onChange: (patch: Partial<Settings>) => void;
}) {
  const worktrees = worktreesOf(settings);
  const spending = spendingOf(settings);
  const plan = planUsageOf(settings);

  if (part === "spending") {
    return (
      <>
        <SettingsCard title="Spending" hint="Budgets apply to each group.">
          <NumberRow
            label="Budget per group"
            hint="In dollars. Leave empty for no budget."
            value={spending.group_budget ?? undefined}
            min={0}
            onChange={(group_budget) => onChange({ spending: { ...spending, group_budget: group_budget ?? null } })}
          />
          <NumberRow
            label="Warn at"
            hint="Percent of the budget."
            value={spending.warn_at}
            min={0}
            max={100}
            onChange={(warn_at) => onChange({ spending: { ...spending, warn_at: warn_at ?? 80 } })}
          />
        </SettingsCard>
        <SettingsCard title="Plan usage">
          <SelectRow
            label="Usage bar"
            value={plan.indicator}
            options={[
              { value: "Shown", label: "Shown" },
              { value: "Hidden", label: "Hidden" },
            ]}
            onChange={(indicator) => onChange({ plan_usage: { ...plan, indicator: indicator as typeof plan.indicator } })}
          />
          <NumberRow
            label="Warn at"
            hint="Percent of the plan window."
            value={plan.warn_at}
            min={0}
            max={100}
            onChange={(warn_at) => onChange({ plan_usage: { ...plan, warn_at: warn_at ?? 80 } })}
          />
          <SelectRow
            label="Resume after the limit"
            value={plan.auto_resume}
            options={[
              { value: "Off", label: "Off" },
              { value: "On", label: "On" },
            ]}
            onChange={(auto_resume) => onChange({ plan_usage: { ...plan, auto_resume: auto_resume as typeof plan.auto_resume } })}
          />
        </SettingsCard>
      </>
    );
  }

  const custom = typeof worktrees.folder === "object" ? worktrees.folder.custom : undefined;
  return (
    <>
      <SettingsCard title="Worktrees">
        <SelectRow
          label="Remove worktrees"
          value={worktrees.cleanup}
          options={[
            { value: "keep", label: "Keep them" },
            { value: "remove_when_merged", label: "Remove when merged" },
          ]}
          onChange={(cleanup) => onChange({ worktrees: { ...worktrees, cleanup: cleanup as typeof worktrees.cleanup } })}
        />
        <SelectRow
          label="Confirm removal"
          value={worktrees.confirm_removal}
          options={[
            { value: "when_changed", label: "When they changed" },
            { value: "never", label: "Never" },
          ]}
          onChange={(confirm_removal) =>
            onChange({ worktrees: { ...worktrees, confirm_removal: confirm_removal as typeof worktrees.confirm_removal } })
          }
        />
        <SelectRow
          label="Worktree folder"
          value={custom !== undefined ? "custom" : "beside_repository"}
          options={[
            { value: "beside_repository", label: "Beside the repository" },
            { value: "custom", label: "A custom folder" },
          ]}
          onChange={(folder) =>
            onChange({
              worktrees: {
                ...worktrees,
                folder: folder === "custom" ? { custom: custom ?? "" } : "beside_repository",
              },
            })
          }
        />
        {custom !== undefined ? (
          <TextRow
            label="Custom folder"
            value={custom}
            placeholder="/Users/you/worktrees"
            onChange={(value) => onChange({ worktrees: { ...worktrees, folder: { custom: value } } })}
          />
        ) : null}
        <TextRow
          label="Branch prefix"
          value={worktrees.branch_prefix ?? ""}
          placeholder="krad/"
          onChange={(branch_prefix) => onChange({ worktrees: { ...worktrees, branch_prefix } })}
        />
        <SelectRow
          label="Base branch"
          value={worktrees.base}
          options={[
            { value: "current_head", label: "The current HEAD" },
            { value: "default_branch", label: "The default branch" },
          ]}
          onChange={(base) => onChange({ worktrees: { ...worktrees, base: base as typeof worktrees.base } })}
        />
        <SelectRow
          label="Fetch first"
          value={worktrees.fetch}
          options={[
            { value: "off", label: "No" },
            { value: "fetch_first", label: "Yes" },
          ]}
          onChange={(fetch) => onChange({ worktrees: { ...worktrees, fetch: fetch as typeof worktrees.fetch } })}
        />
        <SelectRow
          label="Copy env files"
          value={worktrees.env_files}
          options={[
            { value: "skip", label: "Skip" },
            { value: "copy", label: "Copy" },
          ]}
          onChange={(env_files) => onChange({ worktrees: { ...worktrees, env_files: env_files as typeof worktrees.env_files } })}
        />
      </SettingsCard>
      <SettingsCard title="Archive">
        <SelectRow
          label="Keep archived"
          hint="How long Archive keeps closed sessions and chats."
          value={settings.archive_retention ?? "always"}
          options={[
            { value: "always", label: "Always" },
            { value: "seven_days", label: "Seven days" },
            { value: "thirty_days", label: "Thirty days" },
            { value: "ninety_days", label: "Ninety days" },
            { value: "not_at_all", label: "Do not keep them" },
          ]}
          onChange={(value) => onChange({ archive_retention: value as Settings["archive_retention"] })}
        />
      </SettingsCard>
    </>
  );
}
