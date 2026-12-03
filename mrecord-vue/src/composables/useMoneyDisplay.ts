import { usePrivacyStore } from '@/stores/privacy'
import { useMoneyMasking } from '@/composables/useMoneyMasking'
import { formatMoney, MASKED_AMOUNT } from '@/utils/format'

/**
 * 金额展示的统一出口。
 *
 * 隐私模式下返回掩码，其余情况与 `formatMoney` 一致。是否遮蔽由
 * `useMoneyMasking` 按路由判断：只有一级页面（首页 / 统计 / 账簿）生效。
 * 页面里不要再直接拼 `'¥' + formatMoney(...)`，否则新增页面很容易漏掉
 * 隐藏逻辑——金额只在工具函数和 MoneyText 两处被格式化。
 */
export function useMoneyDisplay() {
    const privacy = usePrivacyStore()
    const masked = useMoneyMasking()

    /** 纯金额文本（不带货币符号），如 `1,234.00` / `••••` */
    const displayMoney = (val?: number | null, decimals = 2): string =>
        masked.value ? MASKED_AMOUNT : formatMoney(val, decimals)

    /** 带货币符号的金额文本，如 `¥1,234.00` / `¥ ••••` */
    const displayMoneyWithSymbol = (val?: number | null, decimals = 2): string =>
        masked.value ? `¥ ${MASKED_AMOUNT}` : `¥${formatMoney(val, decimals)}`

    return { privacy, masked, displayMoney, displayMoneyWithSymbol }
}
