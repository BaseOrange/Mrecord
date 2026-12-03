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
            // B10：只认 code === '401'，不再用 message 关键词匹配——
            // 含「登录」「token」字样的业务提示（如「请登录」「token 无效」）会把用户误踢下线
            if (res.code === '401') {
                useUserStore().logout()
                // 网关模式下路由挂在 BASE_URL 前缀下，跳转要带上前缀
                window.location.href = `${import.meta.env.BASE_URL}login`
                return Promise.reject(new Error(res.message || '登录已过期，请重新登录'))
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
        let message = '网络错误，请稍后重试'

        if (response) {
            const status = response.status
            switch (status) {
                case 401:
                    message = '登录已过期，请重新登录'
                    useUserStore().logout()
                    // 避免在登录页面重复跳转；网关模式下登录页带 BASE_URL 前缀
                    if (!window.location.pathname.endsWith('/login')) {
                        window.location.href = `${import.meta.env.BASE_URL}login`
                    }
                    break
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
