import { useAppStore } from "../store/appStore";
import { useModStore } from "../store/modStore";
import { useProfileStore } from "../store/profileStore";
import { getGameStatus, getInstalledMods, listProfiles } from "./tauri";

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** macheim-cli works on the same profiles, so the window reads them again when it gets the focus. */
export async function refreshFromDisk(): Promise<void> {
  const app = useAppStore.getState();
  if (!app.isInitialized) return;
  try {
    const status = await getGameStatus();
    if (!same(status, app.gameStatus)) app.setGameStatus(status);
    const { activeProfile, setActiveProfile, profiles, setProfiles } = useProfileStore.getState();
    if (status.active_profile && status.active_profile !== activeProfile) {
      setActiveProfile(status.active_profile);
      app.addToast({ type: "info", message: `"${status.active_profile}" is the active profile now. It was switched outside this window.`, duration: 8000 });
    }
    const mods = await getInstalledMods();
    if (!same(mods, useModStore.getState().installedMods)) useModStore.getState().setInstalledMods(mods);
    const saved = await listProfiles();
    if (!same(saved, profiles)) setProfiles(saved);
  } catch (err) {
    // The next action reports the problem where the user can act on it.
    console.warn("Could not refresh from disk", err);
  }
}
