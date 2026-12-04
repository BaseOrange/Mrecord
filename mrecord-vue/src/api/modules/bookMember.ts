import { post } from '@/utils/request'

// ==================== 类型定义（MR-06 账簿共享）====================

/** 账簿角色 */
export type BookRole = 'owner' | 'editor' | 'viewer'

/** 成员状态 */
export type BookMemberStatus = 'active' | 'pending'

/** 账簿成员 */
export interface BookMember {
    userId: string
    nickname: string
    email: string
    role: BookRole
    status: BookMemberStatus
    isSelf: boolean
    joinTime?: string | null
}

/** 邀请信息（邀请接受页） */
export interface BookInviteInfo {
    bookId: string
    bookName: string
    ownerName: string
    role: BookRole
    isInvitee: boolean
}

/** 邀请成员传参 */
export interface InviteBookMemberParams {
    bookId: string
    email: string
    role: 'editor' | 'viewer'
}

/** 修改成员角色传参 */
export interface UpdateBookMemberRoleParams {
    bookId: string
    userId: string
    role: 'editor' | 'viewer'
}

/** 成员列表传参 */
export interface BookMemberListParams {
    bookId: string
}

/** 移除成员/退出共享传参 */
export interface BookMemberTargetParams {
    bookId: string
    userId?: string
}

// ==================== 接口方法 ====================

/** 获取账簿成员列表（owner 额外可见 pending 邀请） */
export function listBookMembers(data: BookMemberListParams) {
    return post<BookMember[]>('/book/member/list', data)
}

/** 邀请成员（邮箱必须已注册） */
export function inviteBookMember(data: InviteBookMemberParams) {
    return post<void>('/book/member/invite', data)
}

/** 修改成员角色 */
export function updateBookMemberRole(data: UpdateBookMemberRoleParams) {
    return post<void>('/book/member/updateRole', data)
}

/** 移除成员 */
export function removeBookMember(data: BookMemberTargetParams) {
    return post<void>('/book/member/remove', data)
}

/** 退出共享账簿 */
export function leaveBook(data: BookMemberTargetParams) {
    return post<void>('/book/member/leave', data)
}

/** 查询邀请信息（接受页展示） */
export function getBookInviteInfo(token: string) {
    return post<BookInviteInfo>('/book/member/inviteInfo', { token })
}

/** 接受邀请，返回账簿 ID */
export function acceptBookInvite(token: string) {
    return post<string>('/book/member/accept', { token })
}
