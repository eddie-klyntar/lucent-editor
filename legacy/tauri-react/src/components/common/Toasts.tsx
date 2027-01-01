import { AlertTriangle, CheckCircle2, Info, X, XCircle } from "lucide-react";
import { useUiStore } from "../../state/uiStore";

const icons = {
  info: <Info size={15} />, success: <CheckCircle2 size={15} />,
  warning: <AlertTriangle size={15} />, error: <XCircle size={15} />,
};

export function Toasts() {
  const toasts = useUiStore((s) => s.toasts);
  const dismiss = useUiStore((s) => s.dismissToast);
  if (toasts.length === 0) return null;
  return (
    <div className="toasts" role="status" aria-live="polite">
      {toasts.map((t) => (
        <div key={t.id} className={`toast glass-strong ${t.kind}`}>
          <span className="toast-icon">{icons[t.kind]}</span>
          <span className="toast-msg">{t.message}</span>
          {t.action ? (
            <button type="button" className="toast-action" onClick={() => { t.action?.run(); dismiss(t.id); }}>
              {t.action.label}
            </button>
          ) : null}
          <button type="button" className="icon-btn tiny" aria-label="Dismiss" onClick={() => dismiss(t.id)}><X size={13} /></button>
        </div>
      ))}
    </div>
  );
}
