import { AlertTriangle } from "lucide-react";
import { confirm } from "@tauri-apps/plugin-dialog";
import { updateMods, type MovedMod } from "../../lib/tauri";
import { useAppStore } from "../../store/appStore";
import { useModStore } from "../../store/modStore";
import { useProfileStore } from "../../store/profileStore";
import type { InstalledMod } from "../../lib/types";

const catalog = { thunderstore: "Thunderstore", hexium: "Hexium" };
const count = (n: number) => (n === 1 ? "1 mod is" : `${n} mods are`);

interface Props {
  moved: MovedMod[];
  unsupported: string[];
  installed: InstalledMod[];
  profile: string;
  busy: boolean;
  setBusy: (busy: boolean) => void;
}

/** Result of an update check: mods that get no more updates where they were installed from. */
export default function AbandonedMods({ moved, unsupported, installed, profile, busy, setBusy }: Props) {
  const addToast = useAppStore((s) => s.addToast);
  const setInstalledMods = useModStore((s) => s.setInstalledMods);
  // The list may be older than the last change.
  const open = moved.filter((m) => installed.some((i) => i.full_name === m.full_name && i.source !== m.source && !i.keep_version));
  const gone = unsupported.filter((name) => installed.some((i) => i.full_name === name));
  if (!open.length && !gone.length) return null;
  const targets = [...new Set(open.map((m) => m.source))];

  async function move(source: MovedMod["source"]) {
    const mods = open.filter((m) => m.source === source);
    const list = mods.map((m) => `${m.name}: ${m.current_version} → ${m.latest_version}`).join("\n");
    if (!await confirm(`Get these mods from ${catalog[source]} from now on?\n\n${list}\n\nThe settings stay. On a server, everyone may need the same versions.`, { title: `Move to ${catalog[source]}`, kind: "warning" })) return;
    setBusy(true);
    try {
      const result = await updateMods(mods.map((m) => [m.full_name, m.latest_version]), profile, source);
      if (useProfileStore.getState().activeProfile !== profile) return;
      setInstalledMods(result);
      addToast({ type: "success", message: `Moved ${mods.length} mods to ${catalog[source]}.` });
    } catch (err) {
      addToast({ type: "error", message: `Nothing was moved: ${err}` });
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="mb-4 p-4 rounded-xl border border-[var(--color-warning)]/40 bg-[var(--color-warning)]/10 text-sm space-y-3">
      {targets.map((source) => {
        const mods = open.filter((m) => m.source === source);
        const from = source === "hexium" ? catalog.thunderstore : catalog.hexium;
        return (
          <div key={source} className="flex items-start gap-3">
            <AlertTriangle size={18} className="mt-0.5 shrink-0 text-[var(--color-warning)]" />
            <div className="flex-1 min-w-0">
              <p className="font-medium">{count(mods.length)} no longer updated on {from}</p>
              <p className="mt-1 text-xs text-[var(--color-text-secondary)]">
                {mods.length === 1 ? "Its author publishes" : "Their authors publish"} new versions on {catalog[source]}: {mods.map((m) => m.name).join(", ")}
              </p>
            </div>
            <button
              onClick={() => void move(source)}
              disabled={busy}
              className="shrink-0 px-3 py-1.5 rounded-lg text-xs font-medium bg-[var(--color-accent-primary)] text-white hover:bg-[var(--color-accent-primary-hover)] cursor-pointer disabled:opacity-50"
            >
              {busy ? "Working..." : `Move to ${catalog[source]}…`}
            </button>
          </div>
        );
      })}
      {gone.length > 0 && (
        <div className="flex items-start gap-3">
          <AlertTriangle size={18} className="mt-0.5 shrink-0 text-[var(--color-warning)]" />
          <div className="min-w-0">
            <p className="font-medium">{count(gone.length)} no longer supported by the author</p>
            <p className="mt-1 text-xs text-[var(--color-text-secondary)]">
              After a Valheim update, an old mod can keep the game from starting. If that happens, turn these off first: {gone.join(", ")}
            </p>
          </div>
        </div>
      )}
    </div>
  );
}
