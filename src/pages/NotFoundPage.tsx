import { useNavigate } from 'react-router-dom'
import { EmptyState } from '../components/ui/EmptyState'
import { PageHeader } from '../components/ui/PageHeader'

export function NotFoundPage() {
  const navigate = useNavigate()

  return (
    <div className="page">
      <PageHeader title="页面不存在" subtitle="链接可能已经失效" />
      <section className="card">
        <EmptyState
          icon="note"
          title="走错地方了"
          description="回到曲库继续听歌吧。"
        >
          <button type="button" className="btn btn-primary" onClick={() => navigate('/library')}>
            回到曲库
          </button>
        </EmptyState>
      </section>
    </div>
  )
}
