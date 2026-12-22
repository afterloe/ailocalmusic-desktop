import { useCallback, useEffect, useState } from 'react'
import { open } from '@tauri-apps/plugin-dialog'
import { relaunch } from '@tauri-apps/plugin-process'
import {
  aiClearApiKey,
  aiLastResult,
  aiListModels,
  aiSetApiKey,
  aiSettingsGet,
  aiSettingsUpdate,
  aiTasteTags,
  aiTestConnection,
  aiTokenUsage,
  appSettingsGet,
  appSettingsUpdate,
  getAppInfo,
  isTauri,
  lyricsImportBatch,
  playerEqGet,
  playerSetEq,
  updateCheck,
  updateInstall,
} from '../api/ipc'
import { onHistoryChanged, onUpdateProgress } from '../api/events'
import type {
  AiSettingsView,
  AppInfo,
  AppSettingsView,
  ThemeMode,
  TokenUsageDay,
  UpdateCheckDto,
  UpdateProgressPayload,
} from '../api/types'
import { formatAppError } from '../lib/errors'
import { SKINS } from '../lib/theme'
import { useLibraryStore } from '../stores/libraryStore'
import { useSettingsStore } from '../stores/settingsStore'
import { useUiStore } from '../stores/uiStore'
import { Icon } from '../components/ui/Icon'
import { PageHeader } from '../components/ui/PageHeader'

const EQ_BANDS = ['60Hz', '230Hz', '910Hz', '3.6kHz', '14kHz']

const EQ_PRESETS: { id: string; label: string; enabled: boolean; bands: number[] }[] = [
  { id: 'off', label: '关闭', enabled: false, bands: [0, 0, 0, 0, 0] },
  { id: 'vocal', label: '人声增强', enabled: true, bands: [-1, 1.5, 3, 2, 0] },
  { id: 'bass', label: '低音增强', enabled: true, bands: [6, 4, 0, -1, -1] },
  { id: 'pop', label: '流行', enabled: true, bands: [-1, 1, 2, 2, 1] },
  { id: 'rock', label: '摇滚', enabled: true, bands: [4, 2, -2, 2, 4] },
  { id: 'spatial', label: '环绕声场', enabled: true, bands: [2, -1, 0, 2, 3] },
  { id: 'system', label: '原声直通', enabled: false, bands: [0, 0, 0, 0, 0] },
]

const THEME_OPTIONS: { value: ThemeMode; label: string }[] = [
  { value: 'system', label: '跟随系统' },
  { value: 'light', label: '浅色' },
  { value: 'dark', label: '深色' },
]

const DEFAULT_AI_MODEL = 'deepseek-flash'
const TOKEN_CHART_DAYS = 7

