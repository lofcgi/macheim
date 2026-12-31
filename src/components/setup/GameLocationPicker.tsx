import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { setGamePath } from "../../lib/tauri";
import type { GameStatus } from "../../lib/types";

export default function GameLocationPicker({ onSelected }: { onSelected: (status: GameStatus) => void }) {
  const [path, setPath] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  async function select(value: string) {
    setBusy(true); setError(null);
    try { onSelected(await setGamePath(value.trim())); }
    catch (err) { setError(String(err)); }
    finally { setBusy(false); }
  }
  return (
    <div className="mt-4 space-y-2 text-left text-sm">
      <label htmlFor="game-location" className="block font-semibold text-[var(--color-text-primary)]">Valheim location</label>
      <input id="game-location" value={path} onChange={e => setPath(e.target.value)}
        placeholder="/Volumes/Games/steamapps/common/Valheim" className="input w-full" />
      <div className="flex flex-wrap gap-2">
        <button disabled={busy || !path.trim()} onClick={() => void select(path)} className="plank plank-stone plank-small">{busy ? "Checking location..." : "Use this location"}</button>
        <button disabled={busy} className="plank plank-stone plank-small" onClick={async () => {
          setError(null);
          try {
            const value = await open({ directory: true, multiple: false, title: "Select the folder containing valheim.app" });
            if (typeof value === "string") { setPath(value); await select(value); }
          } catch (err) { setError(String(err)); }
        }}>Choose folder…</button>
      </div>
      {error && <p role="alert" className="problem">{error}</p>}
      <p className="text-[13px] text-[var(--color-text-secondary)]">Choose the folder containing valheim.app, or paste the app path. External drives are supported. Close Valheim before changing locations.</p>
    </div>
  );
}
