<script setup lang="ts">
import { computed } from 'vue'
import { useThemeStore } from '@/stores/theme'
// 1x 浅色：webp（原 login_bg.png 509 KB，视觉等价后 23 KB）。
// 两张 1x 都统一成 webp，避免同一张图 PNG/WebP 各打一份进产物。
import loginBg from '@/assets/login_bg.webp'
import loginBg2x from '@/assets/login_bg@2x.webp'
import loginBgDark from '@/assets/login_bg_dark.webp'
import loginBgDark2x from '@/assets/login_bg_dark@2x.webp'
import appIcon from '@/../public/app-icon.svg'

/* 原图是白底渲染稿：浅色下直接当水印没问题，深色下白底会糊成一块灰雾。
   深色改用预先抠好的 alpha 版本（白底转透明，只留橙色书体与投影），
   所以能开到大不透明度，一眼就能看见，又不会露出方形底色。 */
const themeStore = useThemeStore()
const isDark = computed(() => themeStore.resolved === 'dark')
const bgSrc = computed(() => (isDark.value ? loginBgDark : loginBg))
const bgSrcset = computed(() => `${isDark.value ? loginBgDark2x : loginBg2x} 2x`)

</script>

<template>
  <div class="auth-page">
    <div class="bg-layer">
      <div class="bg-glow bg-glow--top"></div>
      <div class="bg-glow bg-glow--bottom"></div>
      <div class="bg-icon-wrapper">
        <img :src="bgSrc" :srcset="bgSrcset" alt="月衡" class="bg-icon" />
      </div>
      <!-- 顶部渐隐：书稿顶部纹理不压在品牌字上 -->
      <div class="bg-scrim"></div>
    </div>


    <div class="auth-container">
      <div class="brand">
        <div class="brand-title">
          <img :src="appIcon" alt="月衡 Logo" class="brand-logo" />
          <h1 class="brand-name">月衡</h1>
        </div>
        <p class="brand-en">Mrecord</p>
        <p class="brand-slogan">逐月记账，衡知资产</p>
      </div>

      <slot />
    </div>
  </div>
</template>

<style scoped>
.auth-page {
  position: relative;
  min-height: 100vh;
  min-height: 100dvh;
  background: var(--bg-canvas);
  /* D8：overflow-y:auto 允许小屏内容超高时滚动；安全区 padding 防刘海/圆角裁切 */
  overflow-y: auto;
  display: flex;
  align-items: center;
  justify-content: center;
  padding-top: env(safe-area-inset-top, 0px);
  padding-bottom: env(safe-area-inset-bottom, 0px);
}

.bg-layer {
  position: absolute;
  inset: 0;
  z-index: 0;
  pointer-events: none;
}

.bg-glow {
  position: absolute;
  border-radius: 50%;
  filter: blur(80px);
  opacity: 0.35;
}

.bg-glow--top {
  width: 340px;
  height: 340px;
  top: -80px;
  right: -60px;
  background: radial-gradient(circle, var(--brand-accent) 0%, rgba(255, 179, 128, 0.55) 50%, transparent 70%);
}

.bg-glow--bottom {
  width: 280px;
  height: 280px;
  bottom: -40px;
  left: -40px;
  background: radial-gradient(circle, rgba(255, 171, 118, 0.9) 0%, rgba(255, 212, 184, 0.5) 50%, transparent 70%);
}

