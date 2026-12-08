import { useEffect, useState } from 'react'
import { dialogPortal } from './DialogPortal'

interface PromptDialogProps {
  title: string
  message?: string
  initialValue?: string
  placeholder?: string
  confirmLabel?: string
  onCancel: () => void
  onConfirm: (value: string) => void
}

export function PromptDialog({
  title,
  message,
  initialValue = '',
  placeholder = '',
  confirmLabel = '确定',
  onCancel,
  onConfirm,
}: PromptDialogProps) {
  const [value, setValue] = useState(initialValue)
  const trimmed = value.trim()

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent): void => {
      if (event.key === 'Escape') {
        onCancel()
      }
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [onCancel])

  return dialogPortal(
    <div className="dialog-backdrop" onClick={onCancel}>
      <div className="dialog-card" onClick={(event) => event.stopPropagation()}>
        <h2 className="dialog-title">{title}</h2>
        {message ? <p className="dialog-copy">{message}</p> : null}
        <input
          className="input dialog-input"
          value={value}
          placeholder={placeholder}
          autoFocus
          onChange={(event) => setValue(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === 'Enter' && trimmed.length > 0) {
              onConfirm(trimmed)
            }
          }}
        />
        <div className="dialog-actions">
          <button type="button" className="btn btn-ghost" onClick={onCancel}>
            取消
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={trimmed.length === 0}
            onClick={() => onConfirm(trimmed)}
          >
            {confirmLabel}
          </button>
        </div>
      </div>
    </div>,
  )
}
