// 数据库备份管理接口（仅管理员）
import {post} from '@/utils/request'

/** 备份文件信息 */
export interface BackupFile {
    filename: string
    size: number
    modifiedAt: string
    kind: 'auto' | 'pre-restore' | string
}

/** 备份列表与当前库信息 */
export interface BackupListResponse {
    databasePath: string
    databaseSize: number
    schemaVersion: number
    backupDir: string
    retention: number
    files: BackupFile[]
}

/** 恢复请求结果 */
export interface RestoreBackupResponse {
    schemaVersion: number
    preRestoreFile: string
    restartRequired: boolean
    message: string
}

/** 查询备份列表 */
export function listBackups() {
    return post<BackupListResponse>('/backup/list', {})
}

/** 下载备份：不传 filename 时下载当前库的实时快照 */
export function downloadBackup(filename?: string) {
    return post<Blob>('/backup/download', filename ? {filename} : {}, {
        responseType: 'blob',
        timeout: 0,
    })
}

/** 上传备份并校验（写入待恢复文件，重启后生效） */
export function restoreBackup(file: File) {
    return post<RestoreBackupResponse>('/backup/restore', file, {
        headers: {'Content-Type': 'application/octet-stream'},
        timeout: 0,
    })
}
