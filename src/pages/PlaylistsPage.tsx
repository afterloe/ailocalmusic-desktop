import { useEffect, useState } from 'react'
import { useNavigate } from 'react-router-dom'
import { open } from '@tauri-apps/plugin-dialog'
import { isTauri } from '../api/ipc'
import type { PlaylistDto } from '../api/types'
import { formatAppError } from '../lib/errors'
import { usePlaylistStore } from '../stores/playlistStore'
import { useUiStore } from '../stores/uiStore'
import { EmptyState } from '../components/ui/EmptyState'
import { Icon } from '../components/ui/Icon'
import { ConfirmDialog } from '../components/ui/ConfirmDialog'
import { ImportOverlay } from '../components/ui/ImportOverlay'
import { PageHeader } from '../components/ui/PageHeader'
import { PromptDialog } from '../components/ui/PromptDialog'

export function PlaylistsPage() {
  const navigate = useNavigate()
  const playlists = usePlaylistStore((state) => state.playlists)
  const load = usePlaylistStore((state) => state.load)
  const create = usePlaylistStore((state) => state.create)
  const rename = usePlaylistStore((state) => state.rename)
  const remove = usePlaylistStore((state) => state.remove)
  const importTxt = usePlaylistStore((state) => state.importTxt)
  const showToast = useUiStore((state) => state.showToast)
  const [showCreate, setShowCreate] = useState(false)
  const [renameTarget, setRenameTarget] = useState<PlaylistDto | null>(null)
  const [deleteTarget, setDeleteTarget] = useState<PlaylistDto | null>(null)
  const [menuFor, setMenuFor] = useState<number | null>(null)
  const [importing, setImporting] = useState(false)
  const [importMessage, setImportMessage] = useState('')
  const [importPercent, setImportPercent] = useState(0)

  useEffect(() => {
    void load()
  }, [load])

  const doCreate = async (value: string): Promise<void> => {
    try {
      await create(value)
      setShowCreate(false)
      showToast('歌单已创建')
    } catch (error) {
      showToast(formatAppError(error), 'error')
    }
  }

  const doRename = async (value: string): Promise<void> => {
    if (!renameTarget) {
      return
    }
    try {
      await rename(renameTarget.id, value)
      setRenameTarget(null)
      showToast('已重命名')
    } catch (error) {
      showToast(formatAppError(error), 'error')
    }
  }

  const doDelete = async (): Promise<void> => {
    if (!deleteTarget) {
      return
    }
    try {
      await remove(deleteTarget.id)
      setDeleteTarget(null)
      showToast('歌单已删除')
    } catch (error) {
      showToast(formatAppError(error), 'error')
    }
  }

  const doImport = async (): Promise<void> => {
    if (!isTauri) {
      showToast('TXT 导入只在桌面版可用。')
      return
    }
    let selected: string | string[] | null = null
    try {
      selected = await open({
        multiple: true,
        filters: [{ name: '歌单文本', extensions: ['txt'] }],
        title: '选择歌单 TXT（最多 20 个）',
      })
    } catch (error) {
      showToast(formatAppError(error), 'error')
      return
    }
    if (!selected) {
      return
    }
    const paths = (Array.isArray(selected) ? selected : [selected]).slice(0, 20)
    setImporting(true)
    setImportPercent(8)
    setImportMessage('正在读取文件…')
    try {
      const summary = await importTxt(paths, (event) => {
        if (event.kind === 'reading') {
          setImportMessage(
            `正在读取 ${event.index}/${event.total}：${event.file}`,
          )
          setImportPercent(20)
        } else if (event.kind === 'writing') {
          setImportMessage(
            `正在写入《${event.name}》：匹配 ${event.matched} 首`,
          )
          setImportPercent(75)
        } else if (event.kind === 'finished') {
          setImportPercent(100)
        }
      })
      if (summary.playlistNames.length === 0) {
        showToast(
          summary.total > 0
            ? `没有匹配到本地歌曲（共 ${summary.total} 行）`
            : '所选文件没有可导入的歌曲',
          'error',
        )
      } else {
        showToast(
          `已导入 ${summary.playlistNames.length} 个歌单：匹配 ${summary.matched}/${summary.total} 首` +
            (summary.skippedFiles > 0
              ? `，${summary.skippedFiles} 个文件无匹配`
              : ''),
        )
      }
    } catch (error) {
      showToast(formatAppError(error), 'error')
    } finally {
      setImporting(false)
    }
  }

  return (
    <div className="page">
      <PageHeader
        title="歌单"
        subtitle={`共 ${playlists.length} 个歌单`}
        actions={
          <>
            <button
              type="button"
              className="btn btn-ghost"
              onClick={() => void doImport()}
              disabled={importing}
            >
              <Icon name="import" size={15} />
              文件导入
            </button>
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => setShowCreate(true)}
            >
              <Icon name="plus" size={15} />
              新建歌单
            </button>
          </>
        }
      />

      <section className="ai-playlist-card">
        <div className="playlist-icon ai">
          <Icon name="ai" size={24} />
        </div>
        <div className="playlist-copy">
          <div className="playlist-name">AI 歌单</div>
          <div className="playlist-meta">智能推荐 · 点击进入 AI 推荐</div>
        </div>
        <button
          type="button"
          className="btn btn-soft"
          onClick={() => navigate('/recommend')}
        >
          去推荐
          <Icon name="chevron_right" size={14} />
        </button>
      </section>

      {playlists.length === 0 ? (
        <section className="card">
          <EmptyState
            icon="list"
            title="还没有歌单"
            description="可以新建歌单，或导入一个 TXT 文件；每个文件会成为一个歌单，只匹配本地已有的歌曲。"
          >
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => setShowCreate(true)}
            >
              <Icon name="plus" size={15} />
              新建歌单
            </button>
          </EmptyState>
        </section>
      ) : (
        <div className="playlist-grid">
          {playlists.map((playlist) => (
            <div
              key={playlist.id}
              className="playlist-card playlist-clickable"
              onClick={() => navigate(`/playlists/${playlist.id}`)}
              role="button"
              tabIndex={0}
              onKeyDown={(event) => {
                if (event.key === 'Enter') {
                  navigate(`/playlists/${playlist.id}`)
                }
              }}
            >
              <div className="playlist-icon">
                <Icon name="list" size={21} />
              </div>
              <div className="playlist-copy">
                <div className="playlist-name">{playlist.name}</div>
                <div className="playlist-meta">共 {playlist.songCount} 首</div>
              </div>
              <button
                type="button"
                className="icon-btn playlist-more"
                aria-label="歌单操作"
                onClick={(event) => {
                  event.stopPropagation()
                  setMenuFor(menuFor === playlist.id ? null : playlist.id)
                }}
              >
                <Icon name="more" size={16} />
              </button>
              {menuFor === playlist.id ? (
                <div
                  className="playlist-menu"
                  onClick={(event) => event.stopPropagation()}
                >
                  <button
                    type="button"
                    onClick={() => {
                      setMenuFor(null)
                      setRenameTarget(playlist)
                    }}
                  >
                    重命名歌单
                  </button>
                  <button
                    type="button"
                    className="danger"
                    onClick={() => {
                      setMenuFor(null)
                      setDeleteTarget(playlist)
                    }}
                  >
                    删除歌单
                  </button>
                </div>
              ) : null}
            </div>
          ))}
        </div>
      )}

      {showCreate ? (
        <PromptDialog
          title="新建歌单"
          placeholder="歌单名称"
          confirmLabel="创建"
          onCancel={() => setShowCreate(false)}
          onConfirm={(value) => void doCreate(value)}
        />
      ) : null}
      {renameTarget ? (
        <PromptDialog
          title="重命名歌单"
          initialValue={renameTarget.name}
          placeholder="歌单名称"
          confirmLabel="保存"
          onCancel={() => setRenameTarget(null)}
          onConfirm={(value) => void doRename(value)}
        />
      ) : null}
      {deleteTarget ? (
        <ConfirmDialog
          title="删除歌单"
          message={`确定删除《${deleteTarget.name}》吗？歌单内的歌曲不会被删除。`}
          confirmLabel="删除"
          danger
          onCancel={() => setDeleteTarget(null)}
          onConfirm={() => void doDelete()}
        />
      ) : null}
      {importing ? (
        <ImportOverlay message={importMessage} percentage={importPercent} />
      ) : null}
    </div>
  )
}
