<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { Snackbar } from '@varlet/ui'
import {
  inviteBookMember,
  leaveBook,
  listBookMembers,
  removeBookMember,
  updateBookMemberRole
} from '@/api/modules/bookMember'
import type { BookMember, BookRole } from '@/api/modules/bookMember'
import PageHeader from '@/components/PageHeader.vue'
import StateView from '@/components/StateView.vue'
import AppIcon from '@/components/AppIcon.vue'

const route = useRoute()
const router = useRouter()
const bookId = route.params.bookId as string
const bookName = (route.query.name as string) || '账簿'

const members = ref<BookMember[]>([])
const loading = ref(false)

const myRole = computed<BookRole>(() => members.value.find((m) => m.isSelf)?.role || 'viewer')
const isOwner = computed(() => myRole.value === 'owner')
const activeCount = computed(() => members.value.filter((m) => m.status === 'active').length)
const pendingCount = computed(() => members.value.filter((m) => m.status === 'pending').length)

const ROLE_TEXT: Record<BookRole, string> = {
  owner: '所有者',
  editor: '可编辑',
  viewer: '只读'
}

const ROLE_DESC: Record<BookRole, string> = {
  owner: '可改名、删除账簿、管理成员，并编辑账目。',
  editor: '可编辑账目模板、月度记录与备注，也可导出数据。',
  viewer: '可查看账簿与统计，不能修改任何数据。'
}

const roleText = (role?: string) => ROLE_TEXT[(role as BookRole) || 'viewer'] || '只读'

const fetchMembers = async () => {
  loading.value = true
  try {
    members.value = (await listBookMembers({ bookId })) || []
  } catch {
    // 拦截器已处理
  } finally {
    loading.value = false
  }
}

onMounted(fetchMembers)

// ---- 邀请 ----
const showInvite = ref(false)
const inviteEmail = ref('')
const inviteRole = ref<'viewer' | 'editor'>('viewer')
const inviting = ref(false)

const openInvite = () => {
  inviteEmail.value = ''
  inviteRole.value = 'viewer'
  showInvite.value = true
}

const submitInvite = async () => {
  const email = inviteEmail.value.trim()
  if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) {
    Snackbar.warning('请输入正确的邮箱地址')
    return
  }
  inviting.value = true
  try {
    await inviteBookMember({ bookId, email, role: inviteRole.value })
    Snackbar.success('邀请已发送')
    showInvite.value = false
    fetchMembers()
  } catch {
    // 拦截器已处理
  } finally {
    inviting.value = false
  }
}

// ---- 成员操作（仅 owner） ----
const activeMember = ref<BookMember | null>(null)
const showActions = ref(false)
const actionList = computed(() => {
  const m = activeMember.value
  if (!m) return []
  const items: any[] = []
  if (m.role !== 'owner') {
    if (m.role === 'viewer') {
      items.push({ name: '设为可编辑', key: 'editor' })
    } else {
      items.push({ name: '设为只读', key: 'viewer' })
    }
    items.push(
      m.status === 'pending'
        ? { name: '取消邀请', key: 'remove', color: 'var(--semantic-danger)' }
        : { name: '移出账簿', key: 'remove', color: 'var(--semantic-danger)' }
    )
  }
  return items
})

const openMemberActions = (m: BookMember) => {
  if (!isOwner.value || m.isSelf) return
  activeMember.value = m
  showActions.value = true
}

const onActionSelect = async (action: any) => {
  showActions.value = false
  const m = activeMember.value
  if (!m) return
  if (action.key === 'remove') {
    try {
      await removeBookMember({ bookId, userId: m.userId })
      Snackbar.success(m.status === 'pending' ? '已取消邀请' : '已移出账簿')
      fetchMembers()
    } catch {
      // 拦截器已处理
    }
    return
  }
  await changeRole(m, action.key as 'editor' | 'viewer')
}

const changeRole = async (m: BookMember, role: 'editor' | 'viewer') => {
  try {
    await updateBookMemberRole({ bookId, userId: m.userId, role })
    Snackbar.success(`已设为${ROLE_TEXT[role]}`)
    fetchMembers()
  } catch {
    // 拦截器已处理
  }
}

// ---- 退出共享 ----
const showLeave = ref(false)
const leaving = ref(false)

const confirmLeave = async () => {
  leaving.value = true
  try {
    await leaveBook({ bookId })
    Snackbar.success('已退出该账簿')
    showLeave.value = false
    router.replace({ name: 'BookPage' })
  } catch {
    // 拦截器已处理
  } finally {
    leaving.value = false
  }
}
</script>

