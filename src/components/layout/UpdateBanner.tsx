import { Download, ExternalLink, X } from "lucide-react";
import { formatProgress, releaseUrl, useUpdateStore } from "../../store/updateStore";

export default function UpdateBanner() {
  const update = useUpdateStore((s) => s.update);
  const status = useUpdateStore((s) => s.status);
  const error = useUpdateStore((s) => s.error);
  const downloaded = useUpdateStore((s) => s.downloaded);
  const total = useUpdateStore((s) => s.total);
  const dismissed = useUpdateStore((s) => s.dismissed);
  const installUpdate = useUpdateStore((s) => s.installUpdate);
  const dismiss = useUpdateStore((s) => s.dismiss);

  if (!update || dismissed) return null;
  const installing = status === "installing";

  return (
    <div role="region" aria-label="App update" className="strip shrink-0">
      <Download size={16} className="shrink-0 text-[var(--color-accent-primary)]" />
      <p className="flex-1 min-w-0 text-[var(--color-text-primary)]">
        {installing
          ? `Downloading Macheim ${update.version}… ${formatProgress(downloaded, total)}`
          : `Macheim ${update.version} is available. You have ${update.currentVersion}.`}
      </p>
      <a href={releaseUrl(update.version)} target="_blank" rel="noopener noreferrer" className="link inline-flex items-center gap-1.5">
        <ExternalLink size={14} />
        Release notes
      </a>
      <button onClick={() => void installUpdate()} disabled={installing} className="plank plank-small">
        {installing ? "Installing..." : "Install and restart"}
      </button>
      {!installing && <button onClick={dismiss} aria-label="Dismiss update" className="tool"><X size={15} /></button>}
      {status === "error" && (
        <p role="alert" className="problem basis-full">
          Update failed: {error}. You can also download it from the release notes page.
        </p>
      )}
    </div>
  );
}
