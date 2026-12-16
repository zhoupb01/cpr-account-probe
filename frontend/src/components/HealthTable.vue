<script setup lang="ts">
import type { TableColumn } from '@codex-proxy/ui'
import type { HealthRow } from '@/composables/useHealth'
import { ZButton, ZCard, ZTable, ZTag } from '@codex-proxy/ui'
import { CircleAlert } from '@lucide/vue'
import { computed } from 'vue'

const props = defineProps<{
  rows: HealthRow[]
  loading: boolean
  error: string
}>()

const emit = defineEmits<{
  refresh: []
}>()

const columns: TableColumn<HealthRow>[] = [
  {
    key: 'account',
    label: '账号',
    kind: 'identity',
    size: 'md',
  },
  {
    key: 'status',
    label: '标记',
    kind: 'status',
    size: 'sm',
  },
  {
    key: 'lastUsed',
    label: '最后使用时间',
    kind: 'text',
    size: 'sm',
  },
  {
    key: 'lastPresent',
    label: '最后看到标记',
    kind: 'text',
    size: 'sm',
  },
  {
    key: 'missingSince',
    label: '第一次没看到',
    kind: 'text',
    size: 'sm',
  },
]

const noData = computed(() => props.rows.length > 0 && props.rows.every(row => !row.health && row.lastUsedMs === null))

function status(row: HealthRow): { label: string, type: 'default' | 'success' | 'warning' | 'danger' } {
  switch (row.health?.status) {
    case 'ok':
      return { label: '正常', type: 'success' }
    case 'mixed':
      return { label: '时有时无', type: 'warning' }
    case 'missing':
      return { label: '没了', type: 'danger' }
    default:
      return {
        label: row.lastUsedMs === null
          ? '还没看到请求'
          : '还不知道',
        type: 'default',
      }
  }
}

function clock(ms: number | null | undefined) {
  if (ms == null)
    return '—'
  const date = new Date(ms)
  const pad = (value: number) => String(value).padStart(2, '0')
  const time = `${pad(date.getHours())}:${pad(date.getMinutes())}`
  return date.toDateString() === new Date().toDateString()
    ? time
    : `${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${time}`
}

function missingSince(row: HealthRow) {
  return row.health && row.health.status !== 'ok'
    ? clock(row.health.missingSinceMs)
    : '—'
}
</script>

<template>
  <ZCard padding="compact" title="健康标记">
    <template #actions>
      <ZButton variant="link" size="small" :disabled="loading" @click="emit('refresh')">
        刷新
      </ZButton>
    </template>
    <p class="m-0 mb-3 text-z-sm text-z-text-secondary">
      标记没了，说明 OpenAI 已经区别对待这个号，之后可能报「过载」。只看 gpt-6.2-sol 和 gpt-6.3-astra 的真实请求，不花额度。
    </p>
    <p v-if="error" class="m-0 mb-3 flex items-start gap-2 text-z-sm text-z-error-text" role="alert">
      <CircleAlert class="mt-0.5 size-4 shrink-0" aria-hidden="true" />
      {{ error }}
    </p>
    <p v-else-if="noData" class="m-0 mb-3 text-z-sm text-z-text-secondary">
      还没收到数据。如果一直这样，检查插件设置里的「请求开始」「每次尝试」「上游 WebSocket 事件」「请求完成与用量」有没有都打开。
    </p>
    <ZTable :columns="columns" :data="rows" row-key="id">
      <template #account="{ row }">
        <div class="grid min-w-0">
          <span class="truncate" :class="row.enabled ? '' : 'text-z-text-secondary'">{{ row.name }}{{ row.enabled ? '' : '（已停用）' }}</span>
          <span v-if="row.email" class="truncate text-z-xs text-z-text-secondary">{{ row.email }}</span>
        </div>
      </template>
      <template #status="{ row }">
        <ZTag :type="status(row).type" size="small">
          {{ status(row).label }}
        </ZTag>
      </template>
      <template #lastUsed="{ row }">
        {{ clock(row.lastUsedMs) }}
      </template>
      <template #lastPresent="{ row }">
        {{ clock(row.health?.lastPresentMs) }}
      </template>
      <template #missingSince="{ row }">
        {{ missingSince(row) }}
      </template>
    </ZTable>
  </ZCard>
</template>
