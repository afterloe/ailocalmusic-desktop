import { Channel, invoke } from '@tauri-apps/api/core'
import type {
  AiEvent,
  AiLibraryExport,
  AiOptions,
  AiRecommendationResult,
  AiSettingsView,
  AiTasteTagsView,
  AppInfo,
  AppSettingsView,
  EqSettingsDto,
  HistoryEntryDto,
  HistoryOverviewDto,
  LibraryStats,
  LyricsDto,
  LyricsImportSummary,
  MoveDirection,
  PlaylistDetailDto,
  PlaylistDto,
  PlayMode,
  PlayerSnapshot,
  ScanEvent,
  ScanSummary,
  SongDto,
  SongSort,
  TokenUsageDay,
  TxtImportEvent,
  TxtImportSummary,
  UpdateCheckDto,
} from './types'

export const isTauri =
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window

const EMPTY_STATS: LibraryStats = {
  songCount: 0,
  playlistCount: 0,
  playCount: 0,
}

export const EMPTY_PLAYER_SNAPSHOT: PlayerSnapshot = {
  currentSong: null,
  queue: [],
  currentIndex: null,
  isPlaying: false,
  mode: 'shuffle',
  volume: 0.8,
  source: '',
  positionMs: 0,
  durationMs: 0,
  audioError: null,
}

export async function getLibraryStats(): Promise<LibraryStats> {
  if (!isTauri) {
    return EMPTY_STATS
  }
  return invoke<LibraryStats>('library_stats')
}

export async function getAppInfo(): Promise<AppInfo> {
  if (!isTauri) {
    return { name: 'AI 本地音乐播放器', version: '0.1.0' }
  }
  return invoke<AppInfo>('app_info')
}

export async function libraryList(
  query: string,
  sort: SongSort,
): Promise<SongDto[]> {
  if (!isTauri) {
    return []
  }
  return invoke<SongDto[]>('library_list', { query, sort })
}

export async function libraryFolders(): Promise<string[]> {
  if (!isTauri) {
    return []
  }
  return invoke<string[]>('library_folders')
}

export async function libraryAddFolder(path: string): Promise<string[]> {
  if (!isTauri) {
    return []
  }
  return invoke<string[]>('library_add_folder', { path })
}

export async function libraryRemoveFolder(path: string): Promise<string[]> {
  if (!isTauri) {
    return []
  }
  return invoke<string[]>('library_remove_folder', { path })
}

export async function libraryScan(
  onEvent: (event: ScanEvent) => void,
): Promise<ScanSummary> {
  const empty: ScanSummary = {
    scanned: 0,
    imported: 0,
    skipped: 0,
    failed: 0,
    folders: 0,
  }
  if (!isTauri) {
    return empty
  }
  const channel = new Channel<ScanEvent>()
  channel.onmessage = onEvent
  return invoke<ScanSummary>('library_scan', { onEvent: channel })
}

export async function playerSnapshot(): Promise<PlayerSnapshot> {
  if (!isTauri) {
    return EMPTY_PLAYER_SNAPSHOT
  }
  return invoke<PlayerSnapshot>('player_snapshot')
}

export async function playerPlayQueue(
  songIds: number[],
  startIndex: number,
  source: string,
  mode: PlayMode,
  autoplay = true,
): Promise<PlayerSnapshot> {
  if (!isTauri) {
    return EMPTY_PLAYER_SNAPSHOT
  }
  return invoke<PlayerSnapshot>('player_play_queue', {
    songIds,
    startIndex,
    source,
    mode,
    autoplay,
  })
}

export async function playerPlayLibrarySong(
  songId: number,
  visibleSongIds: number[],
  source: string,
): Promise<PlayerSnapshot> {
  if (!isTauri) {
    return EMPTY_PLAYER_SNAPSHOT
  }
  return invoke<PlayerSnapshot>('player_play_library_song', {
    songId,
    visibleSongIds,
    source,
  })
}