function dayKey(date: Date): string {
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(
    date.getDate(),
  ).padStart(2, '0')}`
}

function chartStartDate(): Date {
  const today = new Date()
  return new Date(
    today.getFullYear(),
    today.getMonth(),
    today.getDate() - (TOKEN_CHART_DAYS - 1),
  )
}

/** 取最近 7 天（含今天）的本地日期，接口没返回的日期按 0 补齐 */
function buildTokenDays(rows: TokenUsageDay[]): TokenUsageDay[] {
  const start = chartStartDate()
  const byDay = new Map(rows.map((row) => [row.day, row]))
  const days: TokenUsageDay[] = []
  for (let i = 0; i < TOKEN_CHART_DAYS; i++) {
    const date = new Date(start.getFullYear(), start.getMonth(), start.getDate() + i)
    const key = dayKey(date)
    const hit = byDay.get(key)
    days.push(
      hit
        ? { ...hit, day: key }
        : { day: key, promptTokens: 0, completionTokens: 0, totalTokens: 0 },
    )
  }
  return days
}

function tokenCountLabel(value: number): string {
  if (value <= 0) {
    return ''
  }
  if (value >= 1_000_000) {
    return `${(value / 1_000_000).toFixed(1)}M`
  }
  if (value >= 10_000) {
    return `${(value / 1000).toFixed(0)}k`
  }
  if (value >= 1000) {
    return `${(value / 1000).toFixed(1)}k`
  }
  return String(value)
}

function tokenDayLabel(day: string, index: number): string {
  if (index === TOKEN_CHART_DAYS - 1) {
    return '今天'
  }
  return day.length >= 10 ? day.slice(5) : day
}

export function SettingsPage() {
  const skin = useSettingsStore((state) => state.skin)
  const setSkin = useSettingsStore((state) => state.setSkin)
  const themeMode = useSettingsStore((state) => state.themeMode)
  const setThemeMode = useSettingsStore((state) => state.setThemeMode)
  const stats = useLibraryStore((state) => state.stats)
  const folders = useLibraryStore((state) => state.folders)
  const scanning = useLibraryStore((state) => state.scanning)
  const addFolder = useLibraryStore((state) => state.addFolder)
  const removeFolder = useLibraryStore((state) => state.removeFolder)
  const scan = useLibraryStore((state) => state.scan)
  const showToast = useUiStore((state) => state.showToast)
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null)
  const [aiConfig, setAiConfig] = useState<AiSettingsView | null>(null)
  const [aiBaseUrl, setAiBaseUrl] = useState('https://api.deepseek.com')
  const [aiModel, setAiModel] = useState(DEFAULT_AI_MODEL)
  const [aiCustomPrompt, setAiCustomPrompt] = useState('')
  const [aiKey, setAiKey] = useState('')
  const [aiSaving, setAiSaving] = useState(false)
  const [aiTesting, setAiTesting] = useState(false)
  const [modelCustom, setModelCustom] = useState(false)
  const [customModel, setCustomModel] = useState('')
  /** 接口实时查询到的可用模型（GET /models），不写死 */
  const [availableModels, setAvailableModels] = useState<string[]>([])
  const [modelsLoading, setModelsLoading] = useState(false)
  const [modelsError, setModelsError] = useState('')
  const [tokenDays, setTokenDays] = useState<TokenUsageDay[]>(() => buildTokenDays([]))
  const [usageTotal, setUsageTotal] = useState(0)
  const [usagePrompt, setUsagePrompt] = useState(0)
  const [usageCompletion, setUsageCompletion] = useState(0)
  const [tasteTags, setTasteTags] = useState<string[]>([])
  const [eqEnabled, setEqEnabled] = useState(false)
  const [eqBands, setEqBands] = useState<number[]>([0, 0, 0, 0, 0])
  const [eqPreset, setEqPreset] = useState('off')
  const [appSettings, setAppSettings] = useState<AppSettingsView | null>(null)
  const [closeToTray, setCloseToTray] = useState(false)
  const [autoCheckUpdate, setAutoCheckUpdate] = useState(false)
  const [updateEndpoint, setUpdateEndpoint] = useState('')
  const [savingAppSettings, setSavingAppSettings] = useState(false)
  const [checkingUpdate, setCheckingUpdate] = useState(false)
  const [installingUpdate, setInstallingUpdate] = useState(false)
  const [updateInfo, setUpdateInfo] = useState<UpdateCheckDto | null>(null)
  const [updateProgress, setUpdateProgress] =
    useState<UpdateProgressPayload | null>(null)

  /** 从接口拉取可用模型列表；模型会迭代，不在客户端写死，失败时回退到已保存模型 + 自定义输入 */
  const loadModels = async (savedModel?: string): Promise<void> => {
    if (modelsLoading) {
      return
    }
    const current = savedModel ?? aiModel
    setModelsLoading(true)
    setModelsError('')
    try {
      const models = await aiListModels()
      setAvailableModels(models)
      if (models.length === 0) {
        setModelsError('接口未返回可用模型，可点「自定义」手动填写模型 ID')
      } else if (models.includes(current)) {
        // 已保存的模型就在接口列表中：按列表项选中
        setModelCustom(false)
        setCustomModel('')
      } else if (current.trim().length > 0) {
        // 已保存的模型不在列表中：按自定义模型保留
        setModelCustom(true)
        setCustomModel(current)
      }
    } catch (reason) {
      setAvailableModels([])
      setModelsError(`获取模型列表失败：${formatAppError(reason)}`)
    } finally {
      setModelsLoading(false)
    }
  }

  /** 保存/测试连接时实际使用的模型 ID */
  const effectiveModel = (): string => {
    if (modelCustom && customModel.trim().length > 0) {
      return customModel.trim()
    }
    return aiModel.trim().length > 0 ? aiModel.trim() : DEFAULT_AI_MODEL
  }

  const refreshTokenUsage = async (): Promise<void> => {
    try {
      const rows = await aiTokenUsage(chartStartDate().getTime())
      setTokenDays(buildTokenDays(rows))
    } catch {
      // 统计加载失败时保留当前柱状图
    }
  }

  const tokenWeekTotal = (): number =>
    tokenDays.reduce((sum, item) => sum + item.totalTokens, 0)

  const tokenBarHeight = (value: number): number => {
    const max = tokenDays.reduce((top, item) => Math.max(top, item.totalTokens), 0)
    if (max <= 0 || value <= 0) {
      return 3
    }
    const height = Math.round((value / max) * 54)
    return height < 4 ? 4 : height
  }

  useEffect(() => {
    let alive = true
    void getAppInfo().then((info) => {
      if (alive) {
        setAppInfo(info)
      }
    })
    void aiSettingsGet()
      .then((value) => {
        if (alive) {
          setAiConfig(value)
          setAiBaseUrl(value.baseUrl)
          setAiModel(value.model)
          setAiCustomPrompt(value.customPrompt)
          if (value.hasKey) {
            void loadModels(value.model)
          }
        }
      })
      .catch((reason) => {
        if (alive) {
          showToast(formatAppError(reason), 'error')
        }
      })
    void aiTokenUsage(chartStartDate().getTime())
      .then((rows) => {
        if (alive) {
          setTokenDays(buildTokenDays(rows))
        }
      })
      .catch(() => undefined)
    void aiLastResult()
      .then((last) => {
        if (alive && last) {
          setUsageTotal(last.totalTokens)
          setUsagePrompt(last.promptTokens)
          setUsageCompletion(last.completionTokens)
        }
      })
      .catch(() => undefined)
    void playerEqGet()
      .then((value) => {
        if (alive) {
          setEqEnabled(value.enabled)
          setEqBands(value.bands)
          const preset = EQ_PRESETS.find(
            (item) =>
              item.enabled === value.enabled &&
              item.bands.every((band, index) => band === value.bands[index]),
          )
          setEqPreset(preset?.id ?? (value.enabled ? 'custom' : 'off'))
        }
      })
      .catch(() => undefined)
    void appSettingsGet()
      .then((value) => {
        if (alive) {
          setAppSettings(value)
          setCloseToTray(value.closeToTray)
          setAutoCheckUpdate(value.autoCheckUpdate)
          setUpdateEndpoint(value.updateEndpoint)
        }
      })
      .catch(() => undefined)
    return () => {
      alive = false
    }
  }, [showToast])

  useEffect(() => {
    let unlisten: (() => void) | undefined
    void onUpdateProgress((payload) => setUpdateProgress(payload)).then((fn) => {
      unlisten = fn
    })
    return () => unlisten?.()
  }, [])

  const refreshTasteTags = useCallback(async (): Promise<void> => {
    try {
      const view = await aiTasteTags()
      setTasteTags(view.tags)
    } catch {
      // 标签生成失败时保留已有显示
    }
  }, [])

  useEffect(() => {
    let alive = true
    const refresh = async (): Promise<void> => {
      if (alive) {
        await refreshTasteTags()
      }
    }
    void refresh()
    let unlisten: (() => void) | undefined
    void onHistoryChanged(() => {
      void refresh()
    }).then((cleanup) => {
      if (alive) {
        unlisten = cleanup
      } else {
        cleanup()
      }
    })
    return () => {
      alive = false
      unlisten?.()
    }
  }, [refreshTasteTags])

  const saveAiConfig = async (): Promise<void> => {
    setAiSaving(true)
    try {
      const model = effectiveModel()
      setAiModel(model)
      let next = await aiSettingsUpdate(aiBaseUrl, model, aiCustomPrompt)
      if (aiKey.trim().length > 0) {
        next = await aiSetApiKey(aiKey.trim())
        setAiKey('')
      }
      setAiConfig(next)
      showToast('AI 配置已保存')
      void refreshTasteTags()
      if (next.hasKey && availableModels.length === 0) {
        void loadModels(model)
      }
    } catch (reason) {
      showToast(formatAppError(reason), 'error')
    } finally {
      setAiSaving(false)
    }
  }

  const testAi = async (): Promise<void> => {
    setAiTesting(true)
    try {
      const model = effectiveModel()
      setAiModel(model)
      if (aiKey.trim().length > 0) {
        const next = await aiSetApiKey(aiKey.trim())
        setAiConfig(next)
        setAiKey('')
      }
      const message = await aiTestConnection()
      showToast(message)
      void refreshTasteTags()
      void refreshTokenUsage()
    } catch (reason) {
      showToast(formatAppError(reason), 'error')
    } finally {
      setAiTesting(false)
    }
  }

  const clearAiKey = async (): Promise<void> => {
    try {
      const next = await aiClearApiKey()
      setAiConfig(next)
      setAvailableModels([])
      setModelsError('')
      showToast('已清除 API Key')
    } catch (reason) {
      showToast(formatAppError(reason), 'error')
    }
  }

  const persistAppSettings = async (
    next: Partial<
      Pick<AppSettingsView, 'closeToTray' | 'autoCheckUpdate' | 'updateEndpoint'>
    > = {},
    announce = false,
  ): Promise<AppSettingsView> => {
    setSavingAppSettings(true)
    try {
      const value = await appSettingsUpdate(
        next.closeToTray ?? closeToTray,
        next.autoCheckUpdate ?? autoCheckUpdate,
        next.updateEndpoint ?? updateEndpoint,
      )
      setAppSettings(value)
      setCloseToTray(value.closeToTray)
      setAutoCheckUpdate(value.autoCheckUpdate)
      setUpdateEndpoint(value.updateEndpoint)
      if (announce) {
        showToast('系统设置已保存')
      }
      return value
    } finally {
      setSavingAppSettings(false)
    }
  }

  const toggleCloseToTray = async (value: boolean): Promise<void> => {
    setCloseToTray(value)
    try {
      await persistAppSettings({ closeToTray: value })
      showToast(value ? '关闭窗口时将最小化到托盘' : '关闭窗口时将退出应用')
    } catch (reason) {
      setCloseToTray(!value)
      showToast(formatAppError(reason), 'error')
    }
  }

  const toggleAutoCheck = async (value: boolean): Promise<void> => {
    if (value && updateEndpoint.trim().length === 0) {
      showToast('请先填写更新源地址', 'error')
      return
    }
    setAutoCheckUpdate(value)
    try {
      await persistAppSettings({ autoCheckUpdate: value })
    } catch (reason) {
      setAutoCheckUpdate(!value)
      showToast(formatAppError(reason), 'error')
    }
  }

  const importLyricsFiles = async (): Promise<void> => {
    try {
      const selected = await open({
        multiple: true,
        filters: [{ name: 'LRC 歌词', extensions: ['lrc'] }],
        title: '批量选择歌词文件',
      })
      if (!selected) {
        return
      }
      const paths = Array.isArray(selected) ? selected : [selected]
      const summary = await lyricsImportBatch(paths)
      showToast(
        summary.total === 0
          ? '没有找到可导入的 .lrc 文件'
          : `歌词导入：匹配 ${summary.matched} / 共 ${summary.total}`,
      )
    } catch (reason) {
      showToast(formatAppError(reason), 'error')
    }
  }

  const importLyricsFolder = async (): Promise<void> => {
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: '选择歌词文件夹',
      })
      if (!selected || Array.isArray(selected)) {
        return
      }
      const summary = await lyricsImportBatch([selected])
      showToast(
        summary.total === 0
          ? '文件夹里没有 .lrc 文件'
          : `歌词导入：匹配 ${summary.matched} / 共 ${summary.total}`,
      )
    } catch (reason) {
      showToast(formatAppError(reason), 'error')
    }
  }

  const checkForUpdates = async (): Promise<void> => {
    setCheckingUpdate(true)
    setUpdateInfo(null)
    setUpdateProgress(null)
    try {
      const saved = await persistAppSettings({ updateEndpoint })
      if (!saved.updateEndpoint) {
        showToast('请先填写更新源地址', 'error')
        return
      }
      const info = await updateCheck()
      setUpdateInfo(info)
      showToast(
        info.available
          ? `发现新版本 ${info.version}`
          : `当前已是最新版本 ${info.currentVersion}`,
      )
    } catch (reason) {
      showToast(formatAppError(reason), 'error')
    } finally {
      setCheckingUpdate(false)
    }
  }

  const installUpdate = async (): Promise<void> => {
    setInstallingUpdate(true)
    setUpdateProgress(null)
    try {
      const info = await updateInstall()
      if (!info.available) {
        showToast('当前已是最新版本')
        return
      }
      showToast('更新已下载，正在完成安装')
      // Tauri 的 Windows NSIS 安装器会自行重启应用；其他平台需要显式重启。
      if (!/Windows/i.test(navigator.userAgent)) {
        window.setTimeout(() => {
          void relaunch()
        }, 800)
      }
    } catch (reason) {
      showToast(formatAppError(reason), 'error')
    } finally {
      setInstallingUpdate(false)
    }
  }

  const addMusicFolder = async (): Promise<void> => {
    if (!isTauri) {
      showToast('文件夹扫描只在桌面版可用。')
      return
    }
    try {
      const selected = await open({
        directory: true,
        multiple: true,
        title: '选择音乐文件夹',
      })
      if (!selected) {
        return
      }
      const paths = Array.isArray(selected) ? selected : [selected]
      for (const path of paths) {
        await addFolder(path)
      }
      const summary = await scan()
      showToast(
        `扫描完成：新增 ${summary.imported} 首，跳过 ${summary.skipped} 首`,
      )
    } catch (reason) {
      showToast(formatAppError(reason), 'error')
    }
  }

  const scanMusicFolders = async (): Promise<void> => {
    if (folders.length === 0) {
      await addMusicFolder()
      return
    }
    try {
      const summary = await scan()
      showToast(
        `扫描完成：新增 ${summary.imported} 首，跳过 ${summary.skipped} 首`,
      )
    } catch (reason) {
      showToast(formatAppError(reason), 'error')
    }
  }

  const removeMusicFolder = async (path: string): Promise<void> => {
    try {
      await removeFolder(path)
      showToast('已移除扫描文件夹')
    } catch (reason) {
      showToast(formatAppError(reason), 'error')
    }
  }

  return (
    <div className="page">
      <PageHeader
        title="我的"
        subtitle="本地音乐 · 播放与音效 · AI 推荐"
      />

      <div className="settings-grid">
        <section className="card settings-card">
          <div className="settings-card-head">
            <Icon name="sparkle" size={18} />
            <div>
              <h2>AI 口味标签</h2>
              <p>根据最近 7 天听歌历史自动生成</p>
            </div>
          </div>
          <div className="recommend-tags">
            {tasteTags.length > 0 ? (
              tasteTags.map((tag) => (
                <span className="chip" key={tag}>
                  {tag}
                </span>
              ))
            ) : (
              <span className="ai-settings-hint">
                暂无标签；播放一些歌曲并配置 DeepSeek Key 后自动生成。
              </span>
            )}
          </div>
        </section>

        <section className="card settings-card">
          <div className="settings-card-head">
            <Icon name="sparkle" size={18} />
            <div>
              <h2>外观</h2>
              <p>主题跟随系统，也可以手动覆盖</p>
            </div>
          </div>
          <div className="setting-row">
            <div className="setting-row-label">
              <strong>明暗主题</strong>
              <span>深色模式只改变界面，不影响音乐文件</span>
            </div>
            <div className="segmented">
              {THEME_OPTIONS.map((option) => (
                <button
                  key={option.value}
                  type="button"
                  className={themeMode === option.value ? 'active' : ''}
                  onClick={() => setThemeMode(option.value)}
                >
                  {option.label}
                </button>
              ))}
            </div>
          </div>
          <div className="setting-row">
            <div className="setting-row-label">
              <strong>主题皮肤</strong>
              <span>四套配色会同步到侧栏、按钮和播放页</span>
            </div>
          </div>
          <div className="skin-cards">
            {SKINS.map((item) => (
              <button
                key={item.id}
                type="button"
                className={skin === item.id ? 'skin-card active' : 'skin-card'}
                onClick={() => setSkin(item.id)}
              >
                <span
                  className="skin-card-disc"
                  style={{
                    background: `linear-gradient(135deg, ${item.accent}, ${item.bright})`,
                  }}
                />
                {item.label}
              </button>
            ))}
          </div>
        </section>

        <section className="card settings-card">
          <div className="settings-card-head">
            <Icon name="equalizer" size={18} />
            <div>
              <h2>音效与均衡器</h2>
              <p>5 段 EQ 实时作用于当前播放</p>
            </div>
          </div>
          <div className="eq-presets">
            {EQ_PRESETS.map((preset) => (
              <button
                key={preset.id}
                type="button"
                className={eqPreset === preset.id ? 'eq-preset active' : 'eq-preset'}
                onClick={() => {
                  setEqEnabled(preset.enabled)
                  setEqBands([...preset.bands])
                  setEqPreset(preset.id)
                  void playerSetEq(preset.enabled, preset.bands).catch((reason) =>
                    showToast(formatAppError(reason), 'error'),
                  )
                }}
              >
                {preset.label}
              </button>
            ))}
            {eqPreset === 'custom' ? <span className="chip">自定义</span> : null}
            <span className="chip">{eqEnabled ? 'EQ 已开启' : 'EQ 已关闭'}</span>
          </div>
          <div className="eq-sliders">
            {EQ_BANDS.map((label, index) => (
              <label className="eq-row" key={label}>
                <span>{label}</span>
                <input
                  className="range"
                  type="range"
                  min="-12"
                  max="12"
                  step="0.5"
                  value={eqBands[index]}
                  onChange={(event) => {
                    const next = [...eqBands]
                    next[index] = Number(event.target.value)
                    setEqBands(next)
                    setEqEnabled(true)
                    setEqPreset('custom')
                    void playerSetEq(true, next).catch((reason) =>
                      showToast(formatAppError(reason), 'error'),
                    )
                  }}
                />
                <small>
                  {eqBands[index] > 0 ? '+' : ''}
                  {eqBands[index]}dB
                </small>
              </label>
            ))}
          </div>
          <p className="ai-settings-hint">
            调整会立即生效并保存；关闭或选择“原声直通”时不改变原始音频。
          </p>
        </section>

        <section className="card settings-card">
          <div className="settings-card-head">
            <Icon name="ai" size={18} />
            <div>
              <h2>AI 推荐</h2>
              <p>DeepSeek 全曲库推荐与本地兜底</p>
            </div>
          </div>
          <div className="setting-row">
            <div className="setting-row-label">
              <strong>DeepSeek API Key</strong>
              <span>{aiConfig?.hasKey ? '已保存 Key' : '尚未配置 Key'}</span>
            </div>
            <span className="chip">{aiConfig?.hasKey ? '已配置' : '未配置'}</span>
          </div>
          <div className="ai-settings-form">
            <label className="ai-settings-field">
              <span>API Key</span>
              <input
                className="input"
                type="password"
                value={aiKey}
                placeholder={
                  aiConfig?.hasKey
                    ? '已配置 Key，如需更换请重新输入'
                    : 'DeepSeek API Key (sk-...)'
                }
                onChange={(event) => setAiKey(event.target.value)}
                autoComplete="off"
              />
            </label>
            <label className="ai-settings-field">
              <span>接口地址</span>
              <input
                className="input"
                value={aiBaseUrl}
                onChange={(event) => setAiBaseUrl(event.target.value)}
              />
            </label>
            <div className="ai-settings-field">
              <div className="ai-model-head">
                <span>模型</span>
                <button
                  type="button"
                  className="ai-model-refresh"
                  disabled={modelsLoading || !aiConfig?.hasKey}
                  onClick={() => void loadModels()}
                >
                  {modelsLoading ? '获取中…' : '刷新模型列表'}
                </button>
              </div>
              <div className="ai-model-chips">
                {availableModels.length > 0 ? (
                  availableModels.map((id) => (
                    <button
                      key={id}
                      type="button"
                      className={
                        !modelCustom && aiModel === id
                          ? 'ai-model-chip active'
                          : 'ai-model-chip'
                      }
                      onClick={() => {
                        setModelCustom(false)
                        setAiModel(id)
                      }}
                    >
                      {id}
                    </button>
                  ))
                ) : aiModel ? (
                  // 列表还没拉到（未配置 Key / 请求失败）时至少显示已保存的模型
                  <button
                    type="button"
                    className={!modelCustom ? 'ai-model-chip active' : 'ai-model-chip'}
                    onClick={() => setModelCustom(false)}
                  >
                    {aiModel}
                  </button>
                ) : null}
                <button
                  type="button"
                  className={modelCustom ? 'ai-model-chip active' : 'ai-model-chip'}
                  onClick={() => setModelCustom(true)}
                >
                  自定义
                </button>
              </div>
              {modelsError ? <div className="ai-model-error">{modelsError}</div> : null}
              {modelCustom ? (
                <input
                  className="input"
                  value={customModel}
                  placeholder="输入模型 ID"
                  onChange={(event) => setCustomModel(event.target.value)}
                />
              ) : null}
            </div>
            <label className="ai-settings-field">
              <span>自定义偏好（可选）</span>
              <textarea
                className="input ai-preferences-input"
                value={aiCustomPrompt}
                placeholder="例如：多推荐华语独立音乐，少推荐英文歌"
                onChange={(event) => setAiCustomPrompt(event.target.value)}
              />
            </label>
            {aiConfig && !aiConfig.keyringAvailable ? (
              <div className="ai-keyring-warning">
                当前系统密钥环不可用，Key 只在本次运行内有效；重新启动后需要再次填写。
              </div>
            ) : null}
            <div className="ai-settings-actions">
              <button
                type="button"
                className="btn btn-primary"
                disabled={aiSaving}
                onClick={() => void saveAiConfig()}
              >
                {aiSaving ? '保存中…' : '保存配置'}
              </button>
              <button
                type="button"
                className="btn btn-ghost"
                disabled={aiTesting}
                onClick={() => void testAi()}
              >
                {aiTesting ? '测试中…' : '测试连接'}
              </button>
              <button
                type="button"
                className="btn btn-ghost"
                onClick={() => void clearAiKey()}
              >
                清除 Key
              </button>
            </div>
            <div className="token-chart">
              <div className="token-chart-head">
                <span>近 7 天 Token 消耗</span>
                <span>共 {tokenWeekTotal()}</span>
              </div>
              <div className="token-chart-bars">
                {tokenDays.map((item, index) => (
                  <div className="token-chart-col" key={item.day}>
                    <span className="token-chart-count">
                      {tokenCountLabel(item.totalTokens)}
                    </span>
                    <div
                      className={
                        index === tokenDays.length - 1
                          ? 'token-chart-bar today'
                          : 'token-chart-bar'
                      }
                      style={{ height: tokenBarHeight(item.totalTokens) }}
                      title={`${item.day}：${item.totalTokens} tokens`}
                    />
                    <span
                      className={
                        index === tokenDays.length - 1
                          ? 'token-chart-day today'
                          : 'token-chart-day'
                      }
                    >
                      {tokenDayLabel(item.day, index)}
                    </span>
                  </div>
                ))}
              </div>
              {tokenWeekTotal() === 0 ? (
                <div className="ai-settings-hint">暂无消耗记录</div>
              ) : null}
            </div>
            {usageTotal > 0 ? (
              <p className="ai-settings-hint">
                上次推荐消耗：总 {usageTotal}（输入 {usagePrompt} / 输出 {usageCompletion}）
              </p>
            ) : null}
            <p className="ai-settings-hint">推荐时仅上传曲库文字信息，不会上传音频文件</p>
          </div>
        </section>

        <section className="card settings-card">
          <div className="settings-card-head">
            <Icon name="folder" size={18} />
            <div>
              <h2>音乐库</h2>
              <p>扫描本机文件夹，不上传音频</p>
            </div>
          </div>
          <div className="setting-row">
            <div className="setting-row-label">
              <strong>本地曲库</strong>
              <span>{stats.songCount} 首歌曲 · {stats.playCount} 次播放</span>
            </div>
            <div className="folder-actions">
              <button
                type="button"
                className="btn btn-ghost"
                disabled={scanning}
                onClick={() => void addMusicFolder()}
              >
                添加文件夹
              </button>
              <button
                type="button"
                className="btn btn-soft"
                disabled={scanning}
                onClick={() => void scanMusicFolders()}
              >
                {scanning ? '扫描中…' : '立即扫描'}
              </button>
            </div>
          </div>
          <div className="folder-list">
            {folders.length === 0 ? (
              <div className="folder-empty">还没有扫描文件夹</div>
            ) : (
              folders.map((folder) => (
                <div className="folder-row" key={folder}>
                  <Icon name="folder" size={14} />
                  <span title={folder}>{folder}</span>
                  <button
                    type="button"
                    className="icon-btn"
                    aria-label="移除扫描文件夹"
                    onClick={() => void removeMusicFolder(folder)}
                  >
                    <Icon name="close" size={13} />
                  </button>
                </div>
              ))
            )}
          </div>
          <div className="setting-row">
            <div className="setting-row-label">
              <strong>支持格式</strong>
              <span>
                MP3 / FLAC / M4A / AAC / OGG / WAV / OPUS / WMA（Windows）
              </span>
            </div>
          </div>
        </section>

        <section className="card settings-card">
          <div className="settings-card-head">
            <Icon name="equalizer" size={18} />
            <div>
              <h2>播放与系统</h2>
              <p>媒体键、托盘、无缝播放与格式支持</p>
            </div>
          </div>
          <div className="setting-row">
            <div className="setting-row-label">
              <strong>系统媒体键</strong>
              <span>
                已接入 Windows 系统媒体传输控件（SMTC）：键盘媒体键、蓝牙耳机与系统媒体面板均可控制播放。
              </span>
            </div>
            <span className="chip">已启用</span>
          </div>
          <div className="setting-row">
            <div className="setting-row-label">
              <strong>关闭窗口时</strong>
              <span>选择最小化到托盘后，可从托盘菜单重新打开或退出。</span>
            </div>
            <div className="segmented">
              <button
                type="button"
                className={closeToTray ? '' : 'active'}
                disabled={savingAppSettings}
                onClick={() => void toggleCloseToTray(false)}
              >
                退出
              </button>
              <button
                type="button"
                className={closeToTray ? 'active' : ''}
                disabled={savingAppSettings}
                onClick={() => void toggleCloseToTray(true)}
              >
                最小化到托盘
              </button>
            </div>
          </div>
          <div className="setting-row">
            <div className="setting-row-label">
              <strong>无缝播放</strong>
              <span>当前曲目结束前 6 秒预解码下一首，同一条音频流内切换，曲间无静音。</span>
            </div>
            <span className="chip">已启用</span>
          </div>
          <div className="setting-row">
            <div className="setting-row-label">
              <strong>托盘菜单</strong>
              <span>显示主界面、播放/暂停、上一首、下一首与退出。</span>
            </div>
          </div>
        </section>

        <section className="card settings-card">
          <div className="settings-card-head">
            <Icon name="note" size={18} />
            <div>
              <h2>歌词</h2>
              <p>同名 LRC、内嵌歌词与批量导入</p>
            </div>
          </div>
          <div className="setting-row">
            <div className="setting-row-label">
              <strong>自动加载</strong>
              <span>
                播放时优先读取音频同目录下的同名 .lrc；没有时读取标签中的内嵌歌词，并自动缓存。
              </span>
            </div>
          </div>
          <div className="ai-settings-actions">
            <button
              type="button"
              className="btn btn-ghost"
              onClick={() => void importLyricsFiles()}
            >
              批量导入 LRC 文件
            </button>
            <button
              type="button"
              className="btn btn-ghost"
              onClick={() => void importLyricsFolder()}
            >
              导入歌词文件夹
            </button>
          </div>
          <p className="ai-settings-hint">
            按歌词文件名与歌曲文件名或标题匹配；已有歌词会被新文件覆盖，偏移量重置为 0。
          </p>
        </section>

        <section className="card settings-card">
          <div className="settings-card-head">
            <Icon name="sparkle" size={18} />
            <div>
              <h2>关于与更新</h2>
              <p>个人使用的桌面版 · 自动更新</p>
            </div>
          </div>
          <div className="setting-row">
            <div className="setting-row-label">
              <strong>{appInfo?.name ?? 'AI 本地音乐播放器'}</strong>
              <span>
                版本 {appInfo?.version ?? '0.1.0'} · Rust + Tauri + SQLite
              </span>
            </div>
          </div>
          <div className="setting-row">
            <div className="setting-row-label">
              <strong>数据</strong>
              <span>曲库、歌单和听歌历史保存在本机；音频文件不会被复制或上传。</span>
            </div>
          </div>
          <div className="setting-row">
            <div className="setting-row-label">
              <strong>更新源</strong>
              <span>
                填写 Tauri `latest.json` 的完整地址。更新包使用内置公钥校验签名。
              </span>
            </div>
            {appSettings?.updateEndpoint ? (
              <span className="chip">已配置</span>
            ) : (
              <span className="chip">未配置</span>
            )}
          </div>
          <label className="ai-settings-field">
            <span>latest.json 地址</span>
            <input
              className="input"
              value={updateEndpoint}
              placeholder="https://example.com/ailocalmusic/latest.json"
              onChange={(event) => setUpdateEndpoint(event.target.value)}
            />
          </label>
          <div className="setting-row">
            <div className="setting-row-label">
              <strong>启动时检查更新</strong>
              <span>只提示新版本，不会在后台自动下载或安装。</span>
            </div>
            <div className="segmented">
              <button
                type="button"
                className={autoCheckUpdate ? '' : 'active'}
                onClick={() => void toggleAutoCheck(false)}
              >
                关闭
              </button>
              <button
                type="button"
                className={autoCheckUpdate ? 'active' : ''}
                onClick={() => void toggleAutoCheck(true)}
              >
                开启
              </button>
            </div>
          </div>
          <div className="ai-settings-actions">
            <button
              type="button"
              className="btn btn-ghost"
              disabled={savingAppSettings}
              onClick={() => {
                void persistAppSettings({ updateEndpoint }, true).catch((reason) =>
                  showToast(formatAppError(reason), 'error'),
                )
              }}
            >
              保存更新设置
            </button>
            <button
              type="button"
              className="btn btn-primary"
              disabled={checkingUpdate || installingUpdate}
              onClick={() => void checkForUpdates()}
            >
              {checkingUpdate ? '检查中…' : '检查更新'}
            </button>
          </div>
          {updateInfo ? (
            <div className="update-status">
              {updateInfo.available ? (
                <>
                  <div>
                    发现新版本 <strong>{updateInfo.version}</strong>
                    {updateInfo.date ? ` · ${updateInfo.date.slice(0, 10)}` : ''}
                  </div>
                  {updateInfo.notes ? (
                    <pre className="update-notes">{updateInfo.notes}</pre>
                  ) : null}
                  <button
                    type="button"
                    className="btn btn-primary"
                    disabled={installingUpdate}
                    onClick={() => void installUpdate()}
                  >
                    {installingUpdate ? '下载并安装中…' : '下载并安装'}
                  </button>
                </>
              ) : (
                <div>当前已是最新版本 {updateInfo.currentVersion}</div>
              )}
            </div>
          ) : null}
          {updateProgress ? (
            <div className="update-status">
              <div>
                正在下载更新：{Math.round(updateProgress.downloaded / 1024)} KB
                {updateProgress.total
                  ? ` / ${Math.round(updateProgress.total / 1024)} KB`
                  : ''}
              </div>
              {updateProgress.total ? (
                <div className="progress-track">
                  <div
                    className="progress-fill"
                    style={{
                      width: `${Math.min(
                        100,
                        (updateProgress.downloaded / updateProgress.total) * 100,
                      )}%`,
                    }}
                  />
                </div>
              ) : null}
            </div>
          ) : null}
        </section>
      </div>
    </div>
  )
}
