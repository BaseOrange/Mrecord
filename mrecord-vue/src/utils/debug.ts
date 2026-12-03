//! 前端调试日志开关。
//!
//! 生产环境默认关闭，避免控制台噪音；需要排查问题时在浏览器控制台执行
//! `localStorage.setItem('MRECORD_DEBUG', '1')` 后刷新页面即可打开。
//! 开发环境（`import.meta.env.DEV`）始终开启。

const STORAGE_KEY = 'MRECORD_DEBUG'

/** 当前是否允许输出调试日志（开发环境或手动打开开关）。 */
export function isDebugEnabled(): boolean {
  if (import.meta.env.DEV) return true
  try {
    const value = localStorage.getItem(STORAGE_KEY)
    return value === '1' || value === 'true'
  } catch {
    // 隐私模式等场景下 localStorage 可能不可用，按关闭处理
    return false
  }
}

/** 调试日志：仅在 `isDebugEnabled()` 为真时输出。 */
export function debugLog(...args: unknown[]): void {
  if (isDebugEnabled()) console.log(...args)
}

/** 调试警告：仅在 `isDebugEnabled()` 为真时输出。 */
export function debugWarn(...args: unknown[]): void {
  if (isDebugEnabled()) console.warn(...args)
}
