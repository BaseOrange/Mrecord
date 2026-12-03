<script setup lang="ts">
import { ref, onMounted, computed } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { Snackbar } from '@varlet/ui'
import {
  listTempItems,
  createTempItem,
  updateTempItem,
  deleteTempItem,
  archiveTempItem
} from '@/api/modules/tempItem'
import type { FinTemplateItem } from '@/api/modules/tempItem'
import draggable from 'vuedraggable'
import IconPicker from '@/components/IconPicker.vue'
import PageHeader from '@/components/PageHeader.vue'
import StateView from '@/components/StateView.vue'
import AppIcon from '@/components/AppIcon.vue'
// 图标雪碧图以模块方式引入，Vite 会自动拼上 BASE_URL 并加内容哈希，
// 保证飞牛网关模式（--base=/app/mrecord-fnos/）下路径正确（D2）
import iconsUrl from '@/../public/icons.svg'

// Q2：编辑态类型（新增项用 _tempKey 做拖拽 key，领域类型无此字段）
type EditableItem = FinTemplateItem & { _tempKey?: string }

const route = useRoute()
const router = useRouter()
const bookId = computed(() => route.params.bookId as string)
const bookName = computed(() => (route.query.name as string) || '账簿')

// ---- 模板列表（MR-02：活动项与归档项分开，归档项收进折叠区） ----
const activeItems = ref<EditableItem[]>([])
const archivedItems = ref<EditableItem[]>([])
const allItems = computed(() => [...activeItems.value, ...archivedItems.value])
const showArchived = ref(false)
const loading = ref(false)
const saving = ref(false)
const hasChanges = ref(false)

const bySort = (a: EditableItem, b: EditableItem) =>
  Number(a.sort ?? 0) - Number(b.sort ?? 0)

const fetchItems = async () => {
  loading.value = true
  try {
    const res = await listTempItems({ bookId: bookId.value })
    const normalized = (res || []).map((item, index) => ({
      ...item,
      sort: item.sort ?? String(index),
      archived: item.archived ?? 0
    }))
    activeItems.value = normalized.filter(i => i.archived !== 1).sort(bySort)
    archivedItems.value = normalized.filter(i => i.archived === 1).sort(bySort)
  } catch {
    // 拦截器已处理
  } finally {
    loading.value = false
  }
}

onMounted(fetchItems)

// ---- 拖拽排序（仅活动项） ----
const reindexActive = () => {
  activeItems.value.forEach((item, index) => {
    item.sort = String(index)
  })
}

const onDragEnd = () => {
  reindexActive()
  hasChanges.value = true
}

// ---- 行点击：已有项与新增项共用编辑弹窗 ----
const showItemDialog = ref(false)
const editingItem = ref<EditableItem | null>(null)
const editName = ref('')
const editType = ref(1)
const editIcon = ref('')

const isNewItem = computed(() => !editingItem.value?.id)

const openItem = (item: EditableItem) => {
  editingItem.value = item
  editName.value = item.itemName || ''
  editType.value = item.itemType ?? 1
  editIcon.value = item.icon || ''
  showItemDialog.value = true
}

const handleEditSave = () => {
  const item = editingItem.value
  if (!item) return
  const name = editName.value.trim()
  if (!name) {
    Snackbar.warning('请输入名称')
    return
  }
  item.itemName = name
  item.icon = editIcon.value
  if (!item.id) item.itemType = editType.value
  showItemDialog.value = false
  hasChanges.value = true
}

// ---- 归档 / 恢复（立即落库，无需保存按钮） ----
const archiving = ref(false)

