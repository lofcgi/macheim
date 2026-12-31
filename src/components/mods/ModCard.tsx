import { memo } from "react";
import { Check, Download, Loader2, Package } from "lucide-react";
import type { ThunderstorePackage } from "../../lib/types";
import { useModStore } from "../../store/modStore";
import { useAppStore } from "../../store/appStore";
import { installMod, getInstalledMods } from "../../lib/tauri";

interface ModCardProps {
  pkg: ThunderstorePackage;
}

function formatDownloads(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return String(n);
}

/** One row of the catalog. A click anywhere opens the mod; the name is the button for the keyboard. */
function ModCard({ pkg }: ModCardProps) {
  const isInstalled = useModStore((s) => s.installedMods.some((m) => m.full_name === pkg.full_name));
  const isInstalling = useModStore((s) => s.isInstallingMod === pkg.full_name);

  const handleInstall = async (e: React.MouseEvent) => {
    e.stopPropagation();
    if (isInstalled || isInstalling) return;
    const { setInstallingMod, setInstalledMods } = useModStore.getState();
    const { addToast } = useAppStore.getState();

    setInstallingMod(pkg.full_name);
    try {
      await installMod(pkg.full_name, pkg.version_number, pkg.source);
      // Refresh installed mods list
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

  return (
    <article className="row" onClick={() => useModStore.getState().setSelectedPackage(pkg)}>
      {pkg.icon ? (
        <img src={pkg.icon} alt="" className="w-11 h-11 shrink-0 bg-[var(--color-bg-input)] object-cover" loading="lazy" decoding="async" />
      ) : (
        <div className="w-11 h-11 shrink-0 bg-[var(--color-bg-input)] flex items-center justify-center">
          <Package size={20} className="text-[var(--color-text-muted)]" />
        </div>
      )}

      <div className="flex-1 min-w-0">
        <h3 className="leading-none">
          <button className="mod-name block max-w-full truncate cursor-pointer" title={pkg.name}>{pkg.name}</button>
        </h3>
        <p className="mt-px text-[13px] leading-[17px] text-[var(--color-text-secondary)] truncate" title={pkg.description}>
          {pkg.description || "No description"}
        </p>
        <p className="facts mt-0.5">
          <span className="flex items-center gap-1" title="Downloads"><Download size={11} />{formatDownloads(pkg.downloads)}</span>
          <span title="Version">{pkg.version_number}</span>
          <span className="truncate" title="Author and source">{pkg.owner} · {pkg.source === "hexium" ? "Hexium" : "Thunderstore"}</span>
        </p>
      </div>

      {isInstalled ? (
        <span className="flex items-center gap-1 text-[13px] text-[var(--color-success)]"><Check size={14} /> Installed</span>
      ) : (
        <button onClick={handleInstall} disabled={isInstalling} aria-label={isInstalling ? `Installing ${pkg.name}` : `Install ${pkg.name}`} className="plank plank-stone plank-small">
          {isInstalling ? <><Loader2 size={13} className="animate-spin" /> Installing</> : "Install"}
        </button>
      )}
    </article>
  );
}

export default memo(ModCard);
