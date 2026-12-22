export type SkinId = 'teal' | 'ink' | 'sienna' | 'crimson'
export type ThemeMode = 'system' | 'light' | 'dark'
export type PlayMode = 'sequence' | 'shuffle' | 'single'
export type SongSort = 'title' | 'artist' | 'added' | 'plays' | 'duration'

export interface SongDto {
  id: number
  title: string
  artist: string
  album: string
  durationMs: number
  favorite: boolean
  playCount: number
}

export interface PlaylistDto {
  id: number
  name: string
  songCount: number
  createdAt: number
}

export interface LibraryStats {
  songCount: number
  playlistCount: number
  playCount: number
}

export interface AppInfo {
  name: string
  version: string
}

export interface PlayerSnapshot {
  currentSong: SongDto | null
  queue: SongDto[]
  currentIndex: number | null
  isPlaying: boolean
  mode: PlayMode
  volume: number
  source: string
  positionMs: number
  durationMs: number
  audioError: string | null
}

export interface ScanSummary {
  scanned: number
  imported: number
  skipped: number
  failed: number
  folders: number
}

export type ScanEvent =
  | { kind: 'started'; total: number }
  | { kind: 'progress'; current: number; total: number; file: string }
  | { kind: 'finished'; summary: ScanSummary }

export interface PlayerProgressPayload {
  positionMs: number
  durationMs: number
}

export interface HistoryChangedPayload {
  songId: number
}

export interface PlaylistDetailDto {
  playlist: PlaylistDto
  songs: SongDto[]
}

export type MoveDirection = 'up' | 'down'

export interface HistoryEntryDto {
  songId: number
  title: string
  artist: string
  playedAt: number
}

export interface HistoryOverviewDto {
  totalPlays: number
  songCount: number
  topArtist: string
}

export interface TxtImportSummary {
  files: number
  total: number
  matched: number
  skippedFiles: number
  playlistNames: string[]
}

export type TxtImportEvent =
  | { kind: 'started'; files: number }
  | { kind: 'reading'; index: number; total: number; file: string }
  | {
      kind: 'writing'
      index: number
      total: number
      name: string
      matched: number
    }
  | { kind: 'finished'; summary: TxtImportSummary }

export interface AiItem {
  songId: number
  title: string
  artist: string
  reason: string
  durationMs: number
}

export interface AiRecommendationResult {
  summary: string
  provider: string
  model: string
  tags: string[]
  items: AiItem[]
  reasoning: string
  fromLocal: boolean
  promptTokens: number
  completionTokens: number
  totalTokens: number
  updatedAt: number
}

export type AiEvent =
  | { kind: 'status'; message: string }
  | { kind: 'reasoning'; delta: string; total: number }
  | { kind: 'content'; delta: string; total: number }
  | { kind: 'usage'; prompt: number; completion: number; total: number }
  | { kind: 'done'; result: AiRecommendationResult }

export interface AiOptions {
  count: number
  theme: string
  excludePlaylistIds: number[]
}

export interface AiSettingsView {
  baseUrl: string
  model: string
  customPrompt: string
  hasKey: boolean
  keyringAvailable: boolean
}

export interface AiTasteTagsView {
  tags: string[]
  updatedAt: number
}

export interface TokenUsageDay {
  day: string
  promptTokens: number
  completionTokens: number
  totalTokens: number
}

export interface AiLibraryExport {
  libraryText: string
  prompt: string
  count: number
}

export interface LyricLineDto {
  timeMs: number
  text: string
}

export interface LyricsDto {
  lines: LyricLineDto[]
  offsetMs: number
}

export interface EqSettingsDto {
  enabled: boolean
  bands: number[]
}

export interface AppSettingsView {
  closeToTray: boolean
  autoCheckUpdate: boolean
  updateEndpoint: string
}

export interface LyricsImportSummary {
  total: number
  matched: number
  skipped: number
}

export interface UpdateCheckDto {
  available: boolean
  currentVersion: string
  version: string | null
  notes: string | null
  date: string | null
}

export interface UpdateProgressPayload {
  downloaded: number
  total: number | null
}