<template>
  <div class="members-page">
    <PageHeader title="成员管理" :subtitle="bookName" show-back />

    <div class="page-body">
      <div class="role-banner">
        <div class="role-icon">
          <AppIcon name="users" :size="20" />
        </div>
        <div class="role-copy">
          <div class="role-title">
            你是{{ myRole === 'owner' ? '所有者' : roleText(myRole) + '成员' }}
          </div>
          <div class="role-desc">{{ ROLE_DESC[myRole] }}</div>
        </div>
      </div>

      <StateView
        v-if="loading && members.length === 0"
        state="loading"
        empty-text="加载成员中"
      />

      <template v-else>
        <div class="section-header">
          <span class="section-title">成员</span>
          <span class="section-count">{{ activeCount }} 人{{ pendingCount ? ` · ${pendingCount} 个邀请待接受` : '' }}</span>
        </div>

        <div class="member-list">
          <button
            v-for="m in members"
            :key="m.userId"
            type="button"
            class="member-row"
            :class="{ clickable: isOwner && !m.isSelf }"
            @click="openMemberActions(m)"
          >
            <div class="avatar">{{ (m.nickname || m.email || '?').slice(0, 1).toUpperCase() }}</div>
            <div class="member-main">
              <div class="member-name">
                {{ m.nickname || m.email }}
                <span v-if="m.isSelf" class="self-tag">我</span>
              </div>
              <div class="member-email">{{ m.email }}</div>
            </div>
            <div class="member-side">
              <span class="role-tag" :class="`role-${m.role}`">{{ roleText(m.role) }}</span>
              <span v-if="m.status === 'pending'" class="pending-tag">待接受</span>
            </div>
          </button>
        </div>

        <p v-if="isOwner" class="list-hint">点击成员可调整角色或移除；所有者不可被移除。</p>
        <p v-else class="list-hint">如需调整权限，请联系账簿所有者。</p>

        <button
          v-if="!isOwner"
          type="button"
          class="leave-btn"
          @click="showLeave = true"
        >
          <AppIcon name="log-out" :size="16" />
          退出共享
        </button>
      </template>
    </div>

    <!-- 邀请入口 -->
    <div v-if="isOwner" class="bottom-action">
      <button type="button" class="invite-btn" @click="openInvite">
        <AppIcon name="user-plus" :size="18" :stroke-width="2.2" />
        邀请成员
      </button>
    </div>

    <!-- 邀请弹窗 -->
    <var-dialog
      v-model:show="showInvite"
      title="邀请成员"
      confirm-button-text="发送邀请"
      cancel-button-text="取消"
      confirm-button-text-color="#fff"
      confirm-button-color="var(--brand)"
      :confirm-button-loading="inviting"
      @confirm="submitInvite"
    >
      <div class="invite-form">
        <var-input
          v-model="inviteEmail"
          placeholder="对方注册邮箱"
          :maxlength="60"
          clearable
        />
        <div class="role-options">
          <button
            type="button"
            class="role-option"
            :class="{ active: inviteRole === 'viewer' }"
            @click="inviteRole = 'viewer'"
          >
            <span class="role-option-title">只读</span>
            <span class="role-option-desc">查看账簿与统计</span>
          </button>
          <button
            type="button"
            class="role-option"
            :class="{ active: inviteRole === 'editor' }"
            @click="inviteRole = 'editor'"
          >
            <span class="role-option-title">可编辑</span>
            <span class="role-option-desc">编辑记录与导出</span>
          </button>
        </div>
        <p class="invite-tip">对方需先注册月衡，邀请 7 天内有效。</p>
      </div>
    </var-dialog>

    <!-- 成员操作 -->
    <var-action-sheet
      v-model:show="showActions"
      :actions="actionList"
      @select="onActionSelect"
    />

    <!-- 退出确认 -->
    <var-dialog
      v-model:show="showLeave"
      title="退出共享"
      confirm-button-text="退出"
      cancel-button-text="取消"
      confirm-button-text-color="#fff"
      confirm-button-color="var(--semantic-danger)"
      :confirm-button-loading="leaving"
      @confirm="confirmLeave"
    >
      退出后将无法查看「{{ bookName }}」的数据，确定继续吗？
    </var-dialog>
  </div>
</template>

<style scoped>
.members-page {
  min-height: 100vh;
  background: var(--bg-canvas);
  padding-bottom: calc(96px + env(safe-area-inset-bottom, 0px));
}

.page-body {
  padding: var(--space-3) var(--page-padding) 0;
}