const handleToggleArchive = async () => {
  const item = editingItem.value
  if (!item?.id) return
  const nextArchived = item.archived === 1 ? 0 : 1
  archiving.value = true
  try {
    const updated = await archiveTempItem({
      bookId: bookId.value,
      templateItemId: item.id,
      archived: nextArchived === 1
    })
    item.archived = updated?.archived ?? nextArchived
    if (item.archived === 1) {
      activeItems.value = activeItems.value.filter(i => i !== item)
      item.sort = String(archivedItems.value.length)
      archivedItems.value.push(item)
      showArchived.value = true
    } else {
      archivedItems.value = archivedItems.value.filter(i => i !== item)
      item.sort = String(activeItems.value.length)
      activeItems.value.push(item)
    }
    reindexActive()
    showItemDialog.value = false
    hasChanges.value = true
    Snackbar.success(item.archived === 1 ? '已归档' : '已恢复')
  } catch {
    // 拦截器已处理
  } finally {
    archiving.value = false
  }
}

// ---- 删除 ----
const showDeleteConfirm = ref(false)
const deleting = ref(false)

const openDeleteConfirm = () => {
  if (!editingItem.value) return
  // 关闭编辑弹窗，改由二次确认弹窗承接
  showItemDialog.value = false
  showDeleteConfirm.value = true
}

const handleDelete = async () => {
  const item = editingItem.value
  if (!item) return
  deleting.value = true
  try {
    if (item.id) {
      await deleteTempItem({ bookId: bookId.value, templateItemId: item.id })
    }
    if (item.archived === 1) {
      archivedItems.value = archivedItems.value.filter(i => i !== item)
    } else {
      activeItems.value = activeItems.value.filter(i => i !== item)
      reindexActive()
    }
    showDeleteConfirm.value = false
    Snackbar.success('已删除')
  } catch {
    // 拦截器已处理（如 14306「已有记账记录，无法删除」）
  } finally {
    deleting.value = false
  }
}

// ---- 临时ID生成（新增项用） ----
let tempIdCounter = 0
const genTempId = () => `_new_${Date.now()}_${++tempIdCounter}`

// ---- 添加模板项 ----
const showAddDialog = ref(false)
const newItemName = ref('')
const newItemType = ref(1)
const newItemIcon = ref('')

const typeOptions = [
  { label: '资产', value: 1 },
  { label: '负债', value: -1 },
  { label: '不统计', value: 0 },
]

const openAddDialog = () => {
  newItemName.value = ''
  newItemType.value = 1
  newItemIcon.value = ''
  showAddDialog.value = true
}

const handleAdd = () => {
  const name = newItemName.value.trim()
  if (!name) {
    Snackbar.warning('请输入名称')
    return
  }
  activeItems.value.push({
    bookId: bookId.value,
    itemName: name,
    itemType: newItemType.value,
    icon: newItemIcon.value || undefined,
    sort: String(activeItems.value.length),
    archived: 0,
    _tempKey: genTempId(),
  })
  showAddDialog.value = false
  hasChanges.value = true
}

// ---- 图标选择 ----
const showIconPicker = ref(false)
const iconPickerTarget = ref<'edit' | 'add'>('add')
const iconPickerValue = ref('')

const openIconPicker = (target: 'edit' | 'add') => {
  iconPickerTarget.value = target
  iconPickerValue.value = target === 'edit' ? editIcon.value : newItemIcon.value
  showIconPicker.value = true
}

const onIconSelect = (key: string) => {
  if (iconPickerTarget.value === 'edit') {
    editIcon.value = key
  } else {
    newItemIcon.value = key
  }
}

// ---- 类型标签 ----
const typeLabel = (type?: number) => {
  switch (type) {
    case 1: return '资产'
    case -1: return '负债'
    case 0: return '不统计'
    default: return '未知'
  }
}
const typeColor = (type?: number) => {
  switch (type) {
    case 1: return 'var(--semantic-down)'
    case -1: return 'var(--semantic-up)'
    case 0: return 'var(--text-tertiary)'
    default: return 'var(--text-tertiary)'
  }
}

// ---- 保存 ----

