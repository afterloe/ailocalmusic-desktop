import { dialogPortal } from './DialogPortal'
import { Icon } from './Icon'

interface ImportOverlayProps {
  message: string
  percentage?: number
}

export function ImportOverlay({ message, percentage }: ImportOverlayProps) {
  return dialogPortal(
    <div className="import-overlay" aria-live="polite">
      <div className="import-panel">
        <div className="import-disc">
          <Icon name="note" size={22} />
        </div>
        <div className="import-title">正在导入 TXT 歌单</div>
        <div className="import-message">{message || '正在读取文件…'}</div>
        <div className="import-track">
          <div
            className="import-fill"
            style={{
              width: `${Math.max(4, Math.min(100, percentage ?? 20))}%`,
            }}
          />
        </div>
        <div className="import-privacy">仅在本机匹配，不会上传你的文件</div>
      </div>
    </div>,
  )
}
