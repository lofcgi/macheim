import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { AlertTriangle, FilePlus, Loader2 } from "lucide-react";
import { installLocalMod, previewLocalMod, type LocalModPreview } from "../../lib/tauri";
import { plural } from "../../lib/format";
import { useAppStore } from "../../store/appStore";
import { useModStore } from "../../store/modStore";
import { useProfileStore } from "../../store/profileStore";
import SidePanel from "../common/SidePanel";

/** For mods that are only on Nexus Mods or come from a friend. */
export default function InstallFile() {
  const activeProfile = useProfileStore((s) => s.activeProfile);
  const setInstalledMods = useModStore((s) => s.setInstalledMods);
  const addToast = useAppStore((s) => s.addToast);
  const [reading, setReading] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [chosen, setChosen] = useState<{ path: string; mod: LocalModPreview } | null>(null);

  const choose = async () => {
    const path = await open({ title: "Install a mod from a file", multiple: false, directory: false, filters: [{ name: "Mod", extensions: ["zip", "dll"] }] });
    if (!path) return;
    setReading(true);
    setError(null);
    try {
      setChosen({ path, mod: await previewLocalMod(path) });
    } catch (err) {
      addToast({ type: "error", message: String(err), duration: 10000 });
    } finally {
      setReading(false);
    }
  };

  const install = async () => {
    if (!chosen) return;
    setInstalling(true);
    setError(null);
    try {
      setInstalledMods(await installLocalMod(chosen.path, activeProfile));
      addToast({ type: "success", message: `Installed ${chosen.mod.full_name}` });
      setChosen(null);
    } catch (err) {
      setError(String(err));
    } finally {
      setInstalling(false);
    }
  };

  const needs = chosen?.mod.needs.filter((m) => !chosen.mod.updates.some((text) => text.startsWith(`${m.full_name} `))) ?? [];
  return (
    <>
      <button onClick={() => void choose()} disabled={reading} className="plank plank-stone plank-small">
        {reading ? <Loader2 size={12} className="animate-spin" /> : <FilePlus size={12} />}
        {reading ? "Reading file..." : "Install from file"}
      </button>
      {chosen && (
        <SidePanel
          title="Install a mod from a file"
          onClose={() => setChosen(null)}
          busy={installing}
          footer={
            <>
              <button className="plank plank-stone" onClick={() => setChosen(null)} disabled={installing}>Cancel</button>
              <button className="plank" onClick={() => void install()} disabled={installing}>
                {installing && <Loader2 size={15} className="animate-spin" />}
                Install in {activeProfile}
              </button>
            </>
          }
        >
          <div>
            <p className="font-medium text-[var(--color-text-primary)] break-words">
              {chosen.mod.full_name}{chosen.mod.version && ` ${chosen.mod.version}`}
            </p>
            <p className="break-all text-xs">{chosen.path.split("/").pop()}</p>
            {chosen.mod.description && <p className="mt-2 break-words">{chosen.mod.description}</p>}
          </div>
          <div className="note">
            <p className="flex gap-2 font-semibold"><AlertTriangle size={16} className="mt-0.5 shrink-0 text-[var(--color-warning)]" /> Nobody checked this file</p>
            <p className="mt-1 text-[var(--color-text-secondary)]">
              A mod can do anything that you can do on this Mac. Install it only if you trust where it came from.
              Macheim can't update it or put it in a shared profile.
            </p>
          </div>
          {chosen.mod.replaces && (
            <p className="text-[var(--color-text-primary)]">
              Replaces the {chosen.mod.replaces === "0.0.0" ? "copy that is installed now" : `installed version ${chosen.mod.replaces}, which had updates`}.
            </p>
          )}
          <section>
            <h3 className="mb-2">{plural(chosen.mod.dlls.length, "program")} inside</h3>
            <ul className="list max-h-60 overflow-y-auto">{chosen.mod.dlls.map((dll) => <li key={dll} className="px-3 py-2 break-all">{dll}</li>)}</ul>
          </section>
          {chosen.mod.updates.length > 0 && (
            <section>
              <h3 className="mb-2">Updates installed mods that are too old for it</h3>
              <ul className="list">{chosen.mod.updates.map((name) => <li key={name} className="px-3 py-2">{name}</li>)}</ul>
            </section>
          )}
          {needs.length > 0 && (
            <section>
              <h3 className="mb-2">Also downloads what it needs</h3>
              <ul className="list">{needs.map((m) => <li key={m.full_name} className="px-3 py-2">{m.full_name} {m.version}</li>)}</ul>
            </section>
          )}
          {chosen.mod.missing.length > 0 && (
            <section>
              <h3 className="mb-2">Needs, but neither site offers</h3>
              <ul className="list">{chosen.mod.missing.map((name) => <li key={name} className="px-3 py-2">{name}</li>)}</ul>
            </section>
          )}
          {error && <p role="alert" className="text-[var(--color-error)] break-words">{error}</p>}
        </SidePanel>
      )}
    </>
  );
}
