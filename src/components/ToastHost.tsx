import { useEffect } from "react";

import { useAegisStore } from "../store/useAegisStore";
import { Icon } from "./Icon";

/** Undoable confirmations. Auto-dismiss after 8 seconds. */
export function ToastHost() {
  const toast = useAegisStore((state) => state.toast);
  const dismiss = useAegisStore((state) => state.dismissToast);

  useEffect(() => {
    if (!toast) return;
    const timer = window.setTimeout(dismiss, 8000);
    return () => window.clearTimeout(timer);
  }, [toast, dismiss]);

  if (!toast) return null;

  return (
    <div className={`toast toast--${toast.tone}`} role="status" aria-live="polite">
      <span className="toast__dot" aria-hidden="true" />
      <div className="toast__body">
        <strong>{toast.title}</strong>
        {toast.body ? <p>{toast.body}</p> : null}
      </div>
      {toast.actionLabel && toast.onAction ? (
        <button
          type="button"
          className="toast__action"
          onClick={() => {
            toast.onAction?.();
            dismiss();
          }}
        >
          <Icon name="undo" size={13} />
          {toast.actionLabel}
        </button>
      ) : null}
      <button type="button" className="toast__close" onClick={dismiss} aria-label="Dismiss notification">
        <Icon name="close" size={13} />
      </button>
    </div>
  );
}