/**
 * 用接口返回的结果回填本地模板项的 id。
 *
 * 后端按入参顺序逐项处理并**原序**返回：
 * - Rust `fin_template_item::create/update` 的 `result.push(model.into())`；
 * - Java `ceateFinTemplateItemList` / `updateFinTemplateItemList` 直接返回入参列表（已塞入新 id）。
 *
 * 因此按索引一一对应回填即可；数量不一致（异常响应）时放弃回填，交由调用方兜底处理。
 */
const reconcileItems = (local: FinTemplateItem[], remote?: FinTemplateItem[] | null) => {
  if (!remote || remote.length !== local.length) return
  local.forEach((item, index) => {
    item.id = remote[index].id
  })
}

const handleSave = async () => {
  saving.value = true
  try {
    // 活动项按页面顺序重新编排 sort；归档项不参与新月份排序
    reindexActive()

    const existingItems = allItems.value.filter(i => i.id)
    const newItems = activeItems.value.filter(i => !i.id)

    // 已有项更新（改名/排序/图标；archived 由归档接口维护，不回传）
    if (existingItems.length > 0) {
      const updated = await updateTempItem({ bookId: bookId.value, itemList: existingItems })
      reconcileItems(existingItems, updated)
    }
    // 新增项创建：响应内即含后端生成的 id，直接回填。
    // 不能依赖随后的 fetchItems() 回补——一旦「保存成功但回拉失败」，hasChanges
    // 已置 false 而新增项仍无 id，下次保存会把已创建的科目再创建一遍（B4）。
    if (newItems.length > 0) {
      const created = await createTempItem({ bookId: bookId.value, itemList: newItems })
      reconcileItems(newItems, created)
    }

    // 回填异常（响应与入参数量不一致）→ 以服务端为准整体回拉兜底
    if (allItems.value.some(i => !i.id)) {
      await fetchItems()
    }
    // 仍有无 id 的项，说明保存未完整落库：保持脏标记让用户重试，绝不重复创建
    if (allItems.value.some(i => !i.id)) {
      Snackbar.warning('部分模板项保存失败，请重试')
      hasChanges.value = true
      return
    }

    Snackbar.success('保存成功')
    hasChanges.value = false
  } catch {
    // 拦截器已处理错误提示；保存未完成，保持脏标记便于重试
    hasChanges.value = true
  } finally {
    saving.value = false
  }
}

// ---- I6：返回前确认（有未保存修改时） ----
const showBackConfirm = ref(false)

// ---- 返回 ----
const goBack = () => {
  if (hasChanges.value) {
    showBackConfirm.value = true
    return
  }
  if (window.history.length <= 1) {
    router.replace('/book')
  } else {
    router.back()
  }
}

const confirmBack = () => {
  showBackConfirm.value = false
  if (window.history.length <= 1) {
    router.replace('/book')
  } else {
    router.back()
  }
}
</script>

