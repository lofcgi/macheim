import { useEffect, useState } from "react";
import { Download, Loader2, Sparkles, X } from "lucide-react";
import { getInstalledMods, installMod, nativeLaunchAvailable } from "../../lib/tauri";
import { loadCatalog } from "../../lib/catalog";
import { useAppStore } from "../../store/appStore";
import { useModStore } from "../../store/modStore";

export const SHADER_HELPER = "DrummerCraig-ShaderHelperForMac";
const DISMISSED = "macheim.shader-helper-banner-dismissed";

// The banner only gets more persistent without storage, so a failure here is not an error.
function wasDismissed() {
  try { return localStorage.getItem(DISMISSED) !== null; } catch { return false; }
}
function rememberDismissed() {
  try { localStorage.setItem(DISMISSED, "1"); } catch { /* shown again next time */ }
}

/** Installs the newest Thunderstore release through the same path as Browse Mods. */
function useInstallShaderHelper() {
  const installingMod = useModStore((s) => s.isInstallingMod);
  const addToast = useAppStore((s) => s.addToast);

  async function install() {
    if (useModStore.getState().isInstallingMod) return;
    const { setInstallingMod, setInstalledMods } = useModStore.getState();
    setInstallingMod(SHADER_HELPER);
    try {
      if (!useModStore.getState().packages.length) await loadCatalog();
      const { packages, packageError } = useModStore.getState();
      const pkg = packages.find((p) => p.full_name === SHADER_HELPER && p.source === "thunderstore");
      if (!pkg) throw packageError ?? "it is not in the Thunderstore catalog right now.";
      await installMod(pkg.full_name, pkg.version_number, pkg.source);
      setInstalledMods(await getInstalledMods());
      addToast({ type: "success", message: `Installed ${pkg.name} ${pkg.version_number}` });
    } catch (err) {
      addToast({ type: "error", message: `Failed to install ShaderHelperForMac: ${err}` });
    } finally {
      setInstallingMod(null);
    }
  }
  return { install, installing: installingMod === SHADER_HELPER, busy: installingMod !== null };
}

function useAppleSilicon() {
  const [appleSilicon, setAppleSilicon] = useState<boolean | null>(null);
  useEffect(() => {
    nativeLaunchAvailable().then(setAppleSilicon).catch(() => setAppleSilicon(false));
  }, []);
  return appleSilicon;
}

function InstallButton() {
  const { install, installing, busy } = useInstallShaderHelper();
  return (
    <button
      onClick={() => void install()}
      disabled={busy}
      className="shrink-0 inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md text-xs font-medium
        bg-[var(--color-accent-primary)] text-white hover:bg-[var(--color-accent-primary-hover)]
        disabled:opacity-50 transition-colors cursor-pointer"
    >
      {installing ? <Loader2 size={14} className="animate-spin" /> : <Download size={14} />}
      {installing ? "Installing..." : "Install ShaderHelperForMac"}
    </button>
  );
}

/** One line above the installed mods, until the mod is installed or the line is dismissed. */
export function ShaderHelperBanner() {
  const appleSilicon = useAppleSilicon();
  const installed = useModStore((s) => s.installedMods.some((m) => m.full_name === SHADER_HELPER));
  const [dismissed, setDismissed] = useState(wasDismissed);
  if (!appleSilicon || installed || dismissed) return null;
  return (
    <div
      role="region"
      aria-label="Recommended mod"
      className="flex items-center gap-4 mb-6 px-4 py-3 rounded-xl text-sm border border-[var(--color-accent-amber)]/40 bg-[var(--color-accent-amber)]/5"
    >
      <Sparkles size={18} className="shrink-0 text-[var(--color-accent-amber)]" />
      <p className="flex-1 min-w-0 text-[var(--color-text-secondary)]">
        <strong className="text-[var(--color-text-primary)]">Recommended for your Mac:</strong>{" "}
        ShaderHelperForMac fixes many modded items and effects that show up pink on macOS.
      </p>
      <InstallButton />
      <button
        onClick={() => { rememberDismissed(); setDismissed(true); }}
        aria-label="Dismiss recommendation"
        className="p-1 rounded hover:bg-[var(--color-bg-card)] transition-colors cursor-pointer"
      >
        <X size={14} className="text-[var(--color-text-muted)]" />
      </button>
    </div>
  );
}

/** Mac Compatibility page: what the mod does and whether this profile has it. */
export function ShaderHelperCard() {
  const appleSilicon = useAppleSilicon();
  const mod = useModStore((s) => s.installedMods.find((m) => m.full_name === SHADER_HELPER));
  const setInstalledMods = useModStore((s) => s.setInstalledMods);
  const [loaded, setLoaded] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => {
    getInstalledMods()
      .then((mods) => { setInstalledMods(mods); setLoaded(true); })
      .catch((e) => setError(String(e)));
  }, [setInstalledMods]);

  let state = null;
  if (error) {
    state = <p role="alert" className="text-sm text-[var(--color-error)] break-words">{error}</p>;
  } else if (loaded && mod) {
    state = (
      <p role="status" className="text-sm">
        {mod.enabled
          ? `ShaderHelperForMac ${mod.version} is installed in this profile.`
          : `ShaderHelperForMac ${mod.version} is installed but turned off. Turn it on in Installed Mods if modded items look pink.`}
        {mod.version.startsWith("3.") && " Macheim no longer asks for 3.3.0, so you can update it with Check updates in Installed Mods."}
      </p>
    );
  } else if (loaded && appleSilicon) {
    state = (
      <div className="flex items-center justify-between gap-4">
        <p role="status" className="text-sm"><strong>Recommended.</strong> This profile doesn't have it yet.</p>
        <InstallButton />
      </div>
    );
  } else if (loaded && appleSilicon === false) {
    state = <p role="status" className="text-sm">Macheim only recommends it on Apple Silicon, where it was tested. You can still install it from Browse Mods.</p>;
  }

  return (
    <section className="rounded-xl border border-[var(--color-border-default)] bg-[var(--color-bg-card)] p-5 space-y-3">
      <h4 className="font-semibold flex items-center gap-2">
        <Sparkles size={18} className="text-[var(--color-accent-amber)]" /> ShaderHelperForMac
      </h4>
      <p className="text-sm text-[var(--color-text-secondary)]">
        Many Valheim mods only include Windows shaders, so their items and effects show up solid pink on a Mac.
        ShaderHelperForMac, a separate mod by DrummerCraig, swaps those shaders while the game runs. It can't fix every mod.
      </p>
      {state}
      <p className="text-xs text-[var(--color-text-muted)]">
        It is downloaded from Thunderstore into this profile like any other mod. Update it, turn it off or remove it in Installed Mods.
      </p>
    </section>
  );
}
