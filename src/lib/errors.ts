export function formatAppError(error: unknown): string {
  if (typeof error === 'string') {
    return error
  }
  if (error && typeof error === 'object') {
    const maybe = error as { message?: unknown; code?: unknown }
    if (typeof maybe.message === 'string' && maybe.message.length > 0) {
      return maybe.message
    }
    if (typeof maybe.code === 'string' && maybe.code.length > 0) {
      return maybe.code
    }
  }
  return '操作失败，请稍后重试'
}