<template>
  <div class="temp-editor">
    <!-- 顶部导航（I11 + Q1：统一用 PageHeader，含历史栈兜底；before-back 接 I6 未保存确认） -->
    <PageHeader :title="`${bookName} · 账目模板`" show-back :before-back="goBack">
      <template #right>
        <button
          class="nav-save"
          :class="{ 'nav-save--active': hasChanges }"
          :disabled="!hasChanges || saving"
          @click="handleSave"
        >
          {{ saving ? '保存中' : '保存' }}
        </button>
      </template>
    </PageHeader>

    <div class="editor-body">
      <!-- 加载 / 空状态 -->
      <StateView
        v-if="loading || allItems.length === 0"
        :state="loading ? 'loading' : 'empty'"
        empty-text="暂无账目模板"
        empty-sub="点击下方按钮添加第一个模板项"
        empty-icon="notebook-text"
      />

      <template v-else>
        <p v-if="activeItems.length > 0" class="tip-text">长按拖拽调整顺序，点击项目可修改名称</p>

        <!-- 活动项列表（可拖拽） -->
        <draggable
          v-model="activeItems"
          :item-key="(item: any) => item.id || item._tempKey"
          handle=".drag-handle"
          ghost-class="drag-ghost"
          animation="200"
          @end="onDragEnd"
        >
          <template #item="{ element }">
            <div class="item-row" @click="openItem(element)">
              <!-- 拖拽手柄 -->
              <div class="drag-handle">
                <AppIcon name="grip-vertical" :size="18" />
              </div>
              <!-- 新增标记 -->
              <span v-if="!element.id" class="new-badge">新</span>
              <!-- 图标 -->
              <div class="item-icon-wrap" :class="{ 'item-icon-wrap--empty': !element.icon }">
                <svg v-if="element.icon" viewBox="0 0 24 24" width="18" height="18">
                  <use :href="`${iconsUrl}#icon-${element.icon}`" />
                </svg>
                <span v-else class="item-icon-placeholder">?</span>
              </div>
              <!-- 名称 -->
              <div class="item-name">{{ element.itemName }}</div>
              <!-- 类型标签 -->
              <span class="item-type" :style="{ color: typeColor(element.itemType) }">
                {{ typeLabel(element.itemType) }}
              </span>
            </div>
          </template>
        </draggable>

        <!-- 归档项折叠区（MR-02） -->
        <button
          v-if="archivedItems.length > 0"
          class="archived-toggle"
          type="button"
          @click="showArchived = !showArchived"
        >
          <AppIcon :name="showArchived ? 'chevron-down' : 'chevron-right'" :size="15" />
          <span>已归档 {{ archivedItems.length }} 项</span>
        </button>
        <div v-if="showArchived && archivedItems.length > 0" class="archived-list">
          <div
            v-for="element in archivedItems"
            :key="element.id"
            class="item-row item-row--archived"
            @click="openItem(element)"
          >
            <div class="item-icon-wrap" :class="{ 'item-icon-wrap--empty': !element.icon }">
              <svg v-if="element.icon" viewBox="0 0 24 24" width="18" height="18">
                <use :href="`${iconsUrl}#icon-${element.icon}`" />
              </svg>
              <span v-else class="item-icon-placeholder">?</span>
            </div>
            <div class="item-name">{{ element.itemName }}</div>
            <span class="archived-badge">已归档</span>
            <span class="item-type" :style="{ color: typeColor(element.itemType) }">
              {{ typeLabel(element.itemType) }}
            </span>
          </div>
        </div>
      </template>

      <!-- 添加按钮（非加载中时始终显示） -->
      <button v-if="!loading" class="add-row" type="button" @click="openAddDialog">
        <span class="add-icon"><AppIcon name="plus" :size="16" :stroke-width="2.6" /></span>
        <span class="add-text">添加模板项</span>
      </button>
    </div>

    <!-- 编辑弹窗（已有项改名/图标/归档，新增项改名/类型/图标） -->
    <var-dialog
      v-model:show="showItemDialog"
      title="编辑模板项"
      confirm-button-text="确定"
      cancel-button-text="取消"
      confirm-button-text-color="#fff"
      confirm-button-color="var(--brand)"
      @confirm="handleEditSave"
    >
      <div class="add-form">
        <var-input
          v-model="editName"
          placeholder="请输入名称"
          :maxlength="20"
          clearable
          autofocus
          @keyup.enter="handleEditSave"
        />
        <div v-if="isNewItem" class="type-selector">
          <span class="type-label">类型</span>
          <div class="type-chips">
            <button
              v-for="opt in typeOptions"
              :key="opt.value"
              class="type-chip"
              :class="{ 'type-chip--active': editType === opt.value }"
              :style="editType === opt.value ? { background: typeColor(opt.value), color: '#fff' } : {}"
              @click="editType = opt.value"
              type="button"
            >
              {{ opt.label }}
            </button>
          </div>
        </div>
        <div v-else class="edit-type-static">
          类型 · {{ typeLabel(editingItem?.itemType) }}（已有记录不可修改类型）
        </div>
        <div class="icon-select-row" @click="openIconPicker('edit')">
          <span class="icon-select-label">图标</span>
          <div class="icon-select-preview" v-if="editIcon">
            <svg viewBox="0 0 24 24" width="20" height="20">
              <use :href="`${iconsUrl}#icon-${editIcon}`" />
            </svg>
          </div>
          <span v-else class="icon-select-hint">点击选择</span>
          <span class="icon-select-arrow" aria-hidden="true"><AppIcon name="chevron-right" :size="15" /></span>
        </div>
        <div v-if="!isNewItem" class="item-actions">
          <button class="archive-btn" type="button" :disabled="archiving" @click="handleToggleArchive">
            {{ editingItem?.archived === 1 ? '恢复此账户' : '归档此账户' }}
          </button>
        </div>
        <button class="delete-new-btn" type="button" @click="openDeleteConfirm">
          删除此项
        </button>
      </div>
    </var-dialog>

    <!-- 删除确认弹窗 -->
    <var-dialog
      v-model:show="showDeleteConfirm"
      title="删除模板项"
      confirm-button-text="删除"
      cancel-button-text="取消"
      confirm-button-text-color="#fff"
      confirm-button-color="var(--semantic-danger)"
      :confirm-button-loading="deleting"
      @confirm="handleDelete"
    >
      <div class="delete-confirm-tips">
        确定要删除「{{ editingItem?.itemName }}」吗？
        <br />已有记账记录的科目无法删除（保护历史数据）；只想隐藏可改用「归档」。
      </div>
    </var-dialog>

    <!-- 添加模板项弹窗 -->
    <var-dialog
      v-model:show="showAddDialog"
      title="添加模板项"
      confirm-button-text="添加"
      cancel-button-text="取消"
      confirm-button-text-color="#fff"
      confirm-button-color="var(--brand)"
      @confirm="handleAdd"
    >
      <div class="add-form">
        <var-input
          v-model="newItemName"
          placeholder="请输入模板项名称"
          :maxlength="20"
          clearable
          autofocus
        />
        <div class="type-selector">
          <span class="type-label">类型</span>
          <div class="type-chips">
            <button
              v-for="opt in typeOptions"
              :key="opt.value"
              class="type-chip"
              :class="{ 'type-chip--active': newItemType === opt.value }"
              :style="newItemType === opt.value ? { background: typeColor(opt.value), color: '#fff' } : {}"
              @click="newItemType = opt.value"
              type="button"
            >
              {{ opt.label }}
            </button>
          </div>
        </div>
        <div class="icon-select-row" @click="openIconPicker('add')">
          <span class="icon-select-label">图标</span>
          <div class="icon-select-preview" v-if="newItemIcon">
            <svg viewBox="0 0 24 24" width="20" height="20">
              <use :href="`${iconsUrl}#icon-${newItemIcon}`" />
            </svg>
          </div>
          <span v-else class="icon-select-hint">点击选择</span>
          <span class="icon-select-arrow" aria-hidden="true"><AppIcon name="chevron-right" :size="15" /></span>
        </div>
      </div>
    </var-dialog>

    <!-- 图标选择器 -->
    <IconPicker
      v-model:show="showIconPicker"
      v-model="iconPickerValue"
      @select="onIconSelect"
    />

    <!-- I6：返回前确认（有未保存修改时） -->
    <var-dialog
      v-model:show="showBackConfirm"
      title="放弃修改"
      confirm-button-text="放弃并返回"
      cancel-button-text="继续编辑"
      confirm-button-text-color="#fff"
      confirm-button-color="var(--semantic-danger)"
      @confirm="confirmBack"
    >
      <div class="back-confirm-tips">
        当前有未保存的模板修改，返回后将丢失。确定要放弃修改并返回吗？
      </div>
    </var-dialog>
  </div>
