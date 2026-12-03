import {post} from '@/utils/request'

/** 更新检查状态 */
export interface UpdateStatus {
  /** 当前程序版本 */
  currentVersion: string
  /** 最新版本（无缓存时为 null） */
  latestVersion: string | null
  /** 是否有更新 */
  updateAvailable: boolean
  /** Release 页面地址 */
  releaseUrl: string | null
  /** 上次成功检查时间 */
  checkedAt: string | null
  /** 是否允许检查 */
  enabled: boolean
  /** 本次检查失败原因 */
  error: string | null
}

/** 查询缓存的更新状态（不发起网络请求） */
export function getUpdateStatus() {
  return post<UpdateStatus>('/update/status')
}

/** 检查更新；force=true 时忽略 24 小时缓存 */
export function checkUpdate(force = false) {
  return post<UpdateStatus>('/update/check', {force})
}

/** 开启/关闭更新检查 */
export function setUpdateEnabled(enabled: boolean) {
  return post<UpdateStatus>('/update/enabled', {enabled})
}
