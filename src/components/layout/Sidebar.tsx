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
import { useLaunchStore } from "../../store/launchStore";
import { useModStore } from "../../store/modStore";
import type { Page } from "../../lib/types";
import { launchModded, launchVanilla } from "../../lib/tauri";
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
  const gameStatus = useAppStore((s) => s.gameStatus);
  const installedMods = useModStore((s) => s.installedMods);
  const { appleSilicon, withoutRosetta, needRosetta, refresh } = useLaunchStore();
  const [launches, setLaunches] = useState(0); // each start sends the goat across once

  // BepInEx can also be updated by macheim-cli meanwhile, so look again on every page.
  useEffect(() => { void refresh(); }, [refresh, currentPage, gameStatus, installedMods]);

  /** Without an argument the game runs without Rosetta where that works. */
  const handleLaunchModded = async (native?: boolean) => {
    try {
      const noRosetta = await launchModded(native);
      setLaunches((n) => n + 1);
      addToast({
        type: "success",
        message: `Launching Valheim (modded${appleSilicon ? `, ${noRosetta ? "no" : "with"} Rosetta` : ""})...`,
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
        <button
          onClick={() => void handleLaunchModded()}
          title={appleSilicon ? `Starts Valheim with your mods, ${withoutRosetta ? "without" : "through"} Rosetta.` : "Starts Valheim with your mods."}
          className="plank plank-big"
        >
          <Play size={16} fill="currentColor" />
          Play Modded
        </button>
        {needRosetta.length > 0 && (
          <p className="px-1 pt-0.5 text-xs leading-snug break-words text-[var(--color-warning)]" title={needRosetta.join(", ")}>
            {needRosetta.length === 1 ? needRosetta[0] : `${needRosetta.length} mods`} can't work without Rosetta. Use this button for {needRosetta.length === 1 ? "it" : "them"}:
          </p>
        )}
        {appleSilicon && (
          <button
            onClick={() => void handleLaunchModded(!withoutRosetta)}
            title={withoutRosetta
              ? "Runs the Intel version of Valheim, which is slower. Only for mods that don't work without Rosetta."
              : "Faster. Needs BepInExPack 5.4.2360 or newer: click Update BepInEx in Settings first."}
            className="plank plank-wood w-[calc(100%-4px)]"
          >
            <Cpu size={14} />
            {withoutRosetta ? "Play Modded (Rosetta)" : "Play Modded (no Rosetta)"}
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