.bg-icon-wrapper {
  position: absolute;
  top: 50%;
  left: 50%;
  transform: translate(-50%, -50%);
  /* 与 login_bg.png 同比例（761×584），保证遮罩椭圆正好贴合图片四边 */
  width: 680px;
  aspect-ratio: 761 / 584;
  opacity: 0.22;
  /* 浅色画布上，白底图用 multiply 混合：白色区域与画布色相乘后“消失”，
     书本的橙色/灰色才真正显出来；配 low opacity 当水印 */
  mix-blend-mode: multiply;
  /* 图片自带不透明浅色底，直接铺在深色画布上会露出一个灰方块（硬边）；
     径向遮罩把四周羽化掉，只保留中间的书本形体 */
  -webkit-mask-image: radial-gradient(closest-side, #000 60%, rgba(0, 0, 0, 0.92) 80%, transparent 100%);
  mask-image: radial-gradient(closest-side, #000 60%, rgba(0, 0, 0, 0.92) 80%, transparent 100%);
  transition: opacity 0.3s ease;
}

html[data-theme='dark'] .bg-icon-wrapper {
  /* login_bg_dark.webp 已抠掉白底并统一成品牌橙双色调（原渲染稿的青绿描边
     在深色高不透明度下会发绿，直接在图层面处理掉），这里只需给足不透明度 */
  opacity: 0.62;
  -webkit-mask-image: radial-gradient(closest-side, #000 78%, rgba(0, 0, 0, 0.85) 92%, transparent 100%);
  mask-image: radial-gradient(closest-side, #000 78%, rgba(0, 0, 0, 0.85) 92%, transparent 100%);
}

.bg-icon {
  width: 100%;
  height: 100%;
  object-fit: contain;
}

/* 顶部渐隐到画布色，避免书本纹理压在“月衡 / 逐月记账”上影响可读性 */
.bg-scrim {
  position: absolute;
  inset: 0;
  background: linear-gradient(to bottom, var(--bg-canvas) 2%, transparent 46%);
}

.auth-container {
  position: relative;
  z-index: 1;
  width: 100%;
  max-width: 380px;
  padding: 0 28px;
  display: flex;
  flex-direction: column;
  align-items: center;
  animation: fadeSlideUp 0.6s cubic-bezier(0.16, 1, 0.3, 1) both;
}

.brand {
  text-align: center;
  margin-bottom: 36px;
}

.brand-title {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 10px;
  margin-bottom: 2px;
}

.brand-logo {
  width: 42px;
  height: 42px;
  border-radius: var(--radius-md);
  box-shadow: 0 6px 16px rgba(249, 114, 22, 0.18);
  flex-shrink: 0;
}

.brand-name {
  font-size: 42px;
  font-weight: 800;
  letter-spacing: 6px;
  color: var(--brand);
  text-shadow: 0 2px 20px rgba(255, 101, 0, 0.18);
  margin-bottom: 2px;
  line-height: 1.2;
}

.brand-en {
  font-size: 15px;
  font-weight: 600;
  letter-spacing: 4px;
  color: var(--brand-accent);
  text-transform: uppercase;
  margin-bottom: 12px;
}

.brand-slogan {
  font-size: 13px;
  letter-spacing: 3px;
  color: var(--text-tertiary);
  font-weight: 400;
}

@keyframes fadeSlideUp {
  from {
    opacity: 0;
    transform: translateY(30px);
  }
  to {
    opacity: 1;
    transform: translateY(0);
  }
}
</style>

<style>
/* Shared auth styles (unscoped so child components can use them) */

.auth-card {
  width: 100%;
  background: var(--bg-surface-translucent);
  backdrop-filter: blur(24px) saturate(1.6);
  -webkit-backdrop-filter: blur(24px) saturate(1.6);
  border-radius: var(--radius-xl);
  border: 1px solid rgba(255, 160, 80, 0.15);
  padding: 32px 24px 28px;
  box-shadow:
    0 8px 32px rgba(255, 101, 0, 0.06),
    0 2px 8px rgba(0, 0, 0, 0.03),
    inset 0 1px 0 rgba(255, 255, 255, 0.8);
  animation: authCardAppear 0.7s cubic-bezier(0.16, 1, 0.3, 1) 0.15s both;
}

.auth-input-group {
  margin-bottom: 16px;
}

.auth-input-wrapper {
  position: relative;
  display: flex;
  align-items: center;
  background: var(--bg-surface-2);
  border: 1.5px solid var(--separator);
  border-radius: var(--radius-md);
  padding: 0 14px;
  height: 52px;
  transition: all 0.3s cubic-bezier(0.4, 0, 0.2, 1);
  box-shadow: 0 1px 4px rgba(255, 140, 66, 0.04);
}

.auth-input-wrapper:focus-within {
  border-color: var(--brand-accent);
  background: var(--bg-surface);
  box-shadow:
    0 0 0 3px rgba(255, 140, 66, 0.1),
    0 2px 8px rgba(255, 101, 0, 0.08);
}

.auth-input-icon {
  width: 20px;
  height: 20px;
  flex-shrink: 0;
  color: var(--brand-accent);
  margin-right: 12px;
  opacity: 0.7;
  transition: opacity 0.3s;
}

.auth-input-wrapper:focus-within .auth-input-icon {
  opacity: 1;
  color: var(--brand);
}

.auth-input {
  flex: 1;
  height: 100%;
  font-size: 15px;
  color: var(--text-primary);
  background: transparent;
  border: none;
  outline: none;
  letter-spacing: 0.5px;
}

.auth-input::placeholder {
  color: var(--text-quaternary);
  font-weight: 400;
}

/* 自动填充（Safari/Chrome）：浏览器会用白底或亮黄底覆盖输入框，
   深色模式下尤其刺眼；用 inset 阴影重绘底色并锁定文字色 */
.auth-input:-webkit-autofill,
.auth-input:-webkit-autofill:hover,
.auth-input:-webkit-autofill:focus,
.auth-input:-webkit-autofill:active {
  -webkit-text-fill-color: var(--text-primary);
  -webkit-box-shadow: 0 0 0 100px var(--bg-surface-2) inset;
  caret-color: var(--text-primary);
  transition: background-color 9999s ease-out 0s;
}

/* Safari 会在邮箱框右侧叠一枚「自动填充」按钮，给文字留出余量避免压字 */
.auth-input--email {
  padding-right: 30px;
}

.auth-eye-btn {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 36px;
  height: 36px;
  border-radius: var(--radius-sm);
  color: var(--text-tertiary);
  cursor: pointer;
  transition: color 0.2s;
  background: none;
  border: none;
  padding: 0;
  flex-shrink: 0;
}

.auth-eye-btn:active {
  color: var(--brand);
}

.auth-submit-btn {
  width: 100%;
  height: 52px;
  margin-top: 8px;
  border: none;
  border-radius: var(--radius-lg);
  font-size: var(--text-title-3);
  font-weight: 700;
  letter-spacing: 4px;
  color: #fff;
  cursor: pointer;
  background: linear-gradient(135deg, var(--brand-accent) 0%, var(--brand) 50%, var(--brand-deep) 100%);
  box-shadow:
    0 6px 20px rgba(255, 101, 0, 0.3),
    0 2px 6px rgba(255, 101, 0, 0.15),
    inset 0 1px 0 rgba(255, 255, 255, 0.2);
  transition: all 0.3s cubic-bezier(0.4, 0, 0.2, 1);
  position: relative;
  overflow: hidden;
}

.auth-submit-btn::before {
  content: '';
  position: absolute;
  inset: 0;
  border-radius: 16px;
  background: linear-gradient(135deg, rgba(255,255,255,0.18) 0%, transparent 60%);
  pointer-events: none;
}

.auth-submit-btn:active:not(:disabled) {
  transform: scale(0.97);
  box-shadow:
    0 3px 12px rgba(255, 101, 0, 0.25),
    0 1px 3px rgba(255, 101, 0, 0.12);
}

.auth-submit-btn--loading {
  opacity: 0.8;
  cursor: not-allowed;
}

.auth-btn-loading {
  display: flex;
  align-items: center;
  justify-content: center;
}

.auth-spinner {
  animation: authSpin 0.8s linear infinite;
}

@keyframes authSpin {
  to { transform: rotate(360deg); }
}

.auth-links {
  display: flex;
  align-items: center;
  justify-content: center;
  margin-top: 22px;
  gap: 4px;
}

.auth-link {
  font-size: 13px;
  color: var(--brand-accent);
  cursor: pointer;
  padding: 4px 2px;
  letter-spacing: 0.5px;
  transition: color 0.2s;
  text-decoration: none;
  font-weight: 500;
}

.auth-link:active {
  color: var(--brand-deep);
}

.auth-link-divider {
  width: 1px;
  height: 12px;
  background: var(--separator);
  margin: 0 12px;
  opacity: 0.6;
}

.auth-link-hint {
  font-size: 13px;
  color: var(--text-tertiary);
}

/* Success card styles */
.auth-success-card {
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
  padding: 36px 24px 28px;
}

.auth-success-icon {
  margin-bottom: 16px;
}

.auth-success-title {
  font-size: 20px;
  font-weight: 700;
  color: var(--text-primary);
  margin-bottom: 12px;
}

.auth-success-desc {
  font-size: 14px;
  color: var(--text-secondary);
  line-height: 1.6;
  margin-bottom: 8px;
}

.auth-success-desc strong {
  color: var(--brand);
  font-weight: var(--weight-semibold);
}

.auth-success-hint {
  font-size: 12px;
  color: var(--text-tertiary);
  margin-bottom: 24px;
}

/* Status card (shared by success + error) */
.auth-status-card {
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
  padding: 36px 24px 28px;
}

.auth-status-icon {
  margin-bottom: 16px;
}

.auth-status-title {
  font-size: 20px;
  font-weight: 700;
  color: var(--text-primary);
  margin-bottom: 12px;
}

.auth-status-desc {
  font-size: 14px;
  color: var(--text-secondary);
  line-height: 1.6;
  margin-bottom: 24px;
}

/* Secondary button (outlined) */
.auth-secondary-btn {
  width: 100%;
  height: 48px;
  margin-top: 12px;
  border: 1.5px solid var(--separator);
  border-radius: var(--radius-lg);
  font-size: var(--text-body);
  font-weight: 600;
  letter-spacing: 2px;
  color: var(--brand-accent);
  cursor: pointer;
  background: transparent;
  transition: all 0.3s cubic-bezier(0.4, 0, 0.2, 1);
}

.auth-secondary-btn:active {
  background: var(--brand-soft);
  border-color: var(--brand-accent);
}

/* Card title/desc (for form cards with headers) */
.auth-card-title {
  font-size: 18px;
  font-weight: 700;
  color: var(--text-primary);
  margin-bottom: 8px;
}

.auth-card-desc {
  font-size: 13px;
  color: var(--text-tertiary);
  line-height: 1.5;
  margin-bottom: 24px;
}

/* Auth loading spinner (for status cards) */
.auth-loading-spinner {
  animation: authSpin 1s linear infinite;
}

/* Card transition */
.auth-fade-enter-active,
.auth-fade-leave-active {
  transition: all 0.4s cubic-bezier(0.16, 1, 0.3, 1);
}

.auth-fade-enter-from {
  opacity: 0;
  transform: translateY(16px) scale(0.97);
}

.auth-fade-leave-to {
  opacity: 0;
  transform: translateY(-12px) scale(0.97);
}

@keyframes authCardAppear {
  from {
    opacity: 0;
    transform: translateY(20px) scale(0.97);
  }
  to {
    opacity: 1;
    transform: translateY(0) scale(1);
  }
}
</style>
