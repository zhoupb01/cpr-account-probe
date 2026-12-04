<script setup lang="ts">
import type { TableColumn } from '@codex-proxy/ui'
import type { ProbeRow } from '@/composables/useProbe'
import { ZCard, ZIconButton, ZTable, ZTag } from '@codex-proxy/ui'
import { ChevronDown } from '@lucide/vue'
import { computed, ref } from 'vue'

const props = defineProps<{
  rows: ProbeRow[]
  running: boolean
}>()

const columns: TableColumn<ProbeRow>[] = [
  { key: 'expander', kind: 'expander', hideable: false },
  {
    key: 'accountName',
    label: '账号',
    kind: 'identity',
    size: 'lg',
  },
  { key: 'requestNumber', label: '第几次', kind: 'index' },
  {
    key: 'status',
    label: '结果',
    kind: 'status',
    size: 'sm',
  },
  {
    key: 'firstToken',
    label: '首字',
    kind: 'numeric',
    size: 'sm',
  },
  {
    key: 'total',
    label: '总耗时',
    kind: 'numeric',
    size: 'sm',
  },
  {
    key: 'answer',
    label: '回答',
    kind: 'text',
    size: '3xl',
  },
]

const expanded = ref(new Set<string>())
const expandedRowKeys = computed(() => [...expanded.value])
const currentId = computed(() => props.running
  ? props.rows.find(row => !row.reply)?.id
  : undefined)

function toggle(id: string) {
  const next = new Set(expanded.value)
  if (!next.delete(id))
    next.add(id)
  expanded.value = next
}

function seconds(ms: number | null | undefined) {
  return ms == null
    ? '—'
    : `${(ms / 1000).toFixed(2)} 秒`
}

function status(row: ProbeRow): { label: string, type: 'default' | 'primary' | 'success' | 'danger' } {
  if (row.reply) {
    return row.reply.error === null
      ? { label: '成功', type: 'success' }
      : { label: '失败', type: 'danger' }
  }
  if (row.id === currentId.value)
    return { label: '测试中', type: 'primary' }
  return {
    label: props.running ? '等待' : '未测',
    type: 'default',
  }
}

function preview(row: ProbeRow) {
  const reply = row.reply
  if (!reply)
    return ''
  return (reply.error ?? reply.output).replace(/\s+/g, ' ')
}
</script>

<template>
  <ZCard v-if="rows.length" padding="compact" title="结果">
    <ZTable
      :columns="columns"
      :data="rows"
      row-key="id"
      :expanded-row-keys="expandedRowKeys"
    >
      <template #expander="{ row }">
        <ZIconButton
          size="small"
          class="size-6! rounded-md! hover:bg-z-bg-text-hover!"
          :disabled="!row.reply"
          :aria-label="expanded.has(row.id) ? '收起回答' : '展开回答'"
          :aria-expanded="expanded.has(row.id)"
          @click.stop="toggle(row.id)"
        >
          <ChevronDown class="size-3.5 transition-transform" :class="expanded.has(row.id) ? '' : '-rotate-90'" />
        </ZIconButton>
      </template>
      <template #status="{ row }">
        <ZTag :type="status(row).type" size="small">
          {{ status(row).label }}
        </ZTag>
      </template>
      <template #firstToken="{ row }">
        {{ seconds(row.reply?.firstTokenMs) }}
      </template>
      <template #total="{ row }">
        {{ row.reply ? seconds(row.reply.totalMs) : '—' }}
      </template>
      <template #answer="{ row }">
        <span :class="row.reply?.error ? 'text-z-error-text' : 'text-z-text-secondary'">{{ preview(row) }}</span>
      </template>
      <template #expanded="{ row }">
        <div class="grid gap-2 p-3 text-z-sm">
          <p v-if="row.reply?.error" class="m-0 whitespace-pre-wrap text-z-error-text">
            {{ row.reply.error }}
          </p>
          <pre
            v-if="row.reply?.output"
            class="m-0 font-sans whitespace-pre-wrap break-words text-z-text"
          >{{ row.reply.output }}</pre>
        </div>
      </template>
    </ZTable>
  </ZCard>
</template>
