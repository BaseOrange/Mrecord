<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { Snackbar } from '@varlet/ui'
import { acceptBookInvite, getBookInviteInfo } from '@/api/modules/bookMember'
import type { BookInviteInfo } from '@/api/modules/bookMember'
import PageHeader from '@/components/PageHeader.vue'
import AppIcon from '@/components/AppIcon.vue'

const route = useRoute()
const router = useRouter()
const token = (route.query.token as string) || ''

const loading = ref(true)
const accepting = ref(false)
const info = ref<BookInviteInfo | null>(null)
const errorText = ref('')

const ROLE_TEXT: Record<string, string> = { owner: '所有者', editor: '可编辑', viewer: '只读' }

const fetchInfo = async () => {
  if (!token) {
    errorText.value = '邀请链接不完整'
    loading.value = false
    return
  }
  try {
    info.value = await getBookInviteInfo(token)
    if (!info.value?.isInvitee) {
      errorText.value = '该邀请不是发给当前账号的，请确认登录账号'
    }
  } catch (e: any) {
    errorText.value = e?.message || '邀请不存在或已过期'
  } finally {
    loading.value = false
  }
}

onMounted(fetchInfo)

const accept = async () => {
  accepting.value = true
  try {
    const bookId = await acceptBookInvite(token)
    Snackbar.success('已加入账簿')
    router.replace({
      name: 'BookRecord',
      params: { bookId },
      query: { name: info.value?.bookName, role: info.value?.role }
    })
  } catch {
    // 拦截器已处理
  } finally {
    accepting.value = false
  }
}

const goBack = () => {
  if (window.history.length > 1) router.back()
  else router.replace({ name: 'Book' })
}
</script>

<template>
  <div class="invite-page">
    <PageHeader title="账簿邀请" show-back />

    <div class="page-body">
      <div v-if="loading" class="state-card">
        <div class="spinner" />
        <p class="state-text">正在读取邀请…</p>
      </div>

      <div v-else-if="errorText" class="state-card">
        <div class="state-icon error">
          <AppIcon name="triangle-alert" :size="26" />
        </div>
        <p class="state-title">无法打开邀请</p>
        <p class="state-text">{{ errorText }}</p>
        <button type="button" class="ghost-btn" @click="goBack">返回</button>
      </div>

      <template v-else-if="info">
        <div class="invite-card">
          <div class="brand-mark">月衡</div>
          <p class="eyebrow">账簿共享邀请</p>
          <h1 class="book-name">{{ info.bookName }}</h1>
          <p class="inviter">{{ info.ownerName }} 邀请你加入</p>

          <div class="role-pill">
            <AppIcon name="shield-check" :size="15" />
            {{ ROLE_TEXT[info.role] || '只读' }}成员
          </div>

          <p class="role-note">
            {{
              info.role === 'editor'
                ? '加入后可编辑账目模板、月度记录与备注，并导出数据。'
                : '加入后可查看账簿、统计与记录，不能修改数据。'
            }}
          </p>

          <button type="button" class="accept-btn" :disabled="accepting" @click="accept">
            {{ accepting ? '加入中…' : '接受邀请' }}
          </button>
          <button type="button" class="later-btn" @click="goBack">稍后再说</button>
        </div>

        <p class="foot-tip">接受后可在「账簿 → 成员管理」查看成员与权限。</p>
      </template>
    </div>
  </div>
</template>

<style scoped>
.invite-page {
  min-height: 100vh;
  background: var(--bg-canvas);
}

.page-body {
  padding: var(--space-6) var(--page-padding) var(--space-6);
}

.state-card,
.invite-card {
  max-width: 420px;
  margin: 0 auto;
  padding: var(--space-6) var(--space-5);
  border-radius: var(--radius-xl, 20px);
  background: var(--bg-surface);
  border: 1px solid var(--border-subtle);
  text-align: center;
}

.spinner {
  width: 26px;
  height: 26px;
  margin: 0 auto var(--space-3);
  border-radius: 50%;
  border: 2.5px solid var(--border-subtle);
  border-top-color: var(--brand);
  animation: spin 0.8s linear infinite;
}
@keyframes spin {
  to { transform: rotate(360deg); }
}
.state-icon {
  width: 52px;
  height: 52px;
  margin: 0 auto var(--space-3);
  border-radius: 50%;
  display: flex;
  align-items: center;
  justify-content: center;
}
.state-icon.error {
  color: var(--semantic-danger);
  background: color-mix(in srgb, var(--semantic-danger) 12%, transparent);
}
.state-title {
  font-size: var(--text-lg);
  font-weight: 600;
  color: var(--text-primary);
  margin: 0 0 6px;
}
.state-text {
  font-size: var(--text-sm);
  color: var(--text-secondary);
  line-height: 1.6;
  margin: 0;
}

.brand-mark {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 4px 12px;
  border-radius: 999px;
  background: var(--brand-soft, rgba(255, 101, 0, 0.1));
  color: var(--brand);
  font-size: var(--text-sm);
  font-weight: 600;
  letter-spacing: 0.08em;
  margin-bottom: var(--space-4);
}
.eyebrow {
  margin: 0 0 6px;
  font-size: var(--text-xs);
  letter-spacing: 0.16em;
  color: var(--text-tertiary);
  text-transform: uppercase;
}
.book-name {
  margin: 0 0 var(--space-2);
  font-size: 26px;
  line-height: 1.25;
  font-weight: 700;
  color: var(--text-primary);
  word-break: break-word;
}
.inviter {
  margin: 0 0 var(--space-4);
  font-size: var(--text-sm);
  color: var(--text-secondary);
}
.role-pill {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 5px 12px;
  border-radius: 999px;
  background: var(--bg-surface-2);
  color: var(--text-primary);
  font-size: var(--text-sm);
  font-weight: 500;
  margin-bottom: var(--space-3);
}
.role-note {
  margin: 0 auto var(--space-5);
  max-width: 300px;
  font-size: var(--text-sm);
  color: var(--text-tertiary);
  line-height: 1.6;
}

.accept-btn {
  width: 100%;
  padding: var(--space-3);
  border: none;
  border-radius: var(--radius-md);
  background: var(--brand);
  color: #fff;
  font-size: var(--text-base);
  font-weight: 600;
  cursor: pointer;
  box-shadow: 0 4px 14px rgba(255, 101, 0, 0.25);
}
.accept-btn:disabled {
  opacity: 0.6;
  cursor: default;
}
.later-btn,
.ghost-btn {
  width: 100%;
  margin-top: var(--space-2);
  padding: var(--space-3);
  border: none;
  background: transparent;
  color: var(--text-secondary);
  font-size: var(--text-sm);
  cursor: pointer;
}
.foot-tip {
  margin: var(--space-4) auto 0;
  max-width: 420px;
  text-align: center;
  font-size: var(--text-xs);
  color: var(--text-tertiary);
}
</style>
