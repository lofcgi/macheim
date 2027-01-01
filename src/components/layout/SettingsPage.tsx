import { useState } from "react";
import { Trash2 } from "lucide-react";
import { useAppStore } from "../../store/appStore";
import { createBackup, listBackups, restoreBackup } from "../../lib/tauri";
import type { BackupInfo } from "../../lib/types";
import GameLocationPicker from "../setup/GameLocationPicker";
import DownloadSettings from "../settings/DownloadSettings";
import AppUpdateSettings from "../settings/AppUpdateSettings";
import BepInExSettings from "../settings/BepInExSettings";
import AgentSettings from "../settings/AgentSettings";
import { useModStore } from "../../store/modStore";

export default function SettingsPage() {
  const gameStatus = useAppStore((s) => s.gameStatus);
  const addToast = useAppStore((s) => s.addToast);
  const [backups, setBackups] = useState<BackupInfo[]>([]);
  const [backupsLoaded, setBackupsLoaded] = useState(false);
  const [isCreatingBackup, setIsCreatingBackup] = useState(false);

  const loadBackups = async () => {
    try {
      const data = await listBackups();
      setBackups(data);
      setBackupsLoaded(true);
    } catch {
      addToast({ type: "error", message: "Could not load backups." });
    }
  };

  const handleCreateBackup = async () => {
    setIsCreatingBackup(true);
    try {
      await createBackup();
      addToast({ type: "success", message: "Backup created." });
      await loadBackups();
    } catch (err) {
      addToast({ type: "error", message: `Backup failed: ${err}` });
    } finally {
      setIsCreatingBackup(false);
    }
  };

  const handleRestore = async (filename: string) => {
    try {
      await restoreBackup(filename);
      addToast({ type: "success", message: "Backup restored." });
    } catch (err) {
      addToast({ type: "error", message: `Restore failed: ${err}` });
    }
  };

  return (
    <div className="settings">
      <AppUpdateSettings />
      <BepInExSettings />
      <DownloadSettings />
      <AgentSettings />

      <section className="setting">
        <h3>Game Information</h3>
        <div>
          <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-5 gap-y-1">
            <dt>Status</dt>
            <dd className={gameStatus?.installed ? "text-[var(--color-success)]" : "text-[var(--color-error)]"}>{gameStatus?.installed ? "Installed" : "Not Found"}</dd>
            <dt>Game Path</dt>
            <dd className="break-words select-text">{gameStatus?.game_path ?? "N/A"}</dd>
            <dt>BepInEx</dt>
            <dd className={gameStatus?.bepinex_installed ? "text-[var(--color-success)]" : "text-[var(--color-warning)]"}>{gameStatus?.bepinex_installed ? "Installed" : "Not Installed"}</dd>
            <dt>Active Profile</dt>
            <dd>{gameStatus?.active_profile ?? "Default"}</dd>
          </dl>
          <GameLocationPicker onSelected={status => {
            useAppStore.getState().setGameStatus(status);
            useModStore.setState({ installedMods: [], packages: [], selectedPackage: null, packageError: null });
            useAppStore.getState().setInitialized(false);
          }} />
        </div>
      </section>

      <section className="setting">
        <h3>Data Locations</h3>
        <div className="space-y-2">
          <p>Active mod files are in the game's BepInEx folder. Saved profiles are in ~/Library/Application Support/com.macheim/profiles.</p>
          <p className="code">
            {gameStatus?.bepinex_path
              ? `${gameStatus.bepinex_path}/`
              : "~/Library/Application Support/Steam/steamapps/common/Valheim/BepInEx/"}
          </p>
        </div>
      </section>

      <section className="setting">
        <h3>Backups</h3>
        <div className="space-y-3">
          <p>Backups contain profile metadata and configuration—not mod binaries or worlds. Restoring creates a separate profile. Thunderstore mods must be downloaded again; keep a separate copy of manual mods.</p>
          <div className="flex flex-wrap gap-2">
            {!backupsLoaded && <button onClick={loadBackups} className="plank plank-stone plank-small">Load Backups</button>}
            <button onClick={handleCreateBackup} disabled={isCreatingBackup} className="plank plank-stone plank-small">{isCreatingBackup ? "Creating..." : "Create Backup"}</button>
          </div>
          {backupsLoaded && backups.length === 0 && <p>No backups found.</p>}
          {backups.length > 0 && (
            <ul className="list">
              {backups.map((b) => (
                <li key={b.filename} className="flex items-center gap-3 px-3 py-1.5">
                  <span className="flex-1 min-w-0 truncate text-[var(--color-text-primary)]">{b.profile_name}</span>
                  <span className="text-[13px] tabular-nums">{(b.size / 1024).toFixed(1)} KB · {new Date(b.created_at).toLocaleDateString()}</span>
                  <button onClick={() => handleRestore(b.filename)} aria-label={`Restore the backup of ${b.profile_name}`} className="plank plank-stone plank-small">Restore</button>
                </li>
              ))}
            </ul>
          )}
        </div>
      </section>

      {/* Reserved action: do not present an inert destructive control as working. */}
      <section className="setting">
        <h3 className="text-[var(--color-error)]!">Danger Zone</h3>
        <div className="space-y-3">
          <p>These actions are destructive and cannot be undone. Please create a backup first.</p>
          <button disabled title="Not available; manage individual mods in Installed Mods" className="plank plank-stone plank-small plank-danger"><Trash2 size={14} /> Remove All Mods</button>
        </div>
      </section>
    </div>
  );
}
