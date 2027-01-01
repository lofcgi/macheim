import { CANCELLED } from "./cancelled";
import { invoke } from "@tauri-apps/api/core";
import { confirm } from "@tauri-apps/plugin-dialog";
import { useAppStore } from "../store/appStore";
import { useModStore } from "../store/modStore";
import { useProfileStore } from "../store/profileStore";
import type {
  BepInExStatus,
  CatalogSource,
  GameStatus,
  ThunderstorePackage,
  PackageDetail,
  InstalledMod,
  Profile,
  ProfileExportPreview,
  ProfileImportPreview,
  ProfileImportResult,
  ConfigFile,
  ConfigFileSummary,
  BackupInfo,
} from "./types";

// ── Game Detection ──────────────────────────────────────────────

export async function detectGame(): Promise<GameStatus> {
  return invoke<GameStatus>("detect_game");
}

export async function getGameStatus(): Promise<GameStatus> {
  return invoke<GameStatus>("get_game_status");
}

export async function setGamePath(path: string): Promise<GameStatus> {
  return invoke<GameStatus>("set_game_path", { path });
}

// ── BepInEx ─────────────────────────────────────────────────────

export async function installBepinex(): Promise<void> {
  return invoke("install_bepinex");
}

export async function getBepinexStatus(): Promise<BepInExStatus> {
  return invoke<BepInExStatus>("get_bepinex_status");
}

// ── Thunderstore Packages ───────────────────────────────────────

export async function fetchPackages(forceRefresh = false): Promise<ThunderstorePackage[]> {
  return invoke<ThunderstorePackage[]>("fetch_packages", { forceRefresh });
}

/** The list from last time, or null. `recent` means that no download is needed. */
export async function savedPackages(): Promise<{ packages: ThunderstorePackage[]; recent: boolean } | null> {
  return invoke("saved_packages");
}

export async function searchPackages(
  query: string
): Promise<ThunderstorePackage[]> {
  return invoke<ThunderstorePackage[]>("search_packages", { query });
}

export async function getPackageDetails(
  fullName: string, source?: CatalogSource
): Promise<PackageDetail> {
  return invoke<PackageDetail>("get_package_details", { fullName, source });
}

// ── Mod Management ──────────────────────────────────────────────

/** Errors that only need an answer. Each question is asked at most once, and a yes goes along as `flag`. */
const questions = [
  {
    error: /^Installed mods are older than this needs: (.+)\. Nothing was changed\.$/,
    flag: "updateOutdated",
    ask: (mods: string) => `These installed mods are too old for it and have to be updated too:\n\n${mods}\n\nYour settings stay. To leave this profile as it is, cancel and install into a new profile.`,
    options: { title: "Update installed mods?", kind: "warning", okLabel: "Update and install" },
  },
  {
    error: /^Not offered by Thunderstore or Hexium for Valheim any more: (.+)\. Nothing was changed\.$/,
    flag: "withoutMissing",
    ask: (mods: string) => `Neither Thunderstore nor Hexium offers these mods for Valheim any more:\n\n${mods}\n\nMods that need them may not work.`,
    options: { title: "Needed mods are missing", kind: "warning", okLabel: "Install without them" },
  },
] as const;

/** A dialog of the system can't scroll. */
function lines(list: string): string {
  const all = list.split(", ");
  return all.length > 20 ? [...all.slice(0, 19), `and ${all.length - 19} more`].join("\n") : all.join("\n");
}

async function invokeAsking(command: string, args: Record<string, unknown>): Promise<InstalledMod[]> {
  for (;;) {
    try {
      return await invoke<InstalledMod[]>(command, args);
    } catch (error) {
      const question = questions.find((q) => !(q.flag in args) && q.error.test(String(error)));
      const mods = question?.error.exec(String(error))?.[1];
      if (!question || !mods) throw error;
      if (!await confirm(question.ask(lines(mods)), question.options)) throw CANCELLED;
      args = { ...args, [question.flag]: true };
    }
  }
}

export async function installMod(fullName: string, version: string, source?: CatalogSource): Promise<InstalledMod[]> {
  return invokeAsking("install_mod", { fullName, version, source });
}

export interface ModUpdate { full_name: string; name: string; current_version: string; latest_version: string }
/** A mod that gets no more updates in its catalog, while its author goes on in the other one. */
export interface MovedMod extends ModUpdate { source: CatalogSource }
export interface UpdateCheck { updates: ModUpdate[]; moved: MovedMod[]; unsupported: string[] }
export async function checkModUpdates(): Promise<UpdateCheck> {
  return invoke<UpdateCheck>("check_mod_updates");
}
export async function changeModVersion(fullName: string, version: string, source?: CatalogSource): Promise<InstalledMod[]> {
  return invokeAsking("change_mod_version", { fullName, version, source });
}

export async function uninstallMod(fullName: string): Promise<void> {
  return invoke("uninstall_mod", { fullName });
}

export async function toggleMod(fullName: string, enable: boolean): Promise<void> {
  return invoke("toggle_mod", { fullName, enable });
}

export async function setKeepVersion(fullName: string, keep: boolean): Promise<void> {
  return invoke("set_keep_version", { fullName, keep });
}

export async function getInstalledMods(): Promise<InstalledMod[]> {
  return invoke<InstalledMod[]>("get_installed_mods");
}

export async function installModpack(fullName: string, version: string, source?: CatalogSource): Promise<InstalledMod[]> {
  return invokeAsking("install_modpack", { fullName, version, source });
}

export interface SyncResult {
  reinstalled: string[];
  failed: string[];
  cleaned: string[];
}