.role-banner {
  display: flex;
  gap: var(--space-3);
  align-items: flex-start;
  padding: var(--space-4);
  border-radius: var(--radius-lg);
  background: var(--bg-surface);
  border: 1px solid var(--border-subtle);
  margin-bottom: var(--space-5);
}
.role-icon {
  width: 38px;
  height: 38px;
  border-radius: 12px;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--brand);
  background: var(--brand-soft, rgba(255, 101, 0, 0.1));
}
.role-title {
  font-size: var(--text-base);
  font-weight: 600;
  color: var(--text-primary);
  margin-bottom: 4px;
}
.role-desc {
  font-size: var(--text-sm);
  color: var(--text-secondary);
  line-height: 1.5;
}

.section-header {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  padding: 0 var(--space-1) var(--space-2);
}
.section-title {
  font-size: var(--text-sm);
  font-weight: 600;
  color: var(--text-secondary);
  letter-spacing: 0.01em;
}
.section-count {
  font-size: var(--text-xs);
  color: var(--text-tertiary);
}

.member-list {
  border-radius: var(--radius-lg);
  overflow: hidden;
  background: var(--bg-surface);
  border: 1px solid var(--border-subtle);
}
.member-row {
  width: 100%;
  display: flex;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-3) var(--space-4);
  background: transparent;
  border: none;
  border-bottom: 1px solid var(--border-subtle);
  text-align: left;
  cursor: default;
  color: inherit;
}
.member-row:last-child {
  border-bottom: none;
}
.member-row.clickable {
  cursor: pointer;
}
.member-row.clickable:active {
  background: var(--bg-surface-2);
}

.avatar {
  width: 40px;
  height: 40px;
  flex-shrink: 0;
  border-radius: 50%;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: var(--text-base);
  font-weight: 600;
  color: var(--brand);
  background: var(--brand-soft, rgba(255, 101, 0, 0.1));
}

.member-main {
  flex: 1;
  min-width: 0;
}
.member-name {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: var(--text-base);
  color: var(--text-primary);
  font-weight: 500;
}
.self-tag {
  font-size: 10px;
  font-weight: 500;
  color: var(--brand);
  background: var(--brand-soft, rgba(255, 101, 0, 0.12));
  padding: 1px 6px;
  border-radius: 999px;
}
.member-email {
  font-size: var(--text-xs);
  color: var(--text-tertiary);
  margin-top: 2px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.member-side {
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 4px;
}
.role-tag {
  font-size: var(--text-xs);
  padding: 2px 8px;
  border-radius: 999px;
  white-space: nowrap;
}
.role-owner {
  color: var(--brand);
  background: var(--brand-soft, rgba(255, 101, 0, 0.12));
}
.role-editor {
  color: var(--semantic-up);
  background: color-mix(in srgb, var(--semantic-up) 12%, transparent);
}
.role-viewer {
  color: var(--text-secondary);
  background: var(--bg-surface-2);
}
.pending-tag {
  font-size: 10px;
  color: var(--semantic-warning, #ff9500);
}

.list-hint {
  margin: var(--space-3) var(--space-1) 0;
  font-size: var(--text-xs);
  color: var(--text-tertiary);
  line-height: 1.5;
}

.leave-btn {
  width: 100%;
  margin-top: var(--space-6);
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: var(--space-3);
  border-radius: var(--radius-md);
  border: 1px solid var(--border-subtle);
  background: var(--bg-surface);
  color: var(--semantic-danger);
  font-size: var(--text-base);
  cursor: pointer;
}
.leave-btn:active {
  background: var(--bg-surface-2);
}

.bottom-action {
  position: fixed;
  left: 0;
  right: 0;
  bottom: 0;
  padding: var(--space-3) var(--page-padding);
  padding-bottom: calc(16px + env(safe-area-inset-bottom, 0px));
  background: var(--bg-canvas);
  border-top: 1px solid var(--border-subtle);
  z-index: 5;
}
.invite-btn {
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: var(--space-3);
  border: none;
  border-radius: var(--radius-md);
  background: var(--brand);
  color: #fff;
  font-size: var(--text-base);
  font-weight: 500;
  cursor: pointer;
  box-shadow: 0 4px 14px rgba(255, 101, 0, 0.25);
}
.invite-btn:active {
  transform: scale(0.99);
}

.invite-form {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}
.role-options {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: var(--space-2);
}
.role-option {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: var(--space-3);
  border-radius: var(--radius-md);
  border: 1.5px solid var(--border-subtle);
  background: var(--bg-surface);
  text-align: left;
  cursor: pointer;
  color: inherit;
}
.role-option.active {
  border-color: var(--brand);
  background: var(--brand-soft, rgba(255, 101, 0, 0.08));
}
.role-option-title {
  font-size: var(--text-base);
  font-weight: 600;
  color: var(--text-primary);
}
.role-option-desc {
  font-size: var(--text-xs);
  color: var(--text-tertiary);
}
.invite-tip {
  margin: 0;
  font-size: var(--text-xs);
  color: var(--text-tertiary);
}
</style>
