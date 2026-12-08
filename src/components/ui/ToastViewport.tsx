import { useUiStore } from '../../stores/uiStore'

export function ToastViewport() {
  const toasts = useUiStore((state) => state.toasts)

  if (toasts.length === 0) {
    return null
  }

  return (
    <div className="toast-viewport" aria-live="polite">
      {toasts.map((toast) => (
        <div
          key={toast.id}
          className={toast.tone === 'error' ? 'toast error' : 'toast'}
        >
          {toast.message}
        </div>
      ))}
    </div>
  )
}