</template>

<style scoped>
.temp-editor {
  min-height: 100vh;
  background: var(--bg-canvas);
}

/* 顶部导航样式已迁移至 PageHeader.vue（Q1）；保存按钮保留本页样式（在 right slot 中） */
.nav-save {
  border: none;
  background: none;
  font-size: var(--text-body);
  font-weight: var(--weight-medium);
  color: var(--text-tertiary);
  padding: 6px 12px;
  border-radius: var(--radius-sm);
  cursor: pointer;
  transition: color var(--duration-fast), background-color var(--duration-fast);
  -webkit-tap-highlight-color: transparent;
}
.nav-save--active {
  color: #fff;
  background: var(--brand);
  box-shadow: 0 2px 8px rgba(255, 101, 0, 0.3);
}
.nav-save:disabled {
  opacity: 0.5;
}

/* I6：返回确认弹窗 */
.back-confirm-tips {
  font-size: var(--text-body);
  color: var(--text-secondary);
  line-height: 1.8;
}

/* 编辑区域 */
.editor-body {
  padding: var(--space-3) var(--page-padding) 0;
}

.tip-text {
  font-size: var(--text-sm);
  color: var(--text-tertiary);
  margin-bottom: var(--space-3);
}

/* 模板项行 */
.item-row {
  display: flex;
  align-items: center;
  background: var(--bg-surface);
  padding: var(--space-3) var(--space-4);
  margin-bottom: 1px;
  cursor: pointer;
  -webkit-tap-highlight-color: transparent;
  transition: background var(--duration-fast);
}
.item-row:first-child {
  border-radius: var(--radius-md) var(--radius-md) 0 0;
}
.item-row:last-child {
  border-radius: 0 0 var(--radius-md) var(--radius-md);
  margin-bottom: 0;
}
.item-row:only-child {
  border-radius: var(--radius-md);
}
.item-row:active {
  background: var(--bg-surface-2);
}

