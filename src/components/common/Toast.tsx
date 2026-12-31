import { CheckCircle, XCircle, AlertTriangle, Info, X } from "lucide-react";
import { useAppStore } from "../../store/appStore";

const iconMap = {
  success: CheckCircle,
  error: XCircle,
  warning: AlertTriangle,
  info: Info,
};

const colorMap = {
  success: "var(--color-success)",
  error: "var(--color-error)",
  warning: "var(--color-warning)",
  info: "var(--color-info)",
};

export default function ToastContainer() {
  const toasts = useAppStore((s) => s.toasts);
  const removeToast = useAppStore((s) => s.removeToast);

  if (toasts.length === 0) return null;

  return (
    <div className="fixed bottom-4 right-4 z-[100] flex w-90 flex-col gap-2">
      {toasts.map((toast) => {
        const Icon = iconMap[toast.type];
        const color = colorMap[toast.type];

        return (
          <div key={toast.id} role={toast.type === "error" ? "alert" : "status"} className="toast" style={{ borderColor: color }}>
            <Icon size={18} className="mt-0.5 shrink-0" style={{ color }} />
            <p className="flex-1 min-w-0 max-h-60 overflow-y-auto text-sm leading-normal break-words">{toast.message}</p>
            <button onClick={() => removeToast(toast.id)} aria-label="Dismiss" className="tool -mt-1 -mr-2"><X size={15} /></button>
          </div>
        );
      })}
    </div>
  );
}
