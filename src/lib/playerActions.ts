import type { PlayerSnapshot } from '../api/types'
import { usePlayerStore } from '../stores/playerStore'
import { useUiStore } from '../stores/uiStore'
import { formatAppError } from './errors'

export async function runPlayerAction(
  action: () => Promise<PlayerSnapshot>,
): Promise<void> {
  try {
    const snapshot = await action()
    usePlayerStore.getState().applySnapshot(snapshot)
  } catch (error) {
    useUiStore.getState().showToast(formatAppError(error), 'error')
  }
}