.drag-handle {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  flex-shrink: 0;
  color: var(--text-tertiary);
  cursor: grab;
  touch-action: none;
}
.drag-handle:active {
  cursor: grabbing;
}

.item-name {
  flex: 1;
  font-size: var(--text-body);
  font-weight: var(--weight-medium);
  color: var(--text-primary);
  margin-left: var(--space-2);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* 列表中的图标 */
.item-icon-wrap {
  width: 32px;
  height: 32px;
  border-radius: var(--radius-sm);
  background: var(--bg-surface-2);
  display: flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  margin-left: var(--space-2);
  color: var(--text-secondary);
}
.item-icon-wrap svg {
  fill: none;
  stroke: currentColor;
  stroke-width: 1.5;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.item-icon-wrap--empty {
  border: 1px dashed var(--separator);
  background: transparent;
}
.item-icon-placeholder {
  font-size: var(--text-body);
  color: var(--text-tertiary);
}

.item-type {
  font-size: var(--text-xs);
  font-weight: var(--weight-medium);
  flex-shrink: 0;
  margin-left: var(--space-2);
}

/* 拖拽幽灵样式 */
.drag-ghost {
  opacity: 0.4;
  background: var(--brand-soft);
}

/* 新增标记 */
.new-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 20px;
  height: 20px;
  border-radius: var(--radius-sm);
  background: var(--brand);
  color: #fff;
  font-size: 10px;
  font-weight: var(--weight-semibold);
  margin-left: var(--space-1);
  flex-shrink: 0;
}

/* 添加按钮行 */
.add-row {
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: var(--space-2);
  margin-top: var(--space-4);
  padding: var(--space-3);
  border: none;
  background: var(--bg-surface);
  border-radius: var(--radius-md);
  cursor: pointer;
  -webkit-tap-highlight-color: transparent;
  transition: background var(--duration-fast);
  box-shadow: var(--shadow-sm);
}
.add-row:active {
  background: var(--bg-surface-2);
}
.add-icon {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  border-radius: 50%;
  background: var(--brand);
  color: #fff;
}
.add-text {
  font-size: var(--text-body);
  font-weight: var(--weight-medium);
  color: var(--brand);
}

/* 添加弹窗表单 */
.add-form {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}
.type-selector {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}
.type-label {
  font-size: var(--text-body);
  color: var(--text-secondary);
  flex-shrink: 0;
}
.type-chips {
  display: flex;
  gap: var(--space-2);
}
.type-chip {
  padding: 6px 14px;
  border-radius: var(--radius-pill);
  border: 1px solid var(--separator);
  background: var(--bg-surface);
  font-size: var(--text-sm);
  font-weight: var(--weight-medium);
  color: var(--text-secondary);
  cursor: pointer;
  transition: all var(--duration-fast);
  -webkit-tap-highlight-color: transparent;
}
.type-chip--active {
  border-color: transparent;
}

/* 图标选择行 */
.icon-select-row {
  display: flex;
  align-items: center;
  padding: var(--space-2) 0;
  cursor: pointer;
  -webkit-tap-highlight-color: transparent;
}
.icon-select-label {
  font-size: var(--text-body);
  color: var(--text-secondary);
  flex-shrink: 0;
}
.icon-select-preview {
  margin-left: auto;
  width: 36px;
  height: 36px;
  border-radius: var(--radius-md);
  background: var(--bg-surface-2);
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--text-secondary);
}
.icon-select-preview svg {
  fill: none;
  stroke: currentColor;
  stroke-width: 1.5;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.icon-select-hint {
  margin-left: auto;
  font-size: var(--text-body);
  color: var(--text-tertiary);
}
.icon-select-arrow {
  margin-left: var(--space-1);
  color: var(--text-tertiary);
  display: flex;
  align-items: center;
}

/* 删除新增项按钮 */
.delete-new-btn {
  width: 100%;
  padding: var(--space-2);
  border: none;
  border-radius: var(--radius-md);
  background: var(--danger-soft);
  color: var(--semantic-danger);
  font-size: var(--text-body);
  font-weight: var(--weight-medium);
  cursor: pointer;
  transition: background var(--duration-fast);
  -webkit-tap-highlight-color: transparent;
}
.delete-new-btn:active {
  opacity: 0.8;
}

/* 删除确认提示 */
.delete-confirm-tips {
  font-size: var(--text-body);
  color: var(--text-secondary);
  line-height: 1.8;
}

/* MR-02：归档折叠区 */
.archived-toggle {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  width: 100%;
  margin-top: var(--space-4);
  padding: var(--space-2) var(--space-1);
  border: none;
  background: none;
  color: var(--text-secondary);
  font-size: var(--text-sm);
  cursor: pointer;
  -webkit-tap-highlight-color: transparent;
}
.archived-list {
  background: var(--bg-surface);
  border-radius: var(--radius-md);
  overflow: hidden;
}
.item-row--archived {
  opacity: 0.85;
}
.archived-badge {
  flex-shrink: 0;
  margin-left: var(--space-2);
  padding: 1px 6px;
  border: 1px solid var(--separator);
  border-radius: 999px;
  font-size: 10px;
  color: var(--text-tertiary);
}
.edit-type-static {
  padding: var(--space-2) 0;
  font-size: var(--text-sm);
  color: var(--text-tertiary);
}
.item-actions {
  margin-top: var(--space-3);
}
.archive-btn {
  width: 100%;
  padding: 10px;
  border: 1px solid var(--separator);
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-secondary);
  font-size: var(--text-body);
  cursor: pointer;
  -webkit-tap-highlight-color: transparent;
}
.archive-btn:active {
  background: var(--bg-surface-2);
}

</style>
