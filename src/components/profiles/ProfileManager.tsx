import { useEffect, useState } from "react";
import { confirm } from "@tauri-apps/plugin-dialog";
import { Check, FileDown, Plus, Share2, Trash2, X } from "lucide-react";
import type { Profile } from "../../lib/types";
import ShareProfile from "./ShareProfile";
import ImportProfile from "./ImportProfile";
import { useProfileStore } from "../../store/profileStore";
import { useAppStore } from "../../store/appStore";
import { formatDate, plural } from "../../lib/format";
import Nothing from "../common/Nothing";
import {
  listProfiles,
  createProfile,
  switchProfile,
  deleteProfile,
} from "../../lib/tauri";

export default function ProfileManager() {
  const profiles = useProfileStore((s) => s.profiles);
  const activeProfile = useProfileStore((s) => s.activeProfile);
  const setProfiles = useProfileStore((s) => s.setProfiles);
  const setActiveProfile = useProfileStore((s) => s.setActiveProfile);
  const addToast = useAppStore((s) => s.addToast);

  const [isCreating, setIsCreating] = useState(false);
  const [newName, setNewName] = useState("");
  const [deletingProfile, setDeletingProfile] = useState<string | null>(null);
  const [sharing, setSharing] = useState<Profile | null>(null);
  const [importing, setImporting] = useState(false);

  useEffect(() => {
    async function load() {
      try {
        const data = await listProfiles();
        setProfiles(data);
      } catch {
        // ok
      }
    }
    load();
  }, [setProfiles]);

  const handleCreate = async () => {
    const name = newName.trim();
    if (!name) return;

    try {
      const profile = await createProfile(name);
      setProfiles([...profiles, profile]);
      setNewName("");
      setIsCreating(false);
      addToast({ type: "success", message: `Created profile "${name}"` });
    } catch (err) {
      addToast({
        type: "error",
        message: `Failed to create profile: ${err}`,
      });
    }
  };

  const handleSwitch = async (name: string) => {
    if (name === activeProfile) return;
    try {
      await switchProfile(name);
      setActiveProfile(name);
      addToast({ type: "success", message: `Switched to "${name}"` });
    } catch (err) {
      addToast({
        type: "error",
        message: `Failed to switch profile: ${err}`,
      });
    }
  };

  const handleDelete = async (name: string) => {
    if (!await confirm(`Remove profile "${name}"? Its files will be preserved in Macheim's deleted-profiles folder.`, { title: "Remove profile", kind: "warning" })) return;
    if (name === activeProfile) {
      addToast({
        type: "warning",
        message: "Cannot delete the active profile. Switch to another first.",
      });
      return;
    }

    setDeletingProfile(name);
    try {
      await deleteProfile(name);
      setProfiles(profiles.filter((p) => p.name !== name));
      addToast({ type: "info", message: `Removed "${name}". Recoverable from the deleted-profiles data folder.` });
    } catch (err) {
      addToast({
        type: "error",
        message: `Failed to delete profile: ${err}`,
      });
    } finally {
      setDeletingProfile(null);
    }
  };

  const cancelCreate = () => { setIsCreating(false); setNewName(""); };

  return (
    <div>
      <div className="bar">
        <p className="flex-1 min-w-60 text-[13px] text-[var(--color-text-secondary)]">
          Manage separate mod configurations for different playstyles.
        </p>
        <button onClick={() => setImporting(true)} className="plank plank-stone plank-small"><FileDown size={14} /> Import</button>
        <button onClick={() => setIsCreating(true)} className="plank plank-small"><Plus size={14} /> New Profile</button>
        {isCreating && (
          <form className="basis-full flex items-center gap-2" onSubmit={(e) => { e.preventDefault(); void handleCreate(); }}>
            <input
              className="input flex-1"
              value={newName}
              onChange={(e) => setNewName(e.target.value)}
              onKeyDown={(e) => { if (e.key === "Escape") cancelCreate(); }}
              placeholder="Profile name..."
              aria-label="Profile name"
              autoFocus
            />
            <span className="text-[13px] text-[var(--color-text-muted)]">Thunderstore + Hexium</span>
            <button type="submit" disabled={!newName.trim()} className="plank plank-small"><Check size={14} /> Create</button>
            <button type="button" onClick={cancelCreate} aria-label="Cancel" className="tool"><X size={16} /></button>
          </form>
        )}
      </div>

      {sharing && <ShareProfile profile={sharing} onClose={() => setSharing(null)} />}
      {importing && (
        <ImportProfile
          onClose={() => setImporting(false)}
          onImported={async () => setProfiles(await listProfiles())}
          onSwitch={handleSwitch}
        />
      )}

      <ul>
        {profiles.map((profile) => {
          const isActive = profile.name === activeProfile;
          return (
            <li key={profile.name} aria-current={isActive || undefined} className="profile row">
              <div className="min-w-0 flex-1">
                <h3 className="flex items-baseline gap-2.5">
                  <span className="mod-name truncate text-[20px]!">{profile.name}</span>
                  {isActive && <span className="tag text-[var(--color-accent-primary)]!">ACTIVE</span>}
                </h3>
                <p className="truncate text-[13px] text-[var(--color-text-muted)]">
                  {plural(profile.mods.length, "mod")} · Updated {formatDate(profile.updated_at)} · Thunderstore + Hexium
                </p>
              </div>
              {!isActive && (
                <button onClick={() => handleSwitch(profile.name)} aria-label={`Switch to ${profile.name}`} className="plank plank-stone plank-small">Switch</button>
              )}
              <button onClick={() => setSharing(profile)} aria-label={`Share ${profile.name}`} className="plank plank-stone plank-small">
                <Share2 size={13} /> Share
              </button>
              {isActive ? <span className="w-7" /> : (
                <button
                  onClick={() => handleDelete(profile.name)}
                  disabled={deletingProfile === profile.name}
                  title="Delete profile"
                  aria-label={`Delete ${profile.name}`}
                  className="tool tool-danger"
                >
                  <Trash2 size={16} />
                </button>
              )}
            </li>
          );
        })}
      </ul>

      {profiles.length === 0 && <Nothing title="No profiles">Create a profile to get started.</Nothing>}
    </div>
  );
}
