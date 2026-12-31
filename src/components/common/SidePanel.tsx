import { useEffect, useRef, type ReactNode } from "react";
import { X } from "lucide-react";

interface SidePanelProps {
  title: string;
  onClose: () => void;
  /** Work that must finish first: the panel cannot be closed. */
  busy?: boolean;
  footer?: ReactNode;
  children: ReactNode;
}

const FOCUSABLE = "a[href], button:not(:disabled), input:not(:disabled), select:not(:disabled), summary, [tabindex='0']";

export default function SidePanel({ title, onClose, busy = false, footer, children }: SidePanelProps) {
  const panel = useRef<HTMLDivElement>(null);
  const close = () => { if (!busy) onClose(); };
  const latestClose = useRef(close);
  latestClose.current = close;

  // The keyboard stays in the panel while it is open and returns to where it was. Listening on the document
  // also covers a pressed button that has just been disabled or replaced and so lost the focus.
  useEffect(() => {
    const before = document.activeElement;
    panel.current?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") latestClose.current();
      if (e.key !== "Tab" || !panel.current) return;
      const stops = [...panel.current.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => el.checkVisibility?.() ?? true);
      const at = stops.indexOf(document.activeElement as HTMLElement);
      const outside = at < 0 && document.activeElement !== panel.current;
      if (outside || (e.shiftKey ? at <= 0 : at === stops.length - 1)) {
        e.preventDefault();
        stops[e.shiftKey ? stops.length - 1 : 0]?.focus();
      }
    };
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("keydown", onKey);
      if (before instanceof HTMLElement) before.focus();
    };
  }, []);

  return (
    <>
      <div className="fixed inset-0 z-40 bg-black/60 animate-[fadeIn_0.15s_ease-out]" onClick={close} />
      <div ref={panel} tabIndex={-1} role="dialog" aria-modal="true" aria-label={title} className="side">
        <div className="flex shrink-0 items-center gap-3 px-5 pt-4 pb-3 border-b-2 border-[var(--color-border-subtle)]">
          <h2 className="flex-1 min-w-0 truncate font-display text-[23px] leading-tight font-semibold">{title}</h2>
          <button onClick={close} disabled={busy} aria-label="Close" className="tool"><X size={18} /></button>
        </div>
        <div className="flex-1 min-h-0 overflow-y-auto p-5 space-y-5 text-sm leading-normal text-[var(--color-text-secondary)]">{children}</div>
        {footer && <div className="flex shrink-0 flex-wrap items-center justify-end gap-2 px-5 py-3.5 border-t-2 border-[var(--color-border-subtle)]">{footer}</div>}
      </div>
    </>
  );
}
