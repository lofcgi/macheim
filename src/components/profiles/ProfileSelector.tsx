import { useState, useRef, useEffect } from "react";
import { ChevronDown, User, Check } from "lucide-react";
import { useProfileStore } from "../../store/profileStore";
import { useAppStore } from "../../store/appStore";
import { getActiveProfile, listProfiles, switchProfile } from "../../lib/tauri";

export default function ProfileSelector() {
  const profiles = useProfileStore((s) => s.profiles);
  const activeProfile = useProfileStore((s) => s.activeProfile);
  const setProfiles = useProfileStore((s) => s.setProfiles);
  const setActiveProfile = useProfileStore((s) => s.setActiveProfile);
  const addToast = useAppStore((s) => s.addToast);

  const [open, setOpen] = useState(false);
  const dropdownRef = useRef<HTMLDivElement>(null);

  // Load profiles on mount
  useEffect(() => {
    async function load() {
      try {
        const data = await listProfiles();
        setProfiles(data);
        setActiveProfile(await getActiveProfile());
      } catch {
        // Backend may not be ready; use defaults
        setProfiles([
          {
            name: "Default",
            mods: [],
            description: "",
            created_at: new Date().toISOString(),
            updated_at: new Date().toISOString(),
          },
        ]);
      }
    }
    load();
  }, [setProfiles, setActiveProfile]);

  // Close on outside click
  useEffect(() => {
    function handleClick(e: MouseEvent) {
      if (
        dropdownRef.current &&
        !dropdownRef.current.contains(e.target as Node)
      ) {
        setOpen(false);
      }
    }
    const handleKey = (e: KeyboardEvent) => { if (e.key === "Escape") setOpen(false); };
    if (open) {
      document.addEventListener("mousedown", handleClick);
      document.addEventListener("keydown", handleKey);
    }
    return () => {
      document.removeEventListener("mousedown", handleClick);
      document.removeEventListener("keydown", handleKey);
    };
  }, [open]);

  const handleSwitch = async (name: string) => {
    if (name === activeProfile) {
      setOpen(false);
      return;
    }
    try {
      await switchProfile(name);
      setActiveProfile(name);
      addToast({ type: "success", message: `Switched to profile "${name}"` });
    } catch (err) {
      addToast({
        type: "error",
        message: `Failed to switch profile: ${err}`,
      });
    }
    setOpen(false);
  };

  return (
    <div className="relative" ref={dropdownRef}>
      <button
        onClick={() => setOpen(!open)}
        aria-expanded={open}
        title="Profile"
        className="w-full flex items-center gap-2 px-2.5 py-1.5 text-sm
          bg-[#120c08] border border-[#8a6f50] text-[var(--color-text-primary)]
          hover:border-[var(--color-border-accent)] cursor-pointer"
      >
        <User size={14} className="text-[#b8a98c] shrink-0" />
        <span className="flex-1 text-left truncate">{activeProfile}</span>
        <ChevronDown
          size={14}
          className={`text-[#b8a98c] shrink-0 transition-transform ${
            open ? "rotate-180" : ""
          }`}
        />
      </button>

      {open && (
        <div className="absolute top-full left-0 right-0 mt-1 z-30 border border-[#8a6f50] bg-[#2f2318] shadow-xl shadow-black/50 max-h-72 overflow-y-auto">
          {profiles.length === 0 ? (
            <div className="px-3 py-2 text-xs text-[var(--color-text-muted)]">
              No profiles
            </div>
          ) : (
            profiles.map((profile) => (
              <button
                key={profile.name}
                onClick={() => handleSwitch(profile.name)}
                className={`w-full flex items-center gap-2 px-3 py-2 text-sm text-left transition-colors cursor-pointer
                  ${
                    profile.name === activeProfile
                      ? "text-[var(--color-accent-primary)]"
                      : "text-[var(--color-text-primary)] hover:bg-[#4a3727]"
                  }
                `}
              >
                <span className="flex-1 truncate">{profile.name}</span>
                {profile.name === activeProfile && (
                  <Check size={14} className="shrink-0" />
                )}
                <span className="text-xs text-[#c9b99a] shrink-0">
                  {profile.mods.length} mods
                </span>
              </button>
            ))
          )}
        </div>
      )}
    </div>
  );
}
