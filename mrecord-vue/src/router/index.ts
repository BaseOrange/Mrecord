import {createRouter, createWebHistory} from 'vue-router'
import {useUserStore} from '@/stores/user'
import {checkInitialized} from '@/api'

// 无需登录即可访问的页面
const PUBLIC_PAGES = ['/login', '/register', '/forgot-password', '/reset-password', '/activate-account', '/init']

// 系统初始化状态缓存
let systemInitialized: boolean | null = null

export function markSystemInitialized() {
    systemInitialized = true
}

const router = createRouter({
    history: createWebHistory(import.meta.env.BASE_URL),
    routes: [
        {
            path: '/',
            component: () => import('@/views/Layout.vue'),
            redirect: '/home',
            // 金额隐藏只作用于一级页面（首页 / 统计 / 账簿）：用 meta.maskAmounts 显式声明，
            // 二级页面（账簿记录、记账、账簿统计等）不声明，进入后始终展示真实金额。
            children: [
                {
                    path: 'home',
                    name: 'Home',
                    component: () => import('@/views/HomePage.vue'),
                    meta: {title: '首页', maskAmounts: true}
                },
                {
                    path: 'stats',
                    name: 'Stats',
                    component: () => import('@/views/StatsPage.vue'),
                    meta: {title: '统计', maskAmounts: true}
                },
                {
                    path: 'book',
                    name: 'Book',
                    component: () => import('@/views/BookPage.vue'),
                    meta: {title: '账簿', maskAmounts: true}
                },
                {
                    path: 'export',
                    name: 'Export',
                    component: () => import('@/views/ExportPage.vue'),
                    meta: {title: '数据导出'}
                },
                {
                    path: 'import',
                    name: 'Import',
                    component: () => import('@/views/ImportPage.vue'),
                    meta: {title: '历史数据导入'}
                },
                {
                    path: 'profile',
                    name: 'Profile',
                    component: () => import('@/views/ProfilePage.vue'),
                    meta: {title: '我的'}
                },
                {
                    path: 'change-password',
                    name: 'ChangePassword',
                    component: () => import('@/views/ChangePassword.vue'),
                    meta: {title: '修改密码'}
                },
                {
                    path: 'profile-edit',
                    name: 'ProfileEdit',
                    component: () => import('@/views/ProfileEditPage.vue'),
                    meta: {title: '个人资料'}
                },
                {
                    path: 'notify-settings',
                    name: 'NotifySettings',
                    component: () => import('@/views/NotifySettingsPage.vue'),
                    meta: {title: '通知设置'}
                },
                {
                    path: 'admin',
                    name: 'Admin',
                    component: () => import('@/views/AdminPage.vue'),
                    meta: {title: '管理中心', requiresAdmin: true}
                },
                {
                    path: 'admin/users',
                    name: 'AdminUsers',
                    component: () => import('@/views/AdminUsersPage.vue'),
                    meta: {title: '用户管理', requiresAdmin: true}
                },
                {
                    path: 'admin/logs',
                    name: 'AdminLogs',
                    component: () => import('@/views/AdminLogsPage.vue'),
                    meta: {title: '操作日志', requiresAdmin: true}
                },
                {
                    path: 'admin/backup',
                    name: 'AdminBackup',
                    component: () => import('@/views/AdminBackupPage.vue'),
                    meta: {title: '数据备份', requiresAdmin: true}
                },
                {
                    path: 'admin/update',
                    name: 'AdminUpdate',
                    component: () => import('@/views/AdminUpdatePage.vue'),
                    meta: {title: '版本更新', requiresAdmin: true}
                },
                {
                    path: 'admin/config',
                    name: 'AdminConfig',
                    component: () => import('@/views/AdminConfigPage.vue'),
                    meta: {title: '系统配置', requiresAdmin: true}
                },
                {
                    path: 'admin/email-config',
                    name: 'AdminEmailConfig',
                    component: () => import('@/views/AdminEmailConfigPage.vue'),
                    meta: {title: '邮箱服务配置', requiresAdmin: true}
                },
                {
                    path: 'admin/site-config',
                    name: 'AdminSiteConfig',
                    component: () => import('@/views/AdminSiteConfigPage.vue'),
                    meta: {title: '站点信息配置', requiresAdmin: true}
                },
            ]
        },
        {
            path: '/login',
            name: 'Login',
            component: () => import('@/views/Login.vue'),
            meta: {title: '登录'}
        },
        {
            path: '/init',
            name: 'SystemInit',
            component: () => import('@/views/SystemInitPage.vue'),
            meta: {title: '系统初始化'}
        },
        {
            path: '/register',
            name: 'Register',
            component: () => import('@/views/Register.vue'),
            meta: {title: '注册'}
        },
        {
            path: '/forgot-password',
            name: 'ForgotPassword',
            component: () => import('@/views/ForgotPassword.vue'),
            meta: {title: '找回密码'}
        },
        {
            path: '/reset-password',
            name: 'ResetPassword',
            component: () => import('@/views/ResetPassword.vue'),
            meta: {title: '重置密码'}
        },
        {
            path: '/activate-account',
            name: 'ActivateAccount',
            component: () => import('@/views/ActivateAccount.vue'),
            meta: {title: '账户激活'}
        },
        {
            path: '/book/:bookId/template',
            name: 'TempItemEditor',
            component: () => import('@/views/TempItemEditor.vue'),
            meta: {title: '编辑账目模板'}
        },
        {
            path: '/book/:bookId/records',
            name: 'BookRecord',
            component: () => import('@/views/BookRecordPage.vue'),
            meta: {title: '账簿记录', transition: 'slide-up'}
        },
        {
            path: '/book/:bookId/record',
            name: 'Record',
            component: () => import('@/views/RecordPage.vue'),
            meta: {title: '记账', transition: 'slide-up'}
        },
        {
            path: '/report',
            name: 'AnnualReport',
            component: () => import('@/views/AnnualReport.vue'),
            meta: {title: '年度报告', transition: 'slide-up'}
        },
        {
            path: '/book/:bookId/members',
            name: 'BookMembers',
            component: () => import('@/views/BookMembers.vue'),
            meta: {title: '成员管理', transition: 'slide-up'}
        },
        {
            path: '/book/invite',
            name: 'BookInvite',
            component: () => import('@/views/InviteAccept.vue'),
            meta: {title: '账簿邀请'}
        },
        {
            path: '/book/:bookId/stats',
            name: 'BookStatsDetail',
            component: () => import('@/views/BookStatsDetail.vue'),
            meta: {title: '账簿统计', transition: 'slide-up'}
        },
        {
            path: '/:pathMatch(.*)*',
            name: 'NotFound',
            component: () => import('@/views/NotFound.vue'),
            meta: {title: '页面不存在'}
        }
    ]
})

router.beforeEach(async (to, _from, next) => {
    // 设置页面标题
    document.title = to.meta.title ? `${to.meta.title} | 月衡 Mrecord` : '月衡 Mrecord'

    // 初始化状态检查
    if (systemInitialized === null) {
        try {
            systemInitialized = await checkInitialized()
        } catch {
            systemInitialized = true
        }
    }

    if (!systemInitialized && to.path !== '/init') {
        next('/init')
        return
    }
    if (systemInitialized && to.path === '/init') {
        next('/login')
        return
    }

    const userStore = useUserStore()
    const isPublic = PUBLIC_PAGES.includes(to.path)

    if (userStore.token && isPublic && to.path !== '/init') {
        // 已登录访问公开页面 → 跳转首页
        next('/home')
    } else if (!userStore.token && !isPublic) {
        // 未登录访问需认证页面 → 跳转登录
        next('/login')
    } else if (to.meta.requiresAdmin && userStore.userInfo?.admin !== 1) {
        // 非管理员访问管理员页面 → 跳转首页
        next('/home')
    } else {
        next()
    }
})

export default router
