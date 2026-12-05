import { useEffect, useState } from "react";
import type { AgentPreset } from "../../protocol/AgentPreset";
import type { ProjectTask } from "../../protocol/ProjectTask";
import { repoCommand } from "../../state/commands/repo";
import { runVariantsCommand } from "../../state/commands/variants";
import { harnessIcon, harnessLabel, harnessTone } from "../../state/harnesses";
import { AppStore, LOCAL } from "../../state/store";
import { messageOf } from "../../state/toasts";
import {
  ADD_VARIANT_LABEL,
  CANCEL_LABEL,
  INSTRUCTION_PLACEHOLDER,
  LAUNCH_LABEL,
  LOADING_TASKS,
  MAX_VARIANTS,
  MIN_VARIANTS,
  MODEL_PLACEHOLDER,
  NO_AGENTS_TEXT,
  NO_TASKS,
  NONE_LABEL,
  PROMPT_LABEL,
  PROMPT_PLACEHOLDER,
  PROMPT_ROWS,
  SUBTITLE,
  TASKS_LABEL,
  TEST_TASK_NAME,
  TITLE,
  VARIANTS_LABEL,
  addDraftRow,
  draftProblem,
  draftRows,
  launchOrder,
  removeDraftRow,
  taskText,
  type DraftRow,
} from "../../state/variants";
import { Icon } from "../primitives/Icon";
import { sendCommand } from "../primitives/send";

type TaskState =
  | { state: "loading" }
  | { state: "ready"; tasks: ProjectTask[] }
  | { state: "failed"; message: string };

type Props = {
  store: AppStore;
  environment: string;
  group: number;
  root: string;
  harnesses: readonly AgentPreset[];
  settings: Parameters<typeof harnessLabel>[0];
  onClose: () => void;
  onLaunched: () => void;
};

