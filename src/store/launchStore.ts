import { create } from "zustand";
import { modsThatNeedRosetta, nativeLaunchAvailable, nativeLaunchReady } from "../lib/tauri";

interface LaunchState {
  /** The Mac can start Valheim in two ways: without Rosetta and with it. */
  appleSilicon: boolean;
  /** Play Modded starts the game without Rosetta. BepInEx and the game have to allow it. */
  withoutRosetta: boolean;
  /** Mods with Intel-only code, while Play Modded leaves Rosetta out. They fail without a message in the game. */
  needRosetta: string[];
  /** Ask again after the game folder or BepInEx changed. */
  refresh: () => Promise<void>;
}

export const useLaunchStore = create<LaunchState>((set) => ({
  appleSilicon: false,
  withoutRosetta: false,
  needRosetta: [],
  refresh: async () => {
    const [appleSilicon, withoutRosetta] = await Promise.all([nativeLaunchAvailable().catch(() => false), nativeLaunchReady().catch(() => false)]);
    const needRosetta = withoutRosetta ? await modsThatNeedRosetta().catch(() => []) : [];
    set({ appleSilicon, withoutRosetta, needRosetta });
  },
}));