export async function syncMods(cleanUnmanaged = false, approvedUnmanaged: string[] = []): Promise<SyncResult> {
  return invoke<SyncResult>("sync_mods", { cleanUnmanaged: cleanUnmanaged === true, approvedUnmanaged });
}

export async function listUnmanagedMods(): Promise<string[]> {
  return invoke<string[]>("list_unmanaged_mods");
}

// ── Profiles ────────────────────────────────────────────────────

export async function listProfiles(): Promise<Profile[]> {
  return invoke<Profile[]>("list_profiles");
}

export async function createProfile(name: string, catalogSource = "thunderstore"): Promise<Profile> {
  return invoke<Profile>("create_profile", { name, catalogSource });
}

export async function switchProfile(name: string): Promise<void> {
  await invoke("switch_profile", { name });
  useProfileStore.getState().setActiveProfile(name);
  useModStore.setState({ packages: [], selectedPackage: null, packageError: null });
  useAppStore.getState().setGameStatus(await getGameStatus());
  useModStore.getState().setInstalledMods(await getInstalledMods());
  useProfileStore.getState().setProfiles(await listProfiles());
}

export async function getActiveProfile(): Promise<string> { return invoke("get_active_profile"); }

export async function deleteProfile(name: string): Promise<void> {
  return invoke("delete_profile", { name });
}

export async function previewProfileExport(name: string): Promise<ProfileExportPreview> {
  return invoke<ProfileExportPreview>("preview_profile_export", { name });
}

export async function exportProfile(name: string, path: string, files: string[]): Promise<void> {
  return invoke("export_profile", { name, path, files });
}

export async function previewProfileImport(from: { path: string } | { code: string }): Promise<ProfileImportPreview> {
  return invoke<ProfileImportPreview>("preview_profile_import", from);
}

export async function importProfile(id: number, name: string, withConfigs: boolean): Promise<ProfileImportResult> {
  return invoke<ProfileImportResult>("import_profile", { id, name, withConfigs });
}

export async function cancelProfileImport(id: number): Promise<void> {
  return invoke("cancel_profile_import", { id });
}

/** Uploads the list and these settings to Thunderstore. Anyone with the code can read them. */
export async function createProfileCode(name: string, files: string[]): Promise<string> {
  return invoke<string>("create_profile_code", { name, files });
}

// ── Mods from files ─────────────────────────────────────────────

export interface LocalModPreview {
  full_name: string;
  version: string | null;
  description: string;
  dlls: string[];
  needs: { full_name: string; version: string }[];
  /** Installed mods that are too old for it, such as "Team-Mod 1.0.0 → 1.2.0". */
  updates: string[];
  /** Mods it needs that no catalog offers. */
  missing: string[];
  replaces: string | null;
}

export async function previewLocalMod(path: string): Promise<LocalModPreview> {
  return invoke<LocalModPreview>("preview_local_mod", { path });
}

export async function installLocalMod(path: string, profileName: string): Promise<InstalledMod[]> {
  return invoke<InstalledMod[]>("install_local_mod", { path, profileName });
}

// ── AI agents ───────────────────────────────────────────────────

export type Agent = "claude" | "codex";
export interface AgentSetup { command: string; claude: boolean; codex: boolean }

export async function getAgentSetup(): Promise<AgentSetup> {
  return invoke<AgentSetup>("get_agent_setup");
}

export async function installAgentSkill(agent: Agent): Promise<void> {
  return invoke("install_agent_skill", { agent });
}

// ── Config Editor ───────────────────────────────────────────────

export async function getConfigFiles(): Promise<ConfigFileSummary[]> {
  return invoke<ConfigFileSummary[]>("get_config_files");
}

export async function getConfig(path: string): Promise<ConfigFile> {
  return invoke<ConfigFile>("get_config", { path });
}

export async function saveConfig(config: ConfigFile): Promise<void> {
  return invoke("save_config", { config });
}

// ── Backups ─────────────────────────────────────────────────────

export async function createBackup(): Promise<BackupInfo> {
  return invoke<BackupInfo>("create_backup");
}

export async function listBackups(): Promise<BackupInfo[]> {
  return invoke<BackupInfo[]>("list_backups");
}

export async function restoreBackup(filename: string): Promise<void> {
  return invoke("restore_backup", { filename });
}

// ── Launch ──────────────────────────────────────────────────────

/** Starts the game without Rosetta (true), with it (false), or without it where that works (null). Returns whether Rosetta was left out. */
export async function launchModded(native: boolean | null = null): Promise<boolean> {
  return invoke<boolean>("launch_modded", { native });
}

export async function nativeLaunchAvailable(): Promise<boolean> {
  return invoke<boolean>("native_launch_available");
}

export async function nativeLaunchReady(): Promise<boolean> {
  return invoke<boolean>("native_launch_ready");
}

/** Mods with Intel-only code. Empty when Play Modded uses Rosetta anyway. */
export async function modsThatNeedRosetta(): Promise<string[]> {
  return invoke<string[]>("mods_that_need_rosetta");
}

export async function launchVanilla(): Promise<void> {
  return invoke("launch_vanilla");
}

/** With `moveTo`, the mods come from that catalog from now on. */
export async function updateMods(targets: [string, string][], profileName: string, moveTo?: CatalogSource): Promise<InstalledMod[]> {
  return invokeAsking("update_mods", { targets, profileName, moveTo });
}

export type DownloadCdn = "automatic" | "cloudflare" | "google" | "hetzner";
export async function getDownloadCdn(): Promise<DownloadCdn> { return invoke("get_download_cdn"); }
export async function setDownloadCdn(cdn: DownloadCdn): Promise<void> { return invoke("set_download_cdn", { cdn }); }
