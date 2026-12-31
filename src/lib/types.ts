export type CatalogSource = "thunderstore" | "hexium";

export interface ThunderstorePackage {
  source?: CatalogSource;
  name: string;
  full_name: string;
  owner: string;
  description: string;
  version_number: string;
  rating_score: number;
  downloads: number;
  is_deprecated: boolean;
  icon: string;
  categories: string[];
  date_updated: string;
}

export interface PackageVersion {
  name: string;
  full_name: string;
  version_number: string;
  dependencies: string[];
  download_url: string;
  downloads: number;
  description: string;
  icon: string;
  date_created: string;
}

export interface PackageDetail {
  source?: CatalogSource;
  name: string;
  full_name: string;
  owner: string;
  package_url: string;
  date_updated: string;
  is_deprecated: boolean;
  rating_score: number;
  versions: PackageVersion[];
  categories: string[];
}

export interface InstalledMod {
  source?: CatalogSource | null;
  full_name: string;
  name: string;
  author: string;
  version: string;
  enabled: boolean;
  description: string;
  icon: string;
  dependencies: string[];
  installed_at: string;
  keep_version?: boolean;
}

export interface Profile {
  name: string;
  description: string;
  catalog_source?: "thunderstore" | "hexium";
  mods: InstalledMod[];
  created_at: string;
  updated_at: string;
}

export interface LeftOutFile {
  path: string;
  reason: string;
}

export interface ProfileExportPreview {
  mods: number;
  manual: string[];
  files: { path: string; size: number; warning: string | null }[];
  left_out: LeftOutFile[];
}

export interface UnavailableMod {
  full_name: string;
  version: string;
  reason: string;
  needed_by: string[];
}

export interface ProfileImportPreview {
  id: number;
  name: string;
  mods: {
    full_name: string;
    version: string;
    enabled: boolean;
    keep_version: boolean;
    source: CatalogSource;
    other_source: boolean;
  }[];
  unavailable: UnavailableMod[];
  manual: string[];
  config_files: string[];
  config_bytes: number;
  left_out: LeftOutFile[];
}

export interface ProfileImportResult {
  profile: Profile;
  config_files: number;
  failed: UnavailableMod[];
}

export interface BepInExStatus {
  installed: boolean;
  version: string | null;
  doorstop_found: boolean;
  config_patched: boolean;
  native_ready: boolean;
}

export interface GameStatus {
  installed: boolean;
  game_path: string | null;
  bepinex_path?: string | null;
  bepinex_installed: boolean;
  active_profile: string;
}

export interface ConfigFileSummary {
  path: string;
  filename: string;
  size: number;
}

export interface ConfigFile {
  path: string;
  filename: string;
  sections: ConfigSection[];
}

export interface ConfigSection {
  name: string;
  entries: ConfigEntry[];
}

export interface ConfigEntry {
  key: string;
  value: string;
  setting_type: string | null;
  default_value: string | null;
  description: string | null;
  acceptable_values: string | null;
  acceptable_value_range: string | null;
}

export interface BackupInfo {
  filename: string;
  profile_name: string;
  created_at: string;
  size: number;
  path: string;
}

export type Page =
  | "setup"
  | "browse"
  | "installed"
  | "modpacks"
  | "config"
  | "profiles"
  | "compatibility"
  | "settings";

export interface Toast {
  id: string;
  type: "success" | "error" | "info" | "warning";
  message: string;
  duration?: number;
}

export type SortOption = "downloads" | "rating" | "updated" | "name";
export type SortDirection = "asc" | "desc";