export async function playerPlayIndex(
  index: number,
  autoplay = true,
): Promise<PlayerSnapshot> {
  if (!isTauri) {
    return EMPTY_PLAYER_SNAPSHOT
  }
  return invoke<PlayerSnapshot>('player_play_index', { index, autoplay })
}

export async function playerToggle(): Promise<PlayerSnapshot> {
  if (!isTauri) {
    return EMPTY_PLAYER_SNAPSHOT
  }
  return invoke<PlayerSnapshot>('player_toggle')
}

export async function playerPlay(): Promise<PlayerSnapshot> {
  if (!isTauri) {
    return EMPTY_PLAYER_SNAPSHOT
  }
  return invoke<PlayerSnapshot>('player_play')
}

export async function playerPause(): Promise<PlayerSnapshot> {
  if (!isTauri) {
    return EMPTY_PLAYER_SNAPSHOT
  }
  return invoke<PlayerSnapshot>('player_pause')
}

export async function playerNext(): Promise<PlayerSnapshot> {
  if (!isTauri) {
    return EMPTY_PLAYER_SNAPSHOT
  }
  return invoke<PlayerSnapshot>('player_next')
}

export async function playerPrevious(): Promise<PlayerSnapshot> {
  if (!isTauri) {
    return EMPTY_PLAYER_SNAPSHOT
  }
  return invoke<PlayerSnapshot>('player_previous')
}

export async function playerSeek(positionMs: number): Promise<PlayerSnapshot> {
  if (!isTauri) {
    return EMPTY_PLAYER_SNAPSHOT
  }
  return invoke<PlayerSnapshot>('player_seek', { positionMs })
}

export async function playerSetVolume(volume: number): Promise<PlayerSnapshot> {
  if (!isTauri) {
    return EMPTY_PLAYER_SNAPSHOT
  }
  return invoke<PlayerSnapshot>('player_set_volume', { volume })
}

export async function playerSetMode(mode: PlayMode): Promise<PlayerSnapshot> {
  if (!isTauri) {
    return EMPTY_PLAYER_SNAPSHOT
  }
  return invoke<PlayerSnapshot>('player_set_mode', { mode })
}

export async function playerRemoveQueueItem(
  index: number,
): Promise<PlayerSnapshot> {
  if (!isTauri) {
    return EMPTY_PLAYER_SNAPSHOT
  }
  return invoke<PlayerSnapshot>('player_remove_queue_item', { index })
}

export async function playerClearQueue(): Promise<PlayerSnapshot> {
  if (!isTauri) {
    return EMPTY_PLAYER_SNAPSHOT
  }
  return invoke<PlayerSnapshot>('player_clear_queue')
}

export async function librarySetFavorite(
  id: number,
  favorite: boolean,
): Promise<void> {
  if (!isTauri) {
    return
  }
  await invoke('library_set_favorite', { id, favorite })
}

export async function libraryFavorites(
  query: string,
  sort: SongSort,
): Promise<SongDto[]> {
  if (!isTauri) {
    return []
  }
  return invoke<SongDto[]>('library_favorites', { query, sort })
}

export async function playlistList(): Promise<PlaylistDto[]> {
  if (!isTauri) {
    return []
  }
  return invoke<PlaylistDto[]>('playlist_list')
}

export async function playlistDetail(
  id: number,
): Promise<PlaylistDetailDto | null> {
  if (!isTauri) {
    return null
  }
  return invoke<PlaylistDetailDto | null>('playlist_detail', { id })
}

export async function playlistCreate(name: string): Promise<number> {
  if (!isTauri) {
    return -1
  }
  return invoke<number>('playlist_create', { name })
}

export async function playlistRename(id: number, name: string): Promise<void> {
  if (!isTauri) {
    return
  }
  await invoke('playlist_rename', { id, name })
}

export async function playlistDelete(id: number): Promise<void> {
  if (!isTauri) {
    return
  }
  await invoke('playlist_delete', { id })
}

export async function playlistAddSongs(
  id: number,
  songIds: number[],
): Promise<number> {
  if (!isTauri) {
    return 0
  }
  return invoke<number>('playlist_add_songs', { id, songIds })
}

