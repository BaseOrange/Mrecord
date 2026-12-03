import axios, {
    AxiosError, type AxiosInstance, type AxiosRequestConfig, type AxiosResponse,
    type InternalAxiosRequestConfig
} from 'axios'
import {Snackbar} from '@varlet/ui'
import {useUserStore} from '@/stores/user'
import {pushErrorLog} from '@/utils/errorLog'

// 创建 axios 实例
const request: AxiosInstance = axios.create({
    baseURL: import.meta.env.VITE_API_BASE_URL || '/api/v2',
    timeout: 30000,
    headers: {
        'Content-Type': 'application/json',
    },
})

// 飞牛统一网关模式：Authorization 头会被网关当作飞牛会话 token 拦截校验
// （飞牛官方应用在网关下都不发 Authorization，只靠网关注入的会话 Cookie）。
// 由构建期 base 路径识别（/app/... 前缀），此时改用应用自己的 token 头携带 JWT——
// Rust 后端的 user_context 提取器已兼容该头，Docker/独立部署的 Java 后端不受影响。
const GATEWAY_MODE = import.meta.env.BASE_URL.startsWith('/app/')

// 请求拦截器
request.interceptors.request.use(
    (config: InternalAxiosRequestConfig) => {
        const userStore = useUserStore()
        if (userStore.token && config.headers) {
            if (GATEWAY_MODE) {
                config.headers.token = userStore.token
            } else {
                config.headers.Authorization = `Bearer ${userStore.token}`
            }
        }
        return config
    },
    (error: AxiosError) => {
        return Promise.reject(error)
    }
)

// 后端统一响应格式
interface Result<T = unknown> {
    code: string
    message: string
    data: T
}

// 业务成功码
const SUCCESS_CODE = '00000'

// 登录态失效的业务码：
// - '401'：历史约定，Java 拦截器也会直接返回 HTTP 401
// - '11003'：Java/Rust 统一响应体里的 LOGIN_EXPIR（HTTP 200 + 该业务码）
// 只认明确码，不做 message 关键词匹配，避免误踢正常业务提示（B10）。
const AUTH_EXPIRED_CODES = new Set(['401', '11003'])

// 并发请求同时失效时，只提示、只跳转一次
let authExpiredHandling = false

/** 是否已经在登录页（网关模式下路径带 BASE_URL 前缀，末尾可能带斜杠） */
function isOnLoginPage(): boolean {
    const normalize = (path: string) => path.replace(/\/+$/, '')
    return normalize(window.location.pathname) === normalize(`${import.meta.env.BASE_URL}login`)
}

/**
 * 登录态失效统一处理：清理本地登录信息、提示一次并回到登录页。
 *
 * 后端可能以 HTTP 401（Java 拦截器）或业务码 11003（统一响应体）告知过期，
 * 两条路径都必须走到这里，否则用户只会看到「登录过期」提示却停留在原页面。
 */
function handleAuthExpired(message?: string) {
    if (authExpiredHandling) return
    authExpiredHandling = true
    useUserStore().logout()
    Snackbar.error(message || '登录已过期，请重新登录')
    if (!isOnLoginPage()) {
        // 网关模式下路由挂在 BASE_URL 前缀下，跳转要带上前缀
        window.location.href = `${import.meta.env.BASE_URL}login`
    }
}

// 携带业务错误码的错误类型（供调用方按 code 分支处理，如登录页识别注销冷静期）
export interface BusinessError extends Error {
    code?: string
}

// 响应拦截器
request.interceptors.response.use(
    (response: AxiosResponse<Result>) => {
        // 文件下载：后端直接返回二进制流，不套统一响应体。
        // 业务失败时仍是 JSON，由调用方检查 Blob 的 MIME 类型。
        if (response.config.responseType === 'blob') {
            return response.data as any
        }
        const res = response.data
        // 业务失败：弹出错误提示并 reject
        if (res.code !== SUCCESS_CODE) {
            // B10：只认明确的登录失效码，不再用 message 关键词匹配——
            // 含「登录」「token」字样的业务提示（如「请登录」「token 无效」）会把用户误踢下线
            if (AUTH_EXPIRED_CODES.has(res.code)) {
                const message = res.message || '登录已过期，请重新登录'
                handleAuthExpired(message)
                return Promise.reject(new Error(message))
            }
            const error = new Error(res.message || '请求失败') as BusinessError
            error.code = res.code
            // 记录业务失败接口（不含请求体与敏感参数），供诊断面板展示
            pushErrorLog({
                type: 'http',
                message: res.message || '请求失败',
                source: buildRequestUrl(response.config),
                detail: `业务码 ${res.code}`,
            })
            Snackbar.error(res.message || '请求失败')
            return Promise.reject(error)
        }
        // 业务成功：自动解包，直接返回 data
        return res.data as any
    },
    (error: AxiosError) => {
        const {response} = error

        // 登录态失效：HTTP 401（Java 拦截器 / 网关）与上面的业务码 11003 走同一套处理，
        // 确保清除登录态并跳回登录页，而不是只弹一条提示。
        if (response?.status === 401) {
            handleAuthExpired('登录已过期，请重新登录')
            pushErrorLog({
                type: 'http',
                message: '登录已过期，请重新登录',
                source: buildRequestUrl(error.config),
                detail: 'HTTP 401',
            })
            return Promise.reject(error)
        }

        let message = '网络错误，请稍后重试'

        if (response) {
            const status = response.status
            switch (status) {
                case 403:
                    message = '没有权限访问'
                    break
                case 404:
                    message = '请求的资源不存在'
                    break
                case 500:
                    message = '服务器内部错误'
                    break
                case 502:
                case 503:
                case 504:
                    message = '服务暂时不可用，请稍后重试'
                    break
                default:
                    message = `请求失败 (${status})`
            }
        } else if (error.message.includes('timeout')) {
            message = '请求超时，请稍后重试'
        } else if (error.message.includes('Network Error')) {
            message = '网络连接失败，请检查网络'
        }

        Snackbar.error(message)
        // 记录网络层失败接口（HTTP 状态码 / 超时 / 断网），供诊断面板展示
        pushErrorLog({
            type: 'http',
            message,
            source: buildRequestUrl(error.config),
            detail: response ? `HTTP ${response.status}` : error.message,
        })
        return Promise.reject(error)
    }
)

/** 拼接可读的请求标识（方法 + 完整 URL），供错误日志展示 */
function buildRequestUrl(config?: AxiosRequestConfig): string {
    if (!config) return 'unknown'
    const method = (config.method || 'get').toUpperCase()
    // baseURL + url 还原完整路径；内层 url 形如 /user/login
    const fullUrl = `${config.baseURL || ''}${config.url || ''}`
    return `${method} ${fullUrl}`
}

export default request

// 封装通用请求方法
export function get<T = unknown>(url: string, config?: AxiosRequestConfig): Promise<T> {
    return request.get(url, config) as Promise<T>
}

export function post<T = unknown>(url: string, data?: unknown, config?: AxiosRequestConfig): Promise<T> {
    return request.post(url, data, config) as Promise<T>
}

export function put<T = unknown>(url: string, data?: unknown, config?: AxiosRequestConfig): Promise<T> {
    return request.put(url, data, config) as Promise<T>
}

export function del<T = unknown>(url: string, config?: AxiosRequestConfig): Promise<T> {
    return request.delete(url, config) as Promise<T>
}
