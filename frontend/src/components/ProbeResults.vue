<script setup lang="ts">
import type { ProbeRow } from '@/composables/useProbe'
import { ZTag } from '@codex-proxy/ui'
import { ChevronDown } from '@lucide/vue'
import { ref } from 'vue'
import ProbeDetail from './ProbeDetail.vue'

const props = defineProps<{
  rows: ProbeRow[]
  running: boolean
}>()

const expanded = ref(new Set<string>())

const markerTags = {
  present: { label: '有标记', type: 'success' },
  missing: { label: '标记没了', type: 'danger' },
  hidden: { label: '看不到标记', type: 'default' },
} as const

function toggle(id: string) {
  const next = new Set(expanded.value)
  if (!next.delete(id))
    next.add(id)
  expanded.value = next
}

function seconds(ms: number) {
  return `${(ms / 1000).toFixed(1)} 秒`
}

function timing(row: ProbeRow) {
  const reply = row.reply
  if (!reply)
    return ''
  return [
    reply.firstTokenMs !== null && `首字 ${seconds(reply.firstTokenMs)}`,
    `共 ${seconds(reply.totalMs)}`,
  ].filter(Boolean).join(' · ')
}

function waiting(row: ProbeRow) {
  if (row.started)
    return '正在答…'
  return props.running
    ? '等待'
    : '没测'
}

// 答案多半在最后一行
function preview(row: ProbeRow) {
  const reply = row.reply
  if (!reply)
    return ''
  if (reply.error !== null)
    return reply.error
  return reply.output.trim().split('\n').at(-1)!.replaceAll('*', '') || '没有回答'
}
</script>

<template>
  <section v-if="rows.length" class="grid min-w-0 gap-1 border-t border-z-border-secondary pt-3">
    <h3 class="m-0 text-z font-emphasis text-z-text-heading">
      结果
    </h3>
    <ul class="m-0 min-w-0 list-none divide-y divide-z-border-secondary p-0 text-z-sm">
      <li v-for="row in rows" :key="row.id" class="grid min-w-0 gap-2 py-2.5">
        <div class="flex items-center justify-between gap-2">
          <span class="min-w-0 truncate font-emphasis text-z-text">
            {{ row.accountName }}<span v-if="row.requestNumber > 1 || rows.some(other => other.accountId === row.accountId && other.requestNumber > 1)" class="ml-1.5 font-normal text-z-text-secondary">第 {{ row.requestNumber }} 次</span>
          </span>
          <ZTag v-if="row.reply?.marker" :type="markerTags[row.reply.marker].type" size="small" class="shrink-0">
            {{ markerTags[row.reply.marker].label }}
          </ZTag>
        </div>
        <button
          v-if="row.reply"
          type="button"
          class="flex min-w-0 cursor-pointer items-center gap-1 border-0 bg-transparent p-0 text-left text-z-sm"
          :class="row.reply.error === null ? 'text-z-link hover:text-z-link-hover' : 'text-z-error-text'"
          :aria-expanded="expanded.has(row.id)"
          @click="toggle(row.id)"
        >
          <ChevronDown class="size-3.5 shrink-0 transition-transform" :class="expanded.has(row.id) ? '' : '-rotate-90'" aria-hidden="true" />
          <span class="truncate">{{ row.reply.error === null ? '' : '失败：' }}{{ preview(row) }}</span>
        </button>
        <span class="text-z-xs text-z-text-secondary">{{ row.reply ? timing(row) : waiting(row) }}</span>
        <ProbeDetail v-if="row.reply && expanded.has(row.id)" :reply="row.reply" />
      </li>
    </ul>
  </section>
</template>
