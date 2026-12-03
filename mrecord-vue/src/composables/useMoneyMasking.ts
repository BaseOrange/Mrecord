import { computed } from 'vue'
import { useRoute } from 'vue-router'
import { usePrivacyStore } from '@/stores/privacy'

/**
 * 当前页面是否要遮蔽金额。
 *
 * 产品口径（2026-12）：金额隐藏只作用于**一级页面**（首页 / 统计 / 账簿），
 * 目的是防止误触时被旁人看到；进入二级页面（账簿记录、记账、账簿统计等）后
 * 用户已主动点入，金额按正常展示，不再跟随隐藏开关。
 *
 * 因此是否遮蔽由路由 `meta.maskAmounts` 显式声明，而不是全局 `hidden` 一把梭，
 * 避免新增二级页面时被意外遮蔽，也避免二级页面还要各自去关开关。
 */
export function useMoneyMasking() {
    const privacy = usePrivacyStore()
    const route = useRoute()

    return computed(() => privacy.hidden && route.meta.maskAmounts === true)
}
