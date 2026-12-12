import { invoke, isTauri } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { PDFDataRangeTransport } from "./vendor/pdf.mjs";
import type {
  DocumentInfo,
  DocumentKind,
  ReadingState,
  RecentFile,
} from "./types";
export const desktop = isTauri();
const browserFiles = new Map<string, Uint8Array>();
const key = (id: string, kind: string) => `limbo:${kind}:${id}`;
const extensions: Record<string, DocumentKind> = {
  pdf: "pdf",
  pptx: "pptx",
  docx: "docx",
  xlsx: "xlsx",
  png: "image",
  jpg: "image",
  jpeg: "image",
  webp: "image",
  bmp: "image",
  gif: "image",
  txt: "text",
  md: "markdown",
  markdown: "markdown",
};
export const isOffice = (kind: DocumentKind) =>
  kind === "pptx" || kind === "docx" || kind === "xlsx";
export async function openBatch<T>(
  files: T[],
  openFile: (file: T) => Promise<DocumentInfo>,
) {
  const documents: DocumentInfo[] = [];
  const errors: string[] = [];
  for (const file of files) {
    try {
      documents.push(await openFile(file));
    } catch (error) {
      errors.push(
        `${file instanceof File ? file.name : file}: ${String(error).replace(/^Error: /, "")}`,
      );
    }
  }
  return { documents, errors };
}
export async function chooseFiles() {
  if (desktop) {
    const paths = await open({
      multiple: true,
      filters: [
        { name: "Supported files", extensions: Object.keys(extensions) },
      ],
    });
    return paths
      ? openBatch(Array.isArray(paths) ? paths : [paths], openPath)
      : { documents: [], errors: [] };
  }
  return new Promise<{ documents: DocumentInfo[]; errors: string[] }>(
    (resolve) => {
      const input = document.createElement("input");
      input.type = "file";
      input.accept = Object.keys(extensions)
        .map((ext) => "." + ext)
        .join(",");
      input.multiple = true;
      input.onchange = async () =>
        resolve(
          await openBatch(Array.from(input.files || []), openBrowserFile),
        );
      input.addEventListener("cancel", () =>
        resolve({ documents: [], errors: [] }),
      );
      input.click();
    },
  );
}
export async function openBrowserFile(file: File): Promise<DocumentInfo> {
  const kind = extensions[file.name.split(".").at(-1)?.toLowerCase() || ""];
  if (!kind) throw new Error("Unsupported file type.");
  if (kind === "image" && file.size > 64 * 1024 * 1024)
    throw new Error("Images up to 64 MiB are supported.");
  if ((kind === "text" || kind === "markdown") && file.size > 4 * 1024 * 1024)
    throw new Error("Text files up to 4 MiB are supported.");
  const bytes = new Uint8Array(await file.arrayBuffer());
  const hash = await crypto.subtle.digest("SHA-256", bytes);
  const identity = Array.from(new Uint8Array(hash))
    .map((x) => x.toString(16).padStart(2, "0"))
    .join("");
  browserFiles.set(identity, bytes);
  return {
    id: identity,
    identity,
    name: file.name,
    size: file.size,
    path: file.name,
    modified: file.lastModified,
    kind,
  };
}
export const openPath = (path: string): Promise<DocumentInfo> =>
  invoke("open_document", { path });
export const prepareOffice = (id: string) =>
  invoke<number>("prepare_office", { id });
