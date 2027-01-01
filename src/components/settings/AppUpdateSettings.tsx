import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { formatProgress, useUpdateStore } from "../../store/updateStore";

export default function AppUpdateSettings() {
  const [version, setVersion] = useState("");
  const status = useUpdateStore((s) => s.status);
  const update = useUpdateStore((s) => s.update);
  const error = useUpdateStore((s) => s.error);
  const downloaded = useUpdateStore((s) => s.downloaded);
  const total = useUpdateStore((s) => s.total);
  const checkForUpdate = useUpdateStore((s) => s.checkForUpdate);
  const installUpdate = useUpdateStore((s) => s.installUpdate);
  useEffect(() => {
    getVersion().then(v => setVersion(`v${v}`)).catch(e => setVersion(`(version unavailable: ${e})`));
  }, []);
  const busy = status === "checking" || status === "installing";
  return (
    <section className="setting">
      <h3>App updates</h3>
      <div className="space-y-3">
        <div className="flex flex-wrap items-center gap-2">
          <p className="mr-auto text-[var(--color-text-primary)]">Macheim {version}</p>
          {update && status !== "checking" && (
            <button onClick={() => void installUpdate()} disabled={busy} className="plank plank-small">
              {status === "installing" ? "Installing..." : `Install ${update.version} and restart`}
            </button>
          )}
          <button onClick={() => void checkForUpdate()} disabled={busy} className="plank plank-stone plank-small">
            {status === "checking" ? "Checking..." : "Check for updates"}
          </button>
        </div>
        {status === "current" && <p role="status">Macheim is up to date.</p>}
        {status === "available" && update && <p role="status">Macheim {update.version} is available.</p>}
        {status === "installing" && <p role="status">Downloading the update… {formatProgress(downloaded, total)}</p>}
        {status === "error" && <p role="alert" className="problem">{error}</p>}
        <p className="small">Macheim checks GitHub Releases for a new version when it starts. Updates are verified with Macheim's update signing key before they replace the app, then Macheim restarts. Your profiles, mods and settings are kept.</p>
      </div>
    </section>
  );
}
