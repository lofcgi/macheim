import { useEffect, useState } from "react";
import { ChevronDown, Loader2, Package, Pin, RefreshCw, Search, Trash2 } from "lucide-react";
import { ListSkeleton } from "../common/LoadingSkeleton";
import { useModStore } from "../../store/modStore";
import { checkModUpdates, updateMods, type ModUpdate, type UpdateCheck } from "../../lib/tauri";
import { useProfileStore } from "../../store/profileStore";
import { useAppStore } from "../../store/appStore";
import { confirm } from "@tauri-apps/plugin-dialog";
import { loadCatalog } from "../../lib/catalog";
import type { InstalledMod } from "../../lib/types";
import { ShaderHelperBanner } from "../compatibility/ShaderHelper";
import InstallFile from "./InstallFile";
import AbandonedMods from "./AbandonedMods";
import {
  getInstalledMods,
  toggleMod,
  setKeepVersion,
  uninstallMod,
  syncMods,
  listUnmanagedMods,
} from "../../lib/tauri";

export default function InstalledModList() {
  const activeProfile = useProfileStore(s => s.activeProfile);
  const installedMods = useModStore((s) => s.installedMods);
  const setInstalledMods = useModStore((s) => s.setInstalledMods);
  const isLoading = useModStore((s) => s.isLoadingInstalled);
  const setLoading = useModStore((s) => s.setLoadingInstalled);
  const addToast = useAppStore((s) => s.addToast);
  const [localSearch, setLocalSearch] = useState("");
  const [togglingMod, setTogglingMod] = useState<string | null>(null);
  const [uninstallingMod, setUninstallingMod] = useState<string | null>(null);
  const [syncing, setSyncing] = useState(false);
  const [updates, setUpdates] = useState<ModUpdate[]>([]);
  const [abandoned, setAbandoned] = useState<Omit<UpdateCheck, "updates">>({ moved: [], unsupported: [] });
  const [checking, setChecking] = useState(false);
  const [updating, setUpdating] = useState<string | null>(null);
  const [openingVersions, setOpeningVersions] = useState<string | null>(null);

  async function openVersions(mod: InstalledMod) {
    setOpeningVersions(mod.full_name);
    try {
      if (!useModStore.getState().packages.length) await loadCatalog();
      const { packages, packageError, setSelectedPackage } = useModStore.getState();
      const pkg = packages.find(p => p.full_name === mod.full_name && p.source === mod.source);
      if (pkg) setSelectedPackage(pkg);
      else addToast({ type: "error", message: packageError ? `Catalog download failed: ${packageError}` : `${mod.name} is not listed in the ${mod.source} catalog.` });
    } finally { setOpeningVersions(null); }
  }

  async function checkUpdates() {
    setChecking(true);
    try {
      const result = await checkModUpdates();
      if (useProfileStore.getState().activeProfile !== activeProfile) return;
      const { updates, ...rest } = result;
      setUpdates(updates);
      setAbandoned(rest);
      addToast({ type: "info", message: updates.length ? `${updates.length === 1 ? "1 update" : `${updates.length} updates`} available. Check server/modpack requirements before updating.` : "No newer versions found in this profile's catalog." });
    } catch (err) { addToast({ type: "error", message: `Update check failed: ${err}` }); }
    finally { setChecking(false); }
  }

  async function applyUpdate(update: ModUpdate) {
    if (!await confirm(`Update ${update.name} from ${update.current_version} to ${update.latest_version}? Your server or modpack may require the current version.`, { title: "Update mod", kind: "warning" })) return;
    setUpdating(update.full_name);
    try {
      const mods = await updateMods([[update.full_name, update.latest_version]], activeProfile);
      if (useProfileStore.getState().activeProfile !== activeProfile) return;
      setInstalledMods(mods);
      setUpdates(current => current.filter(item => item.full_name !== update.full_name));
      addToast({ type: "success", message: `Updated ${update.name}` });
    } catch (err) { addToast({ type: "error", message: `Update failed: ${err}` }); }
    finally { setUpdating(null); }
  }

  async function applyAllUpdates() {
    if (!updates.length || updating !== null) return;
    if (!await confirm(`Update all ${updates.length} listed mods in ${activeProfile}?\n${updates.map(u => `${u.name}: ${u.current_version} → ${u.latest_version}`).join("\n")}\n\nYour server or modpack may require the current versions. All downloads are staged before replacing files.`, { title: "Update all mods", kind: "warning" })) return;
    setUpdating("batch");
    try {
      const mods = await updateMods(updates.map(u => [u.full_name, u.latest_version]), activeProfile);
      if (useProfileStore.getState().activeProfile !== activeProfile) return;
      setInstalledMods(mods); setUpdates([]);
      addToast({ type: "success", message: "All selected updates installed." });
    } catch (err) { addToast({ type: "error", message: `Batch update failed: ${err}` }); }
    finally { setUpdating(null); }
  }

  useEffect(() => {
    let cancelled = false;
    async function load() {
      setLoading(true);
      try {
        const mods = await getInstalledMods();
        if (!cancelled) setInstalledMods(mods);
      } catch (err) {
        if (!cancelled) {
          addToast({
            type: "error",
            message: `Failed to load installed mods: ${err}`,
          });
        }
      } finally {
        if (!cancelled) setLoading(false);
      }
    }
    load();
    return () => {
      cancelled = true;
    };
  }, [setInstalledMods, setLoading, addToast]);

  const handleToggle = async (fullName: string, currentEnabled: boolean) => {
    setTogglingMod(fullName);
    try {
      await toggleMod(fullName, !currentEnabled);
      setInstalledMods(
        installedMods.map((m) =>
          m.full_name === fullName ? { ...m, enabled: !currentEnabled } : m
        )
      );
    } catch (err) {
      addToast({
        type: "error",
        message: `Failed to toggle mod: ${err}`,
      });
    } finally {
      setTogglingMod(null);
    }
  };

  const handleKeepVersion = async (mod: InstalledMod) => {
    const keep = !mod.keep_version;
    try {
      await setKeepVersion(mod.full_name, keep);
      setInstalledMods(useModStore.getState().installedMods.map((m) => m.full_name === mod.full_name ? { ...m, keep_version: keep } : m));
      // A list from an earlier check may still offer an update for it.
      if (keep) setUpdates((current) => current.filter((u) => u.full_name !== mod.full_name));
    } catch (err) {
      addToast({ type: "error", message: `Failed to change ${mod.name}: ${err}` });
    }
  };

  const handleUninstall = async (fullName: string, name: string) => {
    setUninstallingMod(fullName);
    try {
      await uninstallMod(fullName);
      setInstalledMods(installedMods.filter((m) => m.full_name !== fullName));
      addToast({ type: "info", message: `Uninstalled ${name}` });
    } catch (err) {
      addToast({
        type: "error",
        message: `Failed to uninstall ${name}: ${err}`,
      });
    } finally {
      setUninstallingMod(null);
    }
  };

  const filtered = localSearch.trim()
    ? installedMods.filter((m) => {
        const q = localSearch.toLowerCase();
        return (
          m.name.toLowerCase().includes(q) ||
          m.full_name.toLowerCase().includes(q) ||
          m.author.toLowerCase().includes(q)
        );
      })
    : installedMods;

  const enabledCount = installedMods.filter((m) => m.enabled).length;
  const disabledCount = installedMods.length - enabledCount;

  if (isLoading && installedMods.length === 0) {
    return <ListSkeleton rows={16} />;
  }

  if (installedMods.length === 0) {
    return (
      <div className="camp h-full p-10">
        <div className="scene" aria-hidden="true">
          <img src="/art/camp-dark.webp" alt="" /><img className="lit" src="/art/camp-lit.webp" alt="" />
          <i className="fire" /><i className="goat goat-sleep" />
        </div>
        <h3 className="mb-3 text-[52px] leading-none font-carved">No mods installed</h3>
        <p className="mb-4 max-w-sm text-base text-[var(--color-text-primary)]">
          Go to Browse Mods or Modpacks to install some.
        </p>
        <InstallFile />
      </div>
    );
  }

  return (
    <div>
      <div className="bar">
        <label className="field flex-1 min-w-44 max-w-sm">
          <Search size={16} className="shrink-0" />
          <input
            type="text"
            value={localSearch}
            onChange={(e) => setLocalSearch(e.target.value)}
            placeholder="Search installed mods..."
            aria-label="Search installed mods"
          />
        </label>
        <p className="text-[13px] text-[var(--color-text-secondary)] whitespace-nowrap">
          {installedMods.length} mods total, {enabledCount} enabled{disabledCount > 0 && `, ${disabledCount} disabled`}
        </p>
        <div className="flex flex-wrap items-center gap-1 ml-auto">
          <InstallFile />
          <button onClick={checkUpdates} disabled={checking || updating !== null} className="plank plank-stone plank-small">{checking ? "Checking updates..." : "Check updates"}</button>
          {updates.length > 0 && <button onClick={() => void applyAllUpdates()} disabled={checking || updating !== null} className="plank plank-small">{updating === "batch" ? "Staging updates..." : `Update all (${updates.length})`}</button>}
          <button
            onClick={async () => {
              setSyncing(true);
              try {
                // Check for unmanaged mods before cleaning
                const unmanaged = await listUnmanagedMods();
                let doClean = false;
                if (unmanaged.length > 0) {
                  doClean = await confirm(
                    `The following ${unmanaged.length} mod(s) will be moved to BepInEx/.macheim-clean-backups (recoverable):\n\n` +
                    unmanaged.join("\n") +
                    "\n\nProceed with cleanup?",
                    { title: "Remove Unmanaged Mods?", kind: "warning" }
                  );
                  if (!doClean) return;
                }
                const result = await syncMods(doClean, doClean ? unmanaged : []);
                const msgs: string[] = [];
                if (result.reinstalled.length > 0) msgs.push(`${result.reinstalled.length} reinstalled`);
                if (result.cleaned.length > 0) msgs.push(`${result.cleaned.length} cleaned`);
                if (result.failed.length > 0) msgs.push(`${result.failed.length} failed`);
                addToast({
                  type: result.failed.length > 0 ? "warning" : "success",
                  message: `Sync complete: ${msgs.join(", ") || "all up to date"}`,
                });
                const mods = await getInstalledMods();
                setInstalledMods(mods);
              } catch (err) {
                addToast({ type: "error", message: `Sync failed: ${err}` });
              } finally {
                setSyncing(false);
              }
            }}
            disabled={syncing}
            className="plank plank-stone plank-small"
          >
            {syncing ? <Loader2 size={13} className="animate-spin" /> : <RefreshCw size={13} />}
            {syncing ? "Syncing..." : "Sync & Clean"}
          </button>
        </div>
      </div>

      <ShaderHelperBanner />
      <AbandonedMods {...abandoned} installed={installedMods} profile={activeProfile} busy={updating !== null} setBusy={(busy) => setUpdating(busy ? "batch" : null)} />

      <div className="ledger">
        <div className="head" aria-hidden="true">
          <span className="col-span-2">Mod</span><span className="px-2">Version</span><span>Author and source</span><span>On</span><span />
        </div>
        {filtered.map((mod) => {
          const canChange = mod.source && mod.full_name !== "denikson-BepInExPack_Valheim";
          const update = updates.find((u) => u.full_name === mod.full_name && u.current_version === mod.version);
          return (
            <div key={mod.full_name} className={`row ${mod.enabled ? "" : "off"}`}>
              {mod.icon ? (
                <img src={mod.icon} alt="" className="w-7 h-7 bg-[var(--color-bg-input)] object-cover" loading="lazy" decoding="async" />
              ) : (
                <div className="w-7 h-7 bg-[var(--color-bg-input)] flex items-center justify-center">
                  <Package size={15} className="text-[var(--color-text-muted)]" />
                </div>
              )}

              <div className="what flex items-baseline gap-2.5 min-w-0">
                <h4 className="mod-name truncate" title={mod.name}>{mod.name}</h4>
                {!mod.enabled && <span className="tag">DISABLED</span>}
                {mod.keep_version && <span className="tag text-[var(--color-accent-primary)]">VERSION KEPT</span>}
              </div>

              <div className="flex items-center gap-1 min-w-0 text-[13px] tabular-nums">
                {canChange ? (
                  <button onClick={() => void openVersions(mod)} disabled={openingVersions !== null} title="Change version" aria-label={`Change version of ${mod.name}, now ${mod.version}`} className="version">
                    <span className="truncate">{mod.version}</span>
                    {openingVersions === mod.full_name ? <Loader2 size={13} className="animate-spin shrink-0" /> : <ChevronDown size={13} className="shrink-0" />}
                  </button>
                ) : (
                  <span className="px-2 truncate">{mod.version}</span>
                )}
                {canChange && (
                  <button
                    onClick={() => void handleKeepVersion(mod)}
                    disabled={updating !== null}
                    aria-pressed={!!mod.keep_version}
                    aria-label={`Keep version of ${mod.name}`}
                    title={mod.keep_version ? "Allow updates: offer updates for this mod again" : "Keep version: leave this mod out of update checks and Update all"}
                    className="tool"
                  >
                    <Pin size={14} fill={mod.keep_version ? "currentColor" : "none"} />
                  </button>
                )}
              </div>

              <div className="who flex items-center gap-3 min-w-0 text-[13px] text-[var(--color-text-muted)]">
                <span className="flex-1 truncate">by {mod.author} · {mod.source === "thunderstore" ? "Thunderstore" : mod.source === "hexium" ? "Hexium" : "manual / unknown"}</span>
                {update && <button onClick={() => void applyUpdate(update)} disabled={updating !== null} className="plank plank-small">{updating === update.full_name ? "Updating..." : `Update to ${update.latest_version}`}</button>}
              </div>

              <button
                role="switch"
                aria-checked={mod.enabled}
                aria-label={mod.name}
                onClick={() => handleToggle(mod.full_name, mod.enabled)}
                disabled={togglingMod === mod.full_name}
                className="bolt"
                title={mod.enabled ? "Disable mod" : "Enable mod"}
              />

              <button
                onClick={() => handleUninstall(mod.full_name, mod.name)}
                disabled={uninstallingMod === mod.full_name}
                className="tool tool-danger"
                aria-label={`Uninstall ${mod.name}`}
                title="Uninstall"
              >
                <Trash2 size={15} />
              </button>
            </div>
          );
        })}

        {filtered.length === 0 && localSearch.trim() && (
          <div className="flex flex-col items-center py-14 text-sm text-[var(--color-text-secondary)]">
            <i className="goat mb-4" aria-hidden="true" />
            No mods matching "{localSearch}"
          </div>
        )}
      </div>
    </div>
  );
}
