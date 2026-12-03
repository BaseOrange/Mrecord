import { usePrivacyStore } from '@/stores/privacy'
import { formatMoney, MASKED_AMOUNT } from '@/utils/format'

/**
 * 金额展示的统一出口。
 *
 * 隐私模式（默认开启）下返回掩码，其余情况与 `formatMoney` 一致。
 * 页面里不要再直接拼 `'¥' + formatMoney(...)`，否则新增页面很容易漏掉
 * 隐藏逻辑——金额只在工具函数和 MoneyText 两处被格式化。
 */
export function useMoneyDisplay() {
    const privacy = usePrivacyStore()

    /** 纯金额文本（不带货币符号），如 `1,234.00` / `••••` */
    const displayMoney = (val?: number | null, decimals = 2): string =>
        privacy.hidden ? MASKED_AMOUNT : formatMoney(val, decimals)

    /** 带货币符号的金额文本，如 `¥1,234.00` / `¥ ••••` */
    const displayMoneyWithSymbol = (val?: number | null, decimals = 2): string =>
        privacy.hidden ? `¥ ${MASKED_AMOUNT}` : `¥${formatMoney(val, decimals)}`

    return { privacy, displayMoney, displayMoneyWithSymbol }
}
