<script setup lang="ts">
import { computed } from 'vue'
import { usePrivacyStore } from '@/stores/privacy'
import AppIcon from './AppIcon.vue'

/**
 * 金额隐藏 / 显示切换按钮（眼睛图标）。
 *
 * 默认隐藏，点击后全局显示；图标沿用登录页的语义（eye = 点击可看，
 * eye-off = 点击隐藏）。不做 toast：金额显隐本身就是即时反馈，
 * 与登录页密码眼睛的交互保持一致，也避免提示条盖住顶栏。
 */
const privacy = usePrivacyStore()

const label = computed(() => (privacy.hidden ? '显示金额' : '隐藏金额'))
const icon = computed(() => (privacy.hidden ? 'eye' : 'eye-off'))

const onToggle = () => {
    privacy.toggle()
}
</script>

<template>
    <button
        type="button"
        class="money-visibility-toggle"
        :class="{ 'is-hidden': privacy.hidden }"
        :aria-label="label"
        :title="label"
        @click="onToggle"
    >
        <AppIcon :name="icon" :size="19" :stroke-width="1.9" />
    </button>
</template>

<style scoped>
.money-visibility-toggle {
    width: 32px;
    height: 32px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    border: none;
    border-radius: 50%;
    background: transparent;
    color: var(--text-primary);
    cursor: pointer;
    -webkit-tap-highlight-color: transparent;
    transition: background-color var(--duration-fast) var(--ease-out), color var(--duration-fast);
}

.money-visibility-toggle:active {
    background: var(--separator);
}

/* 隐藏态图标弱化，与页面里「被遮住」的金额形成呼应 */
.money-visibility-toggle.is-hidden {
    color: var(--text-secondary);
}
</style>
