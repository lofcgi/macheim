import { useEffect, useState } from "react";
import { Loader2, Download, CheckCircle } from "lucide-react";
import { listen } from "@tauri-apps/api/event";

interface ProgressEvent {
  stage: string;
  mod_name: string;
  current: number;
  total: number;
  bytes_downloaded: number;
  bytes_total: number | null;
  message: string;
}

function formatBytes(bytes: number): string {
  if (bytes >= 1_000_000_000) return `${(bytes / 1_000_000_000).toFixed(1)} GB`;
  if (bytes >= 1_000_000) return `${(bytes / 1_000_000).toFixed(1)} MB`;
  if (bytes >= 1_000) return `${(bytes / 1_000).toFixed(0)} KB`;
  return `${bytes} B`;
}

export default function ProgressOverlay() {
  const [progress, setProgress] = useState<ProgressEvent | null>(null);
  const [visible, setVisible] = useState(false);

  useEffect(() => {
    const unlisten = listen<ProgressEvent>("mod-progress", (event) => {
      const p = event.payload;
      if (p.stage === "failed") {
        setVisible(false);
        setProgress(null);
      } else if (p.stage === "done") {
        // Show done briefly then hide
        setProgress(p);
        setTimeout(() => {
          setVisible(false);
          setProgress(null);
        }, 2000);
      } else {
        setProgress(p);
        setVisible(true);
      }
    });

    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  if (!visible || !progress) return null;

  const isDone = progress.stage === "done";
  const isDownloading = progress.stage === "downloading";
  const pct = progress.bytes_total
    ? Math.round((progress.bytes_downloaded / progress.bytes_total) * 100)
    : null;
  const overallPct = progress.total > 0
    ? Math.round((progress.current / progress.total) * 100)
    : 0;

  return (
    <div role="status" className="fixed inset-x-0 bottom-6 z-[100] mx-auto w-[min(32rem,calc(100%-2rem))] bg-[var(--color-bg-elevated)] shadow-[0_0_0_2px_var(--color-border-default),0_14px_30px_#0009] animate-[slideUp_0.2s_ease-out]">
      <div className="h-1.5 bg-[var(--color-bg-input)]">
        <div
          className={`h-full transition-[width] duration-300 ${isDone ? "bg-[var(--color-success)]" : "bg-[var(--color-accent-primary)]"}`}
          style={{ width: `${isDone ? 100 : overallPct}%` }}
        />
      </div>

      <div className="flex items-center gap-3 px-4 py-3">
        {isDone ? (
          <CheckCircle size={20} className="text-[var(--color-success)] shrink-0" />
        ) : isDownloading ? (
          <Download size={20} className="text-[var(--color-accent-primary)] shrink-0" />
        ) : (
          <Loader2 size={20} className="text-[var(--color-accent-primary)] shrink-0 animate-spin" />
        )}

        <div className="flex-1 min-w-0">
          <div className="flex items-baseline justify-between gap-2">
            <p className="text-sm font-semibold truncate">{progress.message}</p>
            {progress.total > 0 && !isDone && (
              <span className="shrink-0 text-[13px] tabular-nums text-[var(--color-text-secondary)]">{progress.current}/{progress.total}</span>
            )}
          </div>
          {progress.mod_name && !isDone && <p className="truncate text-[13px] text-[var(--color-text-secondary)]">{progress.mod_name}</p>}
          {isDownloading && progress.bytes_downloaded > 0 && (
            <div className="flex items-center gap-2 mt-1.5">
              <div className="flex-1 h-1.5 bg-[var(--color-bg-input)]">
                <div className="h-full bg-[var(--color-accent-primary)] transition-[width] duration-200" style={{ width: `${pct ?? 50}%` }} />
              </div>
              <span className="shrink-0 text-xs tabular-nums text-[var(--color-text-secondary)]">
                {formatBytes(progress.bytes_downloaded)}
                {progress.bytes_total ? ` / ${formatBytes(progress.bytes_total)}` : ""}
              </span>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
