import { useEffect, useState } from "react";
import { getBepinexStatus, installBepinex, nativeLaunchAvailable } from "../../lib/tauri";
import type { BepInExStatus } from "../../lib/types";
import { useLaunchStore } from "../../store/launchStore";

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
      const before = useLaunchStore.getState().withoutRosetta;
      await Promise.all([refresh(), useLaunchStore.getState().refresh()]);
      const changed = !before && useLaunchStore.getState().withoutRosetta;
      setMessage({ error: false, text: `BepInEx is up to date. Your mods and BepInEx settings were kept.${changed ? " Play Modded starts the game without Rosetta now." : ""}` });
    } catch (err) {
      setMessage({ error: true, text: `Could not update BepInEx: ${err}` });
    } finally {
      setUpdating(false);
    }
  };

  if (!status?.installed) return null;
  return (
    <section className="setting">
      <h3>BepInEx</h3>
      <div className="space-y-3">
        <div className="flex flex-wrap items-center gap-2">
          {appleSilicon && (
            <p className="mr-auto text-[var(--color-text-primary)]">
              {status.native_ready ? "Can run without Rosetta" : "Rosetta only: update to run without Rosetta"}
            </p>
          )}
          <button onClick={() => void update()} disabled={updating} className="plank plank-stone plank-small">
            {updating ? "Updating..." : "Update BepInEx"}
          </button>
        </div>
        {message && <p role={message.error ? "alert" : "status"} className={message.error ? "problem" : ""}>{message.text}</p>}
        <p className="small">Downloads the latest BepInExPack for Valheim from Thunderstore and replaces the loader files. Your mods, their configs and BepInEx.cfg are kept. Quit Valheim first.</p>
      </div>
    </section>
  );
}