export async function playlistRemoveSongs(
  id: number,
  songIds: number[],
): Promise<void> {
  if (!isTauri) {
    return
  }
  await invoke('playlist_remove_songs', { id, songIds })
}

export async function playlistMoveSong(
  id: number,
  songId: number,
  direction: MoveDirection,
): Promise<void> {
  if (!isTauri) {
    return
  }
  await invoke('playlist_move_song', { id, songId, direction })
}

export async function playlistImportTxt(
  paths: string[],
  onEvent: (event: TxtImportEvent) => void,
): Promise<TxtImportSummary> {
  const empty: TxtImportSummary = {
    files: 0,
    total: 0,
    matched: 0,
    skippedFiles: 0,
    playlistNames: [],
  }
  if (!isTauri) {
    return empty
  }
  const channel = new Channel<TxtImportEvent>()
  channel.onmessage = onEvent
  return invoke<TxtImportSummary>('playlist_import_txt', {
    paths,
    onEvent: channel,
  })
}

export async function playlistExportTxt(
  id: number,
  path: string,
): Promise<void> {
  if (!isTauri) {
    return
  }
  await invoke('playlist_export_txt', { id, path })
}

export async function historyList(limit = 200): Promise<HistoryEntryDto[]> {
  if (!isTauri) {
    return []
  }
  return invoke<HistoryEntryDto[]>('history_list', { limit })
}

export async function historyOverview(): Promise<HistoryOverviewDto> {
  if (!isTauri) {
    return { totalPlays: 0, songCount: 0, topArtist: '' }
  }
  return invoke<HistoryOverviewDto>('history_overview')
}

export async function aiSettingsGet(): Promise<AiSettingsView> {
  if (!isTauri) {
    return {
      baseUrl: 'https://api.deepseek.com',
      model: 'deepseek-flash',
      customPrompt: '',
      hasKey: false,
      keyringAvailable: false,
    }
  }
  return invoke<AiSettingsView>('ai_settings_get')
}

export async function aiSettingsUpdate(
  baseUrl: string,
  model: string,
  customPrompt: string,
): Promise<AiSettingsView> {
  if (!isTauri) {
    throw new Error('AI 配置只在桌面版可用')
  }
  return invoke<AiSettingsView>('ai_settings_update', {
    baseUrl,
    model,
    customPrompt,
  })
}

export async function aiSetApiKey(key: string): Promise<AiSettingsView> {
  if (!isTauri) {
    throw new Error('AI 配置只在桌面版可用')
  }
  return invoke<AiSettingsView>('ai_set_api_key', { key })
}

export async function aiClearApiKey(): Promise<AiSettingsView> {
  if (!isTauri) {
    throw new Error('AI 配置只在桌面版可用')
  }
  return invoke<AiSettingsView>('ai_clear_api_key')
}

export async function aiTestConnection(): Promise<string> {
  if (!isTauri) {
    return '仅桌面版可用'
  }
  return invoke<string>('ai_test_connection')
}

export async function aiListModels(): Promise<string[]> {
  if (!isTauri) {
    return []
  }
  return invoke<string[]>('ai_list_models')
}

export async function aiTokenUsage(sinceMs: number): Promise<TokenUsageDay[]> {
  if (!isTauri) {
    return []
  }
  return invoke<TokenUsageDay[]>('ai_token_usage', { sinceMs })
}

export async function aiGenerate(
  options: AiOptions,
  onEvent: (event: AiEvent) => void,
): Promise<AiRecommendationResult> {
  if (!isTauri) {
    throw new Error('AI 推荐只在桌面版可用')
  }
  const channel = new Channel<AiEvent>()
  channel.onmessage = onEvent
  return invoke<AiRecommendationResult>('ai_generate', {
    options,
    onEvent: channel,
  })
}

export async function aiLastResult(): Promise<AiRecommendationResult | null> {
  if (!isTauri) {
    return null
  }
  return invoke<AiRecommendationResult | null>('ai_last_result')
}

