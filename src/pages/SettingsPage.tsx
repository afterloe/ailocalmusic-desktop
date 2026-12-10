import { useCallback, useEffect, useState } from 'react'
import { open } from '@tauri-apps/plugin-dialog'
import { relaunch } from '@tauri-apps/plugin-process'
import {
  aiClearApiKey,
  aiSetApiKey,
  aiSettingsGet,
  aiSettingsUpdate,
  aiTasteTags,
  aiTestConnection,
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
  const [aiModel, setAiModel] = useState('deepseek-flash')
  const [aiCustomPrompt, setAiCustomPrompt] = useState('')
  const [aiKey, setAiKey] = useState('')
  const [aiSaving, setAiSaving] = useState(false)
  const [aiTesting, setAiTesting] = useState(false)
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
        }
      })
      .catch((reason) => {
        if (alive) {
          showToast(formatAppError(reason), 'error')
        }
      })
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
      let next = await aiSettingsUpdate(aiBaseUrl, aiModel, aiCustomPrompt)
      if (aiKey.trim().length > 0) {
        next = await aiSetApiKey(aiKey.trim())
        setAiKey('')
      }
      setAiConfig(next)
      showToast('AI 配置已保存')
      void refreshTasteTags()
    } catch (reason) {
      showToast(formatAppError(reason), 'error')
    } finally {
      setAiSaving(false)
    }
  }

  const testAi = async (): Promise<void> => {
    setAiTesting(true)
    try {
      if (aiKey.trim().length > 0) {
        const next = await aiSetApiKey(aiKey.trim())
        setAiConfig(next)
        setAiKey('')
      }
      const message = await aiTestConnection()
      showToast(message)
      void refreshTasteTags()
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
              <span>Key 只保存在本机系统密钥环，不进入前端页面</span>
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
            <label className="ai-settings-field">
              <span>模型</span>
              <input
                className="input"
                value={aiModel}
                placeholder="deepseek-flash"
                onChange={(event) => setAiModel(event.target.value)}
              />
            </label>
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
            <p className="ai-settings-hint">
              未配置 Key 或网络异常时，AI 推荐会自动使用本机规则；音频文件不会上传。
            </p>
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
