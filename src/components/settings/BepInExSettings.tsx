import { useEffect, useState } from "react";
import { getBepinexStatus, installBepinex, nativeLaunchAvailable } from "../../lib/tauri";
import type { BepInExStatus } from "../../lib/types";

export default function BepInExSettings() {
  const [status, setStatus] = useState<BepInExStatus | null>(null);
  const [appleSilicon, setAppleSilicon] = useState(false);
  const [updating, setUpdating] = useState(false);
  const [message, setMessage] = useState<{ error: boolean; text: string } | null>(null);

  const refresh = () => getBepinexStatus().then(setStatus).catch(() => setStatus(null));
  useEffect(() => {
    void refresh();
    nativeLaunchAvailable().then(setAppleSilicon).catch(() => setAppleSilicon(false));
  }, []);

  const update = async () => {
    setUpdating(true);
    setMessage(null);
    try {
      await installBepinex();
      await refresh();
      setMessage({ error: false, text: "BepInEx is up to date. Your mods and BepInEx settings were kept." });
    } catch (err) {
      setMessage({ error: true, text: `Could not update BepInEx: ${err}` });
    } finally {
      setUpdating(false);
    }
  };

  if (!status?.installed) return null;
  return <section className="rounded-lg border border-[var(--color-border-default)] bg-[var(--color-bg-card)] p-5 space-y-3">
    <h3 className="font-semibold">BepInEx</h3>
    <div className="text-sm flex gap-3 items-center">
      {appleSilicon && <span className="text-[var(--color-text-secondary)]">
        {status.native_ready ? "Can run without Rosetta" : "Rosetta only: update to run without Rosetta"}
      </span>}
      <div className="flex-1" />
      <button onClick={() => void update()} disabled={updating} className="text-xs px-3 py-1.5 rounded-md border border-[var(--color-border-default)] text-[var(--color-text-secondary)] hover:bg-[var(--color-bg-elevated)] disabled:opacity-50 transition-colors cursor-pointer">
        {updating ? "Updating..." : "Update BepInEx"}
      </button>
    </div>
    {message && <p role={message.error ? "alert" : "status"} className={`text-sm ${message.error ? "text-[var(--color-error)]" : ""}`}>{message.text}</p>}
    <p className="text-xs text-[var(--color-text-secondary)]">Downloads the latest BepInExPack for Valheim from Thunderstore and replaces the loader files. Your mods, their configs and BepInEx.cfg are kept. Quit Valheim first.</p>
  </section>;
}
