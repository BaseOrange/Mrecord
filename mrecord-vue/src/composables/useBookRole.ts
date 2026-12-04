import { ref } from 'vue'
import { listBooks } from '@/api/modules/book'

export type BookRole = 'owner' | 'editor' | 'viewer'

/**
 * 读取当前用户对指定账簿的真实角色。
 *
 * 角色必须来自服务端，不能信任路由 query——否则手动改 URL 就能让
 * viewer 看到编辑入口（接口层虽会拦截，但体验不严谨）。
 * 加载完成前默认按 viewer 处理，避免只读用户短暂看到可编辑 UI。
 */
export function useBookRole(bookId: string) {
  const role = ref<BookRole>('viewer')
  const roleLoaded = ref(false)

  const loadRole = async () => {
    try {
      const res = await listBooks({ pageNum: 1, pageSize: 100 })
      const book = res?.records?.find((item) => item.id === bookId)
      if (book?.role) role.value = book.role
    } catch {
      // 拦截器已提示；保持只读兜底
    } finally {
      roleLoaded.value = true
    }
  }

  return { role, roleLoaded, loadRole }
}
