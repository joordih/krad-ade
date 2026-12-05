import { describe, expect, it } from "vitest";
import {
  attachmentAsk,
  createNoteCommand,
  createVaultFolderCommand,
  deleteVaultFileCommand,
  renameVaultFileCommand,
  saveAttachmentCommand,
  vaultCommand,
  vaultFilePath,
  vaultRead,
  writeNoteCommand,
} from "./notes";

const ENVIRONMENT = "main";
const ROOT = "/work/krad";

describe("notes commands", () => {
  it("reads the vault for a repository root", () => {
    expect(vaultCommand(ENVIRONMENT, ROOT)).toEqual({
      area: "file",
      environment: ENVIRONMENT,
      ask: { verb: "vault", root: ROOT },
    });
    expect(vaultFilePath(ROOT, "Ideas/Spark.md")).toBe("/work/krad/docs/notes/Ideas/Spark.md");
    expect(vaultFilePath(`${ROOT}/`, "")).toBe("/work/krad/docs/notes");
  });

  it("creates notes and folders in a folder", () => {
    expect(createNoteCommand(ENVIRONMENT, ROOT, "Ideas", "Untitled")).toEqual({
      area: "file",
      environment: ENVIRONMENT,
      ask: { verb: "create_note", root: ROOT, folder: "Ideas", title: "Untitled" },
    });
    expect(createVaultFolderCommand(ENVIRONMENT, ROOT, "", "New folder")).toEqual({
      area: "file",
      environment: ENVIRONMENT,
      ask: { verb: "create_vault_folder", root: ROOT, folder: "", name: "New folder" },
    });
  });

  it("writes, renames and deletes vault files", () => {
    expect(writeNoteCommand(ENVIRONMENT, ROOT, "Plan.md", "# Plan\n")).toEqual({
      area: "file",
      environment: ENVIRONMENT,
      ask: { verb: "write_note", root: ROOT, path: "Plan.md", text: "# Plan\n" },
    });
    expect(renameVaultFileCommand(ENVIRONMENT, ROOT, "Plan.md", "Roadmap.md")).toEqual({
      area: "file",
      environment: ENVIRONMENT,
      ask: { verb: "rename", path: "/work/krad/docs/notes/Plan.md", name: "Roadmap.md" },
    });
    expect(deleteVaultFileCommand(ENVIRONMENT, ROOT, "Plan.md")).toEqual({
      area: "file",
      environment: ENVIRONMENT,
      ask: { verb: "delete", path: "/work/krad/docs/notes/Plan.md" },
    });
  });

  it("builds attachment uploads from the file name", () => {
    expect(attachmentAsk(ROOT, "Pasted image 2.png", [1, 2, 3])).toEqual({
      verb: "save_attachment",
      root: ROOT,
      stem: "Pasted image 2",
      extension: "png",
      bytes: [1, 2, 3],
    });
    expect(saveAttachmentCommand(ENVIRONMENT, ROOT, "shot.png", [4])).toEqual({
      area: "file",
      environment: ENVIRONMENT,
      ask: { verb: "save_attachment", root: ROOT, stem: "shot", extension: "png", bytes: [4] },
    });
    expect(saveAttachmentCommand(ENVIRONMENT, ROOT, "", [])).toBeUndefined();
  });

  it("only accepts vault answers", () => {
    const entries = [{ path: "Plan.md", kind: "note" as const }];
    const notes = [{ path: "Plan.md", text: "# Plan\n" }];
    expect(vaultRead({ kind: "vault", entries, notes })).toEqual({ entries, notes });
    expect(vaultRead({ kind: "done" })).toBeUndefined();
  });
});
