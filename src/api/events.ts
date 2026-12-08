import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { isTauri } from './ipc'
import type {
  HistoryChangedPayload,
  PlayerProgressPayload,
  PlayerSnapshot,
  UpdateProgressPayload,
} from './types'

const noop: UnlistenFn = () => undefined

export async function onPlayerState(
  handler: (snapshot: PlayerSnapshot) => void,
): Promise<UnlistenFn> {
  if (!isTauri) {
    return noop
  }
  return listen<PlayerSnapshot>('player://state', (event) => handler(event.payload))
}

export async function onPlayerProgress(
  handler: (payload: PlayerProgressPayload) => void,
): Promise<UnlistenFn> {
  if (!isTauri) {
    return noop
  }
  return listen<PlayerProgressPayload>('player://progress', (event) =>
    handler(event.payload),
  )
}

export async function onHistoryChanged(
  handler: (payload: HistoryChangedPayload) => void,
): Promise<UnlistenFn> {
  if (!isTauri) {
    return noop
  }
  return listen<HistoryChangedPayload>('history://changed', (event) =>
    handler(event.payload),
  )
}

export async function onLibraryChanged(
  handler: () => void,
): Promise<UnlistenFn> {
  if (!isTauri) {
    return noop
  }
  return listen('library://changed', () => handler())
}

export async function onUpdateProgress(
  handler: (payload: UpdateProgressPayload) => void,
): Promise<UnlistenFn> {
  if (!isTauri) {
    return noop
  }
  return listen<UpdateProgressPayload>('update://progress', (event) =>
    handler(event.payload),
  )
}
