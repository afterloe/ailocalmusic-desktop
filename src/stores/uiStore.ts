import { create } from 'zustand'

export type ToastTone = 'default' | 'error'

export interface ToastItem {
  id: number
  message: string
  tone: ToastTone
}

interface UiState {
  queueOpen: boolean
  toasts: ToastItem[]
  setQueueOpen: (open: boolean) => void
  showToast: (message: string, tone?: ToastTone) => void
  dismissToast: (id: number) => void
}

let toastId = 0

export const useUiStore = create<UiState>((set, get) => ({
  queueOpen: false,
  toasts: [],
  setQueueOpen: (queueOpen) => set({ queueOpen }),
  showToast: (message, tone = 'default') => {
    toastId += 1
    const id = toastId
    set((state) => ({ toasts: [...state.toasts, { id, message, tone }] }))
    window.setTimeout(() => get().dismissToast(id), 2800)
  },
  dismissToast: (id) =>
    set((state) => ({ toasts: state.toasts.filter((toast) => toast.id !== id) })),
}))
