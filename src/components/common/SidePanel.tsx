import type { ReactNode } from "react";
import { X } from "lucide-react";

interface SidePanelProps {
  title: string;
  onClose: () => void;
  /** Work that must finish first: the panel cannot be closed. */
  busy?: boolean;
  footer?: ReactNode;
  children: ReactNode;
}

export default function SidePanel({ title, onClose, busy = false, footer, children }: SidePanelProps) {
  const close = () => { if (!busy) onClose(); };
  return (
    <>
      <div
        className="fixed inset-0 z-40 bg-black/60 backdrop-blur-sm animate-[fadeIn_0.15s_ease-out]"
        onClick={close}
      />
      <div
        role="dialog"
        aria-label={title}
        className="fixed inset-y-0 right-0 z-50 w-full max-w-xl bg-[var(--color-bg-sidebar)] border-l border-[var(--color-border-default)] shadow-2xl animate-[slideInRight_0.2s_ease-out] flex flex-col"
      >
        <div className="flex items-center justify-between px-5 py-4 border-b border-[var(--color-border-subtle)]">
          <h2 className="text-base font-semibold text-[var(--color-text-primary)] truncate">{title}</h2>
          <button
            onClick={close}
            disabled={busy}
            aria-label="Close"
            className="p-1.5 rounded-lg hover:bg-[var(--color-bg-card)] transition-colors disabled:opacity-40 cursor-pointer"
          >
            <X size={18} className="text-[var(--color-text-muted)]" />
          </button>
        </div>
        <div className="flex-1 overflow-y-auto p-5 space-y-5 text-sm text-[var(--color-text-secondary)]">{children}</div>
        {footer && (
          <div className="flex items-center justify-end gap-2 px-5 py-4 border-t border-[var(--color-border-subtle)]">{footer}</div>
        )}
      </div>
    </>
  );
}

export const primaryButton = "plank";
export const secondaryButton = "plank plank-stone";
export const noteBox =
  "rounded-lg border border-[var(--color-warning)]/40 bg-[var(--color-warning)]/10 p-3 text-[var(--color-text-primary)]";
export const listBox =
  "rounded-lg border border-[var(--color-border-subtle)] bg-[var(--color-bg-card)] divide-y divide-[var(--color-border-subtle)]";
