import { useEffect, useState } from "react";
import { AlertTriangle, CheckCircle, Clock, Download, ExternalLink, Loader2, Package, Star } from "lucide-react";
import type { ThunderstorePackage, PackageDetail } from "../../lib/types";
import { useModStore } from "../../store/modStore";
import { useAppStore } from "../../store/appStore";
import { changeModVersion, uninstallMod, getInstalledMods, getPackageDetails } from "../../lib/tauri";
import { confirm } from "@tauri-apps/plugin-dialog";
import { formatDate, formatDownloads } from "../../lib/format";
import SidePanel from "../common/SidePanel";

interface ModDetailProps {
  pkg: ThunderstorePackage;
  onClose: () => void;
}

export default function ModDetail({ pkg, onClose }: ModDetailProps) {
  const installedMods = useModStore((s) => s.installedMods);
  const isInstallingMod = useModStore((s) => s.isInstallingMod);
  const setInstallingMod = useModStore((s) => s.setInstallingMod);
  const setInstalledMods = useModStore((s) => s.setInstalledMods);
  const addToast = useAppStore((s) => s.addToast);

  const [detail, setDetail] = useState<PackageDetail | null>(null);
  const [loadingDetail, setLoadingDetail] = useState(true);
  const [detailError, setDetailError] = useState<string | null>(null);
  const [selectedVersion, setSelectedVersion] = useState(pkg.version_number);

  // Fetch full details on mount
  useEffect(() => {
    let cancelled = false;
    async function load() {
      setLoadingDetail(true);
      setDetailError(null);
      try {
        const d = await getPackageDetails(pkg.full_name, pkg.source);
        if (!cancelled) setDetail(d);
      } catch (err) {
        if (!cancelled) setDetailError(String(err));
      } finally {
        if (!cancelled) setLoadingDetail(false);
      }
    }
    load();
    return () => { cancelled = true; };
  }, [pkg.full_name, pkg.source]);

  const installed = installedMods.find((m) => m.full_name === pkg.full_name);
  const isInstalled = installed !== undefined;
  const isInstalling = isInstallingMod === pkg.full_name;

  const latestVersion = detail?.versions?.find(v => v.version_number === selectedVersion);
  const dependencies = latestVersion?.dependencies?.filter(
    (d) => !d.startsWith("denikson-BepInExPack")
  ) ?? [];

  const handleInstall = async () => {
    if (isInstalling || !latestVersion) return;
    if (isInstalled && !await confirm(`Change ${pkg.name} to v${selectedVersion}? Keep the same versions as your server. Existing configuration and disabled state are preserved.`, { title: "Change mod version", kind: "warning" })) return;
    setInstallingMod(pkg.full_name);
    try {
      await changeModVersion(pkg.full_name, selectedVersion, pkg.source);
      const mods = await getInstalledMods();
      setInstalledMods(mods);
      addToast({ type: "success", message: `Installed ${pkg.name}` });
    } catch (err) {
      addToast({
        type: "error",
        message: `Failed to install ${pkg.name}: ${err}`,
      });
    } finally {
      setInstallingMod(null);
    }
  };

  const handleUninstall = async () => {
    try {
      await uninstallMod(pkg.full_name);
      const mods = await getInstalledMods();
      setInstalledMods(mods);
      addToast({ type: "info", message: `Uninstalled ${pkg.name}` });
    } catch (err) {
      addToast({
        type: "error",
        message: `Failed to uninstall ${pkg.name}: ${err}`,
      });
    }
  };

  const thunderstoreUrl = detail?.package_url ?? `https://thunderstore.io/c/valheim/p/${pkg.owner}/${pkg.name}/`;

  return (
    <SidePanel
      title="Mod Details"
      onClose={onClose}
      footer={
        installed ? (
          <>
            <p className="mr-auto flex items-center gap-2 text-sm text-[var(--color-success)]">
              <CheckCircle size={16} /> Installed (v{installed.version})
            </p>
            <button onClick={handleUninstall} className="plank plank-stone plank-danger">Uninstall</button>
          </>
        ) : (
          <button onClick={handleInstall} disabled={isInstalling || !latestVersion} className="plank">
            {isInstalling ? <><Loader2 size={16} className="animate-spin" /> Installing...</> : <><Download size={16} /> Install v{selectedVersion}</>}
          </button>
        )
      }
    >
      <div className="flex items-start gap-4">
        {pkg.icon ? (
          <img src={pkg.icon} alt="" className="w-20 h-20 shrink-0 bg-[var(--color-bg-input)] object-cover" />
        ) : (
          <div className="w-20 h-20 shrink-0 bg-[var(--color-bg-input)] flex items-center justify-center">
            <Package size={32} className="text-[var(--color-text-muted)]" />
          </div>
        )}
        <div className="min-w-0">
          <h3 className="text-[26px]! leading-tight break-words">{pkg.name}</h3>
          <p>by {pkg.owner} · {pkg.source === "hexium" ? "Hexium" : "Thunderstore"}</p>
          <div className="flex flex-wrap gap-x-4 mt-1 text-[13px] text-[var(--color-text-muted)]">
            <span className="flex items-center gap-1" title="Downloads"><Download size={13} />{formatDownloads(pkg.downloads)}</span>
            <span className="flex items-center gap-1" title="Rating"><Star size={13} />{pkg.rating_score}</span>
            <span className="flex items-center gap-1" title="Updated"><Clock size={13} />{formatDate(pkg.date_updated)}</span>
          </div>
        </div>
      </div>

      {installed && <p>Installed source: {installed.source ?? "manual / unknown"}. Source switching is not automatic.</p>}
      {pkg.full_name === "denikson-BepInExPack_Valheim" && <p role="note" className="note">BepInEx is the shared loader, not a regular mod. Install it from Setup.</p>}

      <section>
        <h3>Description</h3>
        <p className="mt-1 whitespace-pre-wrap break-words">{pkg.description || "No description available."}</p>
      </section>

      {pkg.categories && pkg.categories.length > 0 && (
        <section>
          <h3>Categories</h3>
          <p className="mt-1">{pkg.categories.join(" · ")}</p>
        </section>
      )}

      {loadingDetail && <p className="flex items-center gap-2"><Loader2 size={16} className="animate-spin" /> Loading details...</p>}
      {detailError && (
        <p role="alert" className="note flex gap-2"><AlertTriangle size={16} className="mt-0.5 shrink-0 text-[var(--color-warning)]" /> Could not load full details: {detailError}</p>
      )}

      {detail && detail.versions.length > 0 && (
        <section>
          <label htmlFor="mod-version" className="block font-display text-[18px] font-semibold text-[var(--color-text-primary)]">Version to install</label>
          <div className="mt-2 flex items-center gap-2">
            <select id="mod-version" value={selectedVersion} onChange={(e) => setSelectedVersion(e.target.value)} className="input w-44">
              {detail.versions.map((v) => <option key={v.version_number} value={v.version_number}>{v.version_number}</option>)}
            </select>
            {installed && (
              <button onClick={handleInstall} disabled={isInstalling || installed.version === selectedVersion} className="plank plank-small">
                {isInstalling ? "Installing..." : `Install v${selectedVersion}`}
              </button>
            )}
          </div>
          <h3 className="mt-5 mb-2">Version History ({detail.versions.length})</h3>
          <ul className="list max-h-52 overflow-y-auto" tabIndex={0} aria-label="Version History">
            {detail.versions.slice(0, 15).map((v, i) => (
              <li key={v.version_number} className="flex items-baseline gap-3 px-3 py-1.5">
                <span className="flex-1 text-[var(--color-text-primary)] tabular-nums">
                  v{v.version_number}
                  {i === 0 && <span className="tag ml-2 text-[var(--color-accent-primary)]!">LATEST</span>}
                </span>
                <span className="text-[13px] tabular-nums">{formatDownloads(v.downloads)}</span>
                <span className="w-24 text-right text-[13px] tabular-nums">{formatDate(v.date_created)}</span>
              </li>
            ))}
          </ul>
        </section>
      )}

      {dependencies.length > 0 && (
        <section>
          <h3 className="mb-2">Dependencies ({dependencies.length})</h3>
          <ul className="list max-h-52 overflow-y-auto" tabIndex={0} aria-label="Dependencies">
            {dependencies.map((dep) => {
              const parts = dep.split("-");
              const [name, version] = parts.length >= 3 ? [parts.slice(0, -1).join("-"), parts[parts.length - 1]] : [dep, ""];
              return (
                <li key={dep} className="flex items-baseline gap-3 px-3 py-1.5">
                  <span className="flex-1 min-w-0 truncate text-[var(--color-text-primary)]">{name}</span>
                  <span className="text-[13px] tabular-nums">{version}</span>
                </li>
              );
            })}
          </ul>
        </section>
      )}

      <a href={thunderstoreUrl} target="_blank" rel="noopener noreferrer" className="link inline-flex items-center gap-1.5">
        <ExternalLink size={14} /> View on source website
      </a>
    </SidePanel>
  );
}
