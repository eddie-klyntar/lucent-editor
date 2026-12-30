import type {
  AppInfo, DirListing, Inspection, LoadedSettings, OpenOutcome, RecoveryEntry,
  RecoveryMeta, RecoverySnapshot, SaveArgs, SaveReceipt, Session, Settings, TextDocPayload,
} from "../types";
import { browserBackend } from "./browserFallback";
import { invoke, isTauri, readRangeRaw } from "./tauri";

export const backend = {
  isNative: isTauri,

  getSettings(): Promise<LoadedSettings> {
    return isTauri() ? invoke("get_settings") : browserBackend.getSettings();
  },
  saveSettings(settings: Settings): Promise<void> {
    return isTauri() ? invoke("save_settings", { settings }) : browserBackend.saveSettings(settings);
  },
  getAppInfo(): Promise<AppInfo> {
    return isTauri() ? invoke("get_app_info") : browserBackend.getAppInfo();
  },
  listInstalledFonts(): Promise<string[]> {
    return isTauri()
      ? invoke("list_installed_fonts")
      : Promise.resolve(["Cascadia Code", "Cascadia Mono", "Consolas", "Courier New", "Lucida Console"]);
  },
  inspectFile(path: string): Promise<Inspection> {
    return isTauri() ? invoke("inspect_file", { path }) : browserBackend.inspectFile(path);
  },
  openFile(path: string, allowLarge: boolean): Promise<OpenOutcome> {
    return isTauri() ? invoke("open_file", { path, allowLarge }) : browserBackend.openFile(path, allowLarge);
  },
  openWithEncoding(path: string, encoding: string): Promise<TextDocPayload> {
    return isTauri() ? invoke("open_with_encoding", { path, encoding }) : browserBackend.openWithEncoding(path, encoding);
  },
  readRange(path: string, offset: number, len: number): Promise<Uint8Array> {
    return isTauri() ? readRangeRaw(path, offset, len) : browserBackend.readRange(path, offset, len);
  },
  saveText(args: SaveArgs): Promise<SaveReceipt> {
    return isTauri() ? invoke("save_text", { ...args }) : browserBackend.saveText(args);
  },
  listDir(path: string, excluded: string[]): Promise<DirListing> {
    return isTauri() ? invoke("list_dir", { path, excluded }) : browserBackend.listDir(path, excluded);
  },
  canonicalPath(path: string): Promise<string> {
    return isTauri() ? invoke("canonical_path", { path }) : browserBackend.canonicalPath(path);
  },
  searchBytes(path: string, needle: Uint8Array, from: number, forward: boolean, wrap: boolean, searchId: number): Promise<number | null> {
    const args = { path, needle: Array.from(needle), from, forward, wrap, searchId };
    return isTauri() ? invoke("search_bytes", args) : browserBackend.searchBytes(path, args.needle, from, forward, wrap);
  },
  cancelSearch(searchId: number): Promise<void> {
    return isTauri() ? invoke("cancel_search", { searchId }) : browserBackend.cancelSearch(searchId);
  },
  listRecovery(): Promise<RecoveryEntry[]> {
    return isTauri() ? invoke("list_recovery") : browserBackend.listRecovery();
  },
  writeRecovery(meta: RecoveryMeta, content: string): Promise<void> {
    return isTauri() ? invoke("write_recovery", { meta, content }) : browserBackend.writeRecovery(meta, content);
  },
  readRecovery(id: string): Promise<RecoverySnapshot> {
    return isTauri() ? invoke("read_recovery", { id }) : browserBackend.readRecovery(id);
  },
  discardRecovery(id: string): Promise<void> {
    return isTauri() ? invoke("discard_recovery", { id }) : browserBackend.discardRecovery(id);
  },
  discardAllRecovery(): Promise<void> {
    return isTauri() ? invoke("discard_all_recovery") : browserBackend.discardAllRecovery();
  },
  loadSession(): Promise<Session> {
    return isTauri() ? invoke("load_session") : browserBackend.loadSession();
  },
  saveSession(session: Session): Promise<void> {
    return isTauri() ? invoke("save_session", { session }) : browserBackend.saveSession(session);
  },
};
