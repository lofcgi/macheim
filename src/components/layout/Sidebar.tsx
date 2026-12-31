import { useEffect, useState } from "react";
import {
  Cpu,
  Package,
  Download,
  Layers,
  Settings,
  Play,
  User,
  Wrench,
  FileText,
  Shield,
} from "lucide-react";
import { useAppStore } from "../../store/appStore";
import type { Page } from "../../lib/types";
import { launchModded, launchVanilla, nativeLaunchAvailable } from "../../lib/tauri";
import ProfileSelector from "../profiles/ProfileSelector";

interface NavItem {
  page: Page;
  label: string;
  icon: React.ComponentType<{ size?: number; className?: string }>;
}

const navItems: NavItem[] = [
  { page: "browse", label: "Browse Mods", icon: Package },
  { page: "installed", label: "Installed Mods", icon: Download },
  { page: "modpacks", label: "Modpacks", icon: Layers },
  { page: "config", label: "Config Editor", icon: FileText },
  { page: "compatibility", label: "Mac Compatibility", icon: Shield },
  { page: "profiles", label: "Profiles", icon: User },
  { page: "settings", label: "Settings", icon: Settings },
];

export default function Sidebar() {
  const currentPage = useAppStore((s) => s.currentPage);
  const setCurrentPage = useAppStore((s) => s.setCurrentPage);
  const addToast = useAppStore((s) => s.addToast);
  const [nativeAvailable, setNativeAvailable] = useState(false);
  const [launches, setLaunches] = useState(0); // each start sends the goat across once

  useEffect(() => {
    nativeLaunchAvailable().then(setNativeAvailable).catch(() => setNativeAvailable(false));
  }, []);

  const handleLaunchModded = async (native = false) => {
    try {
      await launchModded(native);
      setLaunches((n) => n + 1);
      addToast({
        type: "success",
        message: native ? "Launching Valheim (modded, no Rosetta)..." : "Launching Valheim (modded)...",
      });
    } catch (err) {
      addToast({
        type: "error",
        message: `Failed to launch: ${err}`,
      });
    }
  };

  const handleLaunchVanilla = async () => {
    try {
      await launchVanilla();
      setLaunches((n) => n + 1);
      addToast({ type: "success", message: "Launching Valheim (vanilla)..." });
    } catch (err) {
      addToast({
        type: "error",
        message: `Failed to launch: ${err}`,
      });
    }
  };

  return (
    <aside className="wall w-58 h-full flex flex-col shrink-0 overflow-hidden">
      <div className="px-4 pt-4 pb-3">
        <h1 className="font-carved text-[40px] leading-none">Macheim</h1>
        <p className="mt-1 font-display text-[15px] leading-none text-[var(--color-accent-primary)]">Mod Manager</p>
      </div>

      <div className="px-3 pb-1">
        <ProfileSelector />
      </div>

      <nav className="menu flex-1 min-h-0 overflow-y-auto" aria-label="Pages">
        {navItems.map(({ page, label, icon: Icon }) => (
          <button key={page} onClick={() => setCurrentPage(page)} aria-current={currentPage === page ? "page" : undefined}>
            <Icon size={17} />
            {label}
          </button>
        ))}
      </nav>

      {/* Launch Buttons */}
      <div className="relative px-3 pt-2 pb-3 space-y-1.5">
        {launches > 0 && <i key={launches} className="goat goat-leaves" aria-hidden="true" onAnimationEnd={(e) => { if (e.animationName === "leaves") setLaunches(0); }} />}
        <button onClick={() => void handleLaunchModded()} className="plank plank-big">
          <Play size={16} fill="currentColor" />
          Play Modded
        </button>
        {nativeAvailable && (
          <button
            onClick={() => void handleLaunchModded(true)}
            title="Experimental: runs the Apple Silicon build of Valheim without Rosetta. Needs BepInExPack 5.4.2360 or newer."
            className="plank plank-wood w-[calc(100%-4px)]"
          >
            <Cpu size={14} />
            Play Modded (no Rosetta)
          </button>
        )}
        <button onClick={handleLaunchVanilla} className="plank plank-wood w-[calc(100%-4px)]">
          <Wrench size={14} />
          Play Vanilla
        </button>
      </div>
    </aside>
  );
}
