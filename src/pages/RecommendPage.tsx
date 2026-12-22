import { useEffect, useMemo, useState } from 'react'
import {
  aiGenerate,
  aiLastResult,
  aiSettingsGet,
  playerPlayQueue,
  playlistAddSongs,
  playlistCreate,
  playlistList,
} from '../api/ipc'
import type {
  AiEvent,
  AiOptions,
  AiRecommendationResult,
  AiSettingsView,
  PlaylistDto,
} from '../api/types'
import { formatAppError } from '../lib/errors'
import { formatDuration } from '../lib/format'
import { runPlayerAction } from '../lib/playerActions'
import { useUiStore } from '../stores/uiStore'
import { AiImportDialog } from '../components/ai/AiImportDialog'
import { AiPersonalizeDialog } from '../components/ai/AiPersonalizeDialog'
import { EmptyState } from '../components/ui/EmptyState'
import { Icon } from '../components/ui/Icon'
import { PageHeader } from '../components/ui/PageHeader'
import { PromptDialog } from '../components/ui/PromptDialog'

export function RecommendPage() {
  const showToast = useUiStore((state) => state.showToast)
  const [settings, setSettings] = useState<AiSettingsView | null>(null)
  const [result, setResult] = useState<AiRecommendationResult | null>(null)
  const [playlists, setPlaylists] = useState<PlaylistDto[]>([])
  const [loading, setLoading] = useState(false)
  const [status, setStatus] = useState('')
  const [reasoning, setReasoning] = useState('')
  const [content, setContent] = useState('')
  const [usage, setUsage] = useState<{ prompt: number; completion: number; total: number } | null>(
    null,
  )
  const [error, setError] = useState('')
  const [count, setCount] = useState(30)
  const [theme, setTheme] = useState('')
  const [excludeIds, setExcludeIds] = useState<number[]>([])
  const [showPersonalize, setShowPersonalize] = useState(false)
  const [showImport, setShowImport] = useState(false)
  const [showSavePlaylist, setShowSavePlaylist] = useState(false)
  const [showThinking, setShowThinking] = useState(false)

  const options = useMemo(
    () => ({ count, theme, excludePlaylistIds: excludeIds }),
    [count, theme, excludeIds],
  )

  useEffect(() => {
    let alive = true
    void Promise.all([aiSettingsGet(), aiLastResult(), playlistList()])
      .then(([nextSettings, last, nextPlaylists]) => {
        if (!alive) {
          return
        }
        setSettings(nextSettings)
        setResult(last)
        setPlaylists(nextPlaylists)
      })
      .catch((reason) => {
        if (alive) {
          setError(formatAppError(reason))
        }
      })
    return () => {
      alive = false
    }
  }, [])

  const playItems = (items: AiRecommendationResult['items'], index: number): void => {
    if (items.length === 0) {
      return
    }
    const ids = items.map((item) => item.songId)
    void runPlayerAction(() =>
      playerPlayQueue(ids, index, 'AI 推荐', 'sequence', true),
    )
  }

  const generate = async (opts: AiOptions = options): Promise<void> => {
    if (loading) {
      return
    }
    setLoading(true)
    setError('')
    setReasoning('')
    setContent('')
    setUsage(null)
    setStatus('准备本地曲库…')
    const handleEvent = (event: AiEvent): void => {
      if (event.kind === 'status') {
        setStatus(event.message)
      } else if (event.kind === 'reasoning') {
        setReasoning((value) => value + event.delta)
      } else if (event.kind === 'content') {
        setContent((value) => value + event.delta)
      } else if (event.kind === 'usage') {
        setUsage({
          prompt: event.prompt,
          completion: event.completion,
          total: event.total,
        })
      }
    }
    try {
      const nextResult = await aiGenerate(opts, handleEvent)
      setResult(nextResult)
      setStatus(nextResult.fromLocal ? '本机推荐已完成' : 'DeepSeek 推荐已完成')
      if (nextResult.items.length > 0) {
        playItems(nextResult.items, 0)
      }
      // 个性化推荐完成后清空个性化选项，下一次回到综合推荐
      if (
        opts.theme.trim().length > 0 ||
        opts.excludePlaylistIds.length > 0 ||
        opts.count !== 30
      ) {
        setCount(30)
        setTheme('')
        setExcludeIds([])
      }
    } catch (reason) {
      setError(formatAppError(reason))
      setStatus('')
    } finally {
      setLoading(false)
    }
  }

  const handleImported = (nextResult: AiRecommendationResult): void => {
    setResult(nextResult)
    setShowImport(false)
    setStatus('外部推荐已导入')
    showToast(`已导入 ${nextResult.items.length} 首外部推荐`)
  }

  const saveAsPlaylist = async (name: string): Promise<void> => {
    if (!result || result.items.length === 0) {
      return
    }
    try {
      const playlistId = await playlistCreate(name)
      await playlistAddSongs(
        playlistId,
        result.items.map((item) => item.songId),
      )
      setShowSavePlaylist(false)
      setPlaylists(await playlistList())
      showToast(`已保存为歌单《${name}》`)
    } catch (reason) {
      showToast(formatAppError(reason), 'error')
    }
  }

  const defaultPlaylistName = (): string => {
    const date = new Date()
    return `AI推荐 ${date.getMonth() + 1}-${date.getDate()} ${String(
      date.getHours(),
    ).padStart(2, '0')}:${String(date.getMinutes()).padStart(2, '0')}`
  }

  const displayReasoning = reasoning || result?.reasoning || ''
  const provider = result?.fromLocal ? '本机智能' : result?.provider || 'DeepSeek'

  return (
    <div className="page">
      <PageHeader
        title="AI 推荐"
        subtitle="根据听歌偏好 · 默认 30 首，可个性化"
        actions={
          <button
            type="button"
            className="btn btn-primary"
            disabled={loading}
            onClick={() => setShowImport(true)}
          >
            <Icon name="import" size={15} />
            导入
          </button>
        }
      />

      <section className="recommend-hero">
        <div className="recommend-orb">
          <Icon name="ai" size={32} />
        </div>
        <div className="recommend-copy">
          <h2>让 AI 从你的曲库里挑歌</h2>
          <p>从你的曲库里挑歌，可设置主题、数量和要排除的歌单。</p>
          <div className="recommend-tags">
            <span className="chip">{count} 首</span>
            <span className="chip">{theme.trim() || '综合推荐'}</span>
            {excludeIds.length > 0 ? (
              <span className="chip">排除 {excludeIds.length} 个歌单</span>
            ) : null}
            {settings && !settings.hasKey ? (
              <span className="chip">未配置 Key · 本机兜底</span>
            ) : null}
          </div>
        </div>
        <div className="recommend-actions">
          <button
            type="button"
            className="btn btn-ghost"
            disabled={loading}
            onClick={() => setShowPersonalize(true)}
          >
            个性化
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={loading}
            onClick={() => void generate()}
          >
            <Icon name="sparkle" size={15} />
            {loading ? '推荐中…' : '生成推荐'}
          </button>
        </div>
      </section>

      {error ? <div className="ai-error-card">{error}</div> : null}

      {loading ? (
        <section className="ai-run-card">
          <div className="ai-run-head">
            <span className="ai-live-dot" />
            <strong>{status || '正在生成推荐…'}</strong>
            <span>
              {usage
                ? `Token ${usage.total}`
                : reasoning
                  ? `思考 ${reasoning.length} 字`
                  : '等待模型返回'}
            </span>
          </div>
          {displayReasoning ? (
            <pre className="ai-thinking-stream">{displayReasoning}</pre>
          ) : null}
          {content ? <pre className="ai-content-stream">{content}</pre> : null}
        </section>
      ) : null}

      {result ? (
        <>
          <section className="ai-result-card">
            <div className="ai-result-head">
              <span className="ai-badge">
                <Icon name="ai" size={12} />
                {provider}
              </span>
              <span className="ai-result-model">{result.model}</span>
              <span className="ai-result-count">共 {result.items.length} 首</span>
            </div>
            <p className="ai-result-summary">{result.summary}</p>
            {result.tags.length > 0 ? (
              <div className="recommend-tags">
                {result.tags.map((tag) => (
                  <span className="chip" key={tag}>
                    {tag}
                  </span>
                ))}
              </div>
            ) : null}
            <div className="ai-result-meta">
              {result.promptTokens > 0 ? (
                <span>输入 {result.promptTokens}</span>
              ) : null}
              {result.completionTokens > 0 ? (
                <span>输出 {result.completionTokens}</span>
              ) : null}
              {result.totalTokens > 0 ? <span>总计 {result.totalTokens}</span> : null}
              <span>{new Date(result.updatedAt).toLocaleString('zh-CN')}</span>
            </div>
            <div className="ai-result-actions">
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => playItems(result.items, 0)}
              >
                <Icon name="play" size={14} />
                播放全部
              </button>
              <button
                type="button"
                className="btn btn-ghost"
                onClick={() => setShowSavePlaylist(true)}
              >
                <Icon name="list" size={14} />
                保存为歌单
              </button>
              {displayReasoning ? (
                <button
                  type="button"
                  className="btn btn-ghost"
                  onClick={() => setShowThinking((value) => !value)}
                >
                  {showThinking ? '收起思考过程' : '查看思考过程'}
                </button>
              ) : null}
            </div>
            {showThinking && displayReasoning ? (
              <pre className="ai-reasoning-box">{displayReasoning}</pre>
            ) : null}
          </section>

          <div className="ai-items">
            {result.items.map((item, index) => (
              <button
                type="button"
                className="ai-item-row"
                key={`${item.songId}-${index}`}
                onClick={() => playItems(result.items, index)}
              >
                <span className="ai-item-index">{String(index + 1).padStart(2, '0')}</span>
                <span className="ai-item-copy">
                  <span className="song-title">{item.title}</span>
                  <span className="song-artist">{item.artist || '未知艺术家'}</span>
                  <span className="ai-item-reason">{item.reason}</span>
                </span>
                <span className="song-duration">{formatDuration(item.durationMs)}</span>
                <Icon name="play" size={14} />
              </button>
            ))}
          </div>
        </>
      ) : !loading ? (
        <section className="card">
          <EmptyState
            icon="sparkle"
            title="还没有推荐结果"
            description="点击「生成推荐」开始"
          >
            <button
              type="button"
              className="btn btn-primary"
              disabled={loading}
              onClick={() => void generate()}
            >
              <Icon name="sparkle" size={15} />
              生成推荐
            </button>
          </EmptyState>
        </section>
      ) : null}

      {showPersonalize ? (
        <AiPersonalizeDialog
          count={count}
          theme={theme}
          playlists={playlists}
          selectedIds={excludeIds}
          onCancel={() => setShowPersonalize(false)}
          onConfirm={(nextCount, nextTheme, nextExcludes) => {
            setCount(nextCount)
            setTheme(nextTheme)
            setExcludeIds(nextExcludes)
            setShowPersonalize(false)
            if (loading) {
              showToast('个性化设置已保存，当前推荐生成中')
              return
            }
            // 个性化确认后直接按新条件生成推荐，不用再手动点一次「生成推荐」
            showToast('个性化设置已保存，开始生成推荐')
            void generate({
              count: nextCount,
              theme: nextTheme,
              excludePlaylistIds: nextExcludes,
            })
          }}
        />
      ) : null}

      {showImport ? (
        <AiImportDialog
          options={options}
          onCancel={() => setShowImport(false)}
          onImported={handleImported}
        />
      ) : null}

      {showSavePlaylist && result ? (
        <PromptDialog
          title="保存为歌单"
          message={`会把当前 ${result.items.length} 首 AI 推荐保存为新歌单。`}
          initialValue={defaultPlaylistName()}
          placeholder="歌单名称"
          confirmLabel="保存"
          onCancel={() => setShowSavePlaylist(false)}
          onConfirm={(name) => void saveAsPlaylist(name)}
        />
      ) : null}
    </div>
  )
}