export function VariantDraft({ store, environment, group, root, harnesses, settings, onClose, onLaunched }: Props) {
  const [prompt, setPrompt] = useState("");
  const [rows, setRows] = useState<DraftRow[]>(() => draftRows(harnesses, harnesses[0]));
  const [task, setTask] = useState<ProjectTask>();
  const [tasks, setTasks] = useState<TaskState>({ state: "loading" });
  const [problem, setProblem] = useState<string>();

  useEffect(() => {
    let cancelled = false;
    setTasks({ state: "loading" });
    setTask(undefined);
    store
      .ask(LOCAL, repoCommand(environment, { verb: "tasks", root }))
      .then((answer) => {
        if (cancelled) return;
        const found = answer.kind === "tasks" ? answer.tasks : [];
        setTasks({ state: "ready", tasks: found });
        setTask(found.find((known) => known.name === TEST_TASK_NAME));
      })
      .catch((error: unknown) => {
        if (cancelled) return;
        setTasks({ state: "failed", message: messageOf(error) });
      });
    return () => {
      cancelled = true;
    };
  }, [store, environment, root]);

  function changeRow(index: number, patch: Partial<DraftRow>) {
    setRows((known) => known.map((row, at) => (at === index ? { ...row, ...patch } : row)));
  }

  function launch() {
    const invalid = draftProblem(prompt, rows) ?? (harnesses.length === 0 ? NO_AGENTS_TEXT : undefined);
    if (invalid) {
      setProblem(invalid);
      return;
    }
    sendCommand(store, LOCAL, runVariantsCommand(environment, group, launchOrder(prompt, rows, task)));
    onLaunched();
    onClose();
  }

  return (
    <div className="variants-sheet-layer">
      <button className="variants-scrim" aria-label="Close variants form" onClick={onClose} />
      <section className="variants-sheet" role="dialog" aria-modal="true" aria-label={TITLE}>
        <header className="variants-sheet-head">
          <h2>{TITLE}</h2>
          <p className="variants-sheet-subtitle">{SUBTITLE}</p>
        </header>
        <div className="variants-sheet-body">
          <label className="variants-field">
            <span className="variants-field-label">{PROMPT_LABEL}</span>
            <textarea
              className="variants-textarea"
              rows={PROMPT_ROWS}
              placeholder={PROMPT_PLACEHOLDER}
              value={prompt}
              onChange={(event) => setPrompt(event.target.value)}
            />
          </label>
          <section className="variants-field">
            <span className="variants-field-label">{VARIANTS_LABEL}</span>
            <div className="variants-draft-rows">
              {rows.map((row, index) => (
                <div className="variants-draft-row" key={index}>
                  <div className="variants-row-tools">
                    <Icon name="workflow-square-10" size="sm" tone="muted" />
                    <div className="variants-harnesses">
                      {harnesses.map((harness) => (
                        <button
                          className={`variants-harness ${row.harness === harness ? "picked" : ""}`}
                          key={harness}
                          onClick={() => changeRow(index, { harness })}
                        >
                          <Icon name={harnessIcon(harness)} tone={harnessTone(harness)} size="sm" />
                          {harnessLabel(settings, harness)}
                        </button>
                      ))}
                    </div>
                    {rows.length > MIN_VARIANTS ? (
                      <button
                        className="icon-button variants-remove"
                        aria-label="Remove variant"
                        onClick={() => setRows(removeDraftRow(rows, index))}
                      >
                        <Icon name="cancel-01" size="sm" tone="muted" />
                      </button>
                    ) : null}
                  </div>
                  <div className="variants-row-fields">
                    <input
                      className="variants-model"
                      placeholder={MODEL_PLACEHOLDER}
                      value={row.model}
                      onChange={(event) => changeRow(index, { model: event.target.value })}
                    />
                    <input
                      className="variants-instruction"
                      placeholder={INSTRUCTION_PLACEHOLDER}
                      value={row.instruction}
                      onChange={(event) => changeRow(index, { instruction: event.target.value })}
                    />
                  </div>
                </div>
              ))}
            </div>
          </section>
          <section className="variants-field">
            <span className="variants-field-label">{TASKS_LABEL}</span>
            <TaskChoices tasks={tasks} selected={task} onSelect={setTask} />
          </section>
        </div>
        <footer className="variants-sheet-foot">
          {problem ? (
            <p className="variants-notice error" role="alert">
              {problem}
            </p>
          ) : null}
          {rows.length < MAX_VARIANTS ? (
            <button className="button variants-add" onClick={() => setRows(addDraftRow(rows, harnesses[0]))}>
              <Icon name="add-01" size="sm" />
              {ADD_VARIANT_LABEL}
            </button>
          ) : null}
          <span className="variants-spacer" />
          <button className="button" onClick={onClose}>
            {CANCEL_LABEL}
          </button>
          <button className="button primary" onClick={launch}>
            {LAUNCH_LABEL}
          </button>
        </footer>
      </section>
    </div>
  );
}

function TaskChoices({
  tasks,
  selected,
  onSelect,
}: {
  tasks: TaskState;
  selected: ProjectTask | undefined;
  onSelect: (task: ProjectTask | undefined) => void;
}) {
  if (tasks.state === "loading") return <p className="variants-note">{LOADING_TASKS}</p>;
  if (tasks.state === "failed") return <p className="variants-notice error">{tasks.message}</p>;
  if (tasks.tasks.length === 0) return <p className="variants-note">{NO_TASKS}</p>;
  return (
    <div className="variants-tasks">
      <button className={`variants-task ${selected ? "" : "picked"}`} onClick={() => onSelect(undefined)}>
        {NONE_LABEL}
      </button>
      {tasks.tasks.map((task) => (
        <button
          className={`variants-task ${selected === task ? "picked" : ""}`}
          key={`${task.name}/${task.program}/${task.args.join(" ")}`}
          onClick={() => onSelect(task)}
        >
          <Icon name="play-circle" size="sm" />
          {taskText(task)}
        </button>
      ))}
    </div>
  );
}
