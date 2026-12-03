import { ref } from 'vue'
import { defineStore } from 'pinia'

/**
 * 金额隐私开关（隐藏金额）。
 *
 * 默认隐藏：每次进入应用（刷新 / 重新打开）都从「隐藏」开始，避免上一次的
 * 「显示」被记住后，下次打开时金额直接暴露给旁人。
 *
 * 因此这里**有意不写 localStorage**：一旦持久化，「默认隐藏」在下次启动时
 * 就会失效（这是与主题模式等偏好不一样的地方）。
 *
 * 注意：`hidden` 只是用户开关，**是否真正遮蔽金额还要看路由**——只有一级页面
 * （首页 / 统计 / 账簿）声明了 `meta.maskAmounts`，二级页面进入后始终展示真实金额。
 * 组件不要直接用 `hidden` 判断，统一走 `useMoneyMasking` / `useMoneyDisplay` / MoneyText。
 */
export const usePrivacyStore = defineStore('privacy', () => {
    /** 是否隐藏金额；true 为默认状态 */
    const hidden = ref(true)

    function toggle() {
        hidden.value = !hidden.value
    }

    function hide() {
        hidden.value = true
    }

    function reveal() {
        hidden.value = false
    }

    return { hidden, toggle, hide, reveal }
})