export async function aiTasteTags(): Promise<AiTasteTagsView> {
  if (!isTauri) {
    return { tags: [], updatedAt: 0 }
  }
  return invoke<AiTasteTagsView>('ai_taste_tags')
}

export async function aiImportExternalText(
  text: string,
): Promise<AiRecommendationResult> {
  if (!isTauri) {
    throw new Error('AI 导入只在桌面版可用')
  }
  return invoke<AiRecommendationResult>('ai_import_external_text', { text })
}

export async function aiImportExternalFile(
  path: string,
): Promise<AiRecommendationResult> {
  if (!isTauri) {
    throw new Error('AI 导入只在桌面版可用')
  }
  return invoke<AiRecommendationResult>('ai_import_external_file', { path })
}

export async function aiBuildLibrary(
  options: AiOptions,
): Promise<AiLibraryExport> {
  if (!isTauri) {
    return { libraryText: '', prompt: '', count: options.count }
  }
  return invoke<AiLibraryExport>('ai_build_library', { options })
}

export async function aiSaveLibrary(
  options: AiOptions,
  path: string,
): Promise<void> {
  if (!isTauri) {
    return
  }
  await invoke('ai_save_library', { options, path })
}

export async function lyricsGet(songId: number): Promise<LyricsDto | null> {
  if (!isTauri) {
    return null
  }
  return invoke<LyricsDto | null>('lyrics_get', { songId })
}

export async function lyricsImport(
  songId: number,
  path: string,
): Promise<LyricsDto> {
  if (!isTauri) {
    throw new Error('歌词导入只在桌面版可用')
  }
  return invoke<LyricsDto>('lyrics_import', { songId, path })
}

export async function lyricsSetOffset(
  songId: number,
  offsetMs: number,
): Promise<LyricsDto> {
  if (!isTauri) {
    throw new Error('歌词设置只在桌面版可用')
  }
  return invoke<LyricsDto>('lyrics_set_offset', { songId, offsetMs })
}

export async function lyricsDelete(songId: number): Promise<void> {
  if (!isTauri) {
    return
  }
  await invoke('lyrics_delete', { songId })
}

export async function lyricsImportBatch(
  paths: string[],
): Promise<LyricsImportSummary> {
  if (!isTauri) {
    return { total: 0, matched: 0, skipped: 0 }
  }
  return invoke<LyricsImportSummary>('lyrics_import_batch', { paths })
}

export async function appSettingsGet(): Promise<AppSettingsView> {
  if (!isTauri) {
    return { closeToTray: false, autoCheckUpdate: false, updateEndpoint: '' }
  }
  return invoke<AppSettingsView>('app_settings_get')
}

export async function appSettingsUpdate(
  closeToTray: boolean,
  autoCheckUpdate: boolean,
  updateEndpoint: string,
): Promise<AppSettingsView> {
  if (!isTauri) {
    return { closeToTray, autoCheckUpdate, updateEndpoint }
  }
  return invoke<AppSettingsView>('app_settings_update', {
    closeToTray,
    autoCheckUpdate,
    updateEndpoint,
  })
}

export async function updateCheck(): Promise<UpdateCheckDto> {
  if (!isTauri) {
    return {
      available: false,
      currentVersion: '0.1.0',
      version: null,
      notes: null,
      date: null,
    }
  }
  return invoke<UpdateCheckDto>('update_check')
}

export async function updateInstall(): Promise<UpdateCheckDto> {
  if (!isTauri) {
    throw new Error('自动更新只在桌面版可用')
  }
  return invoke<UpdateCheckDto>('update_install')
}

export async function playerEqGet(): Promise<EqSettingsDto> {
  if (!isTauri) {
    return { enabled: false, bands: [0, 0, 0, 0, 0] }
  }
  return invoke<EqSettingsDto>('player_eq_get')
}

export async function playerSetEq(
  enabled: boolean,
  bands: number[],
): Promise<EqSettingsDto> {
  if (!isTauri) {
    return { enabled, bands }
  }
  return invoke<EqSettingsDto>('player_set_eq', { enabled, bands })
}