export async function locateLibreOffice() {
  const path = await open({
    filters: [{ name: "LibreOffice executable", extensions: ["exe", "com"] }],
  });
  if (!path || typeof path !== "string") return false;
  await invoke("set_libreoffice", { path });
  return true;
}
async function readRange(
  id: string,
  begin: number,
  end: number,
  preview = false,
) {
  return new Uint8Array(
    await invoke<ArrayBuffer>("read_document", { id, begin, end, preview }),
  );
}
export async function readLocal(info: DocumentInfo) {
  if (!desktop) return browserFiles.get(info.id)!.slice();
  const result = new Uint8Array(info.size);
  for (let begin = 0; begin < info.size; begin += 8 * 1024 * 1024)
    result.set(
      await readRange(
        info.id,
        begin,
        Math.min(begin + 8 * 1024 * 1024, info.size),
      ),
      begin,
    );
  return result;
}
export class NativeRange extends PDFDataRangeTransport {
  private stopped = false;
  constructor(
    private info: DocumentInfo,
    initial: Uint8Array,
    private fail: (error: Error) => void,
    private preview: boolean,
  ) {
    super(info.size, initial, false);
    this.transportReady(null);
  }
  requestDataRange(begin: number, end: number) {
    readRange(this.info.id, begin, end, this.preview)
      .then((bytes) => {
        if (!this.stopped) this.onDataRange(begin, bytes);
      })
      .catch((e) => {
        if (!this.stopped) this.fail(new Error(String(e)));
      });
  }
  abort() {
    this.stopped = true;
  }
}
export async function source(
  info: DocumentInfo,
  fail: (e: Error) => void,
  previewSize?: number,
) {
  if (!desktop && isOffice(info.kind))
    throw new Error("Open this Office file in the Windows app.");
  if (!desktop) return { data: browserFiles.get(info.id)!.slice() };
  const size = previewSize ?? info.size;
  const initial = await readRange(
    info.id,
    0,
    Math.min(size, 65536),
    previewSize !== undefined,
  );
  return {
    range: new NativeRange(
      { ...info, size },
      initial,
      fail,
      previewSize !== undefined,
    ),
    length: size,
    disableAutoFetch: true,
    disableStream: true,
  };
}
export async function readState(
  info: DocumentInfo,
): Promise<ReadingState | null> {
  const text = desktop
    ? await invoke<string | null>("read_record", {
        identity: info.identity,
        kind: "reading",
      })
    : localStorage.getItem(key(info.identity, "reading"));
  try {
    return text ? JSON.parse(text) : null;
  } catch {
    return null;
  }
}
export async function writeState(info: DocumentInfo, state: ReadingState) {
  const value = JSON.stringify(state);
  if (desktop)
    await invoke("write_record", {
      identity: info.identity,
      kind: "reading",
      value,
    });
  else localStorage.setItem(key(info.identity, "reading"), value);
}
export async function readDraft(
  info: DocumentInfo,
): Promise<Uint8Array | null> {
  if (desktop) {
    const bytes = await invoke<ArrayBuffer>("read_draft", { id: info.id });
    return bytes.byteLength ? new Uint8Array(bytes) : null;
  }
  const encoded = localStorage.getItem(key(info.identity, "draft"));
  return encoded
    ? Uint8Array.from(atob(encoded), (c) => c.charCodeAt(0))
    : null;
}
export async function writeDraft(info: DocumentInfo, bytes: Uint8Array) {
  if (desktop)
    await invoke("write_draft", bytes, { headers: { "x-limbo-id": info.id } });
  else {
    let encoded = "";
    for (let i = 0; i < bytes.length; i += 8192)
      encoded += String.fromCharCode(...bytes.subarray(i, i + 8192));
    localStorage.setItem(key(info.identity, "draft"), btoa(encoded));
  }
}
export async function exportPdf(info: DocumentInfo, bytes: Uint8Array) {
  if (desktop) {
    const path = await save({
      defaultPath: info.name.replace(/\.[^.]+$/, "") + " — annotated.pdf",
      filters: [{ name: "PDF", extensions: ["pdf"] }],
    });
    if (path)
      await invoke("export_document", {
        id: info.id,
        path,
        bytes: Array.from(bytes),
      });
  } else {
    const url = URL.createObjectURL(
      new Blob([bytes.slice().buffer], { type: "application/pdf" }),
    );
    const a = document.createElement("a");
    a.href = url;
    a.download = info.name.replace(/\.[^.]+$/, "") + " — annotated.pdf";
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 10000);
  }
}
export async function recentFiles(): Promise<RecentFile[]> {
  if (desktop) return invoke("recent_files");
  try {
    return JSON.parse(localStorage.getItem("limbo:recents") || "[]");
  } catch {
    return [];
  }
}
export async function clearRecents() {
  if (desktop) await invoke("clear_recents");
  else localStorage.removeItem("limbo:recents");
}
export async function externalLink(url: string) {
  if (!/^https?:\/\//i.test(url) && !/^mailto:/i.test(url)) return;
  if (desktop) await openUrl(url);
  else window.open(url, "_blank", "noopener,noreferrer");
}
