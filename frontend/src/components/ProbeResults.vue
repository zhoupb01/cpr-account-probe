<script setup lang="ts">
import type { TableColumn } from '@codex-proxy/ui'
import type { ProbeMeta, ProbeRow } from '@/composables/useProbe'
import { ZButton, ZCard, ZIconButton, ZTable, ZTag } from '@codex-proxy/ui'
import { Check, ChevronDown, Copy } from '@lucide/vue'
import { computed, onBeforeUnmount, ref } from 'vue'
import { extractProbeMeta } from '@/composables/useProbe'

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
    size: 'md',
  },
  { key: 'requestNumber', label: '第几次', kind: 'index' },
  {
    key: 'status',
    label: '结果',
    kind: 'status',
    size: 'xs',
  },
  {
    key: 'marker',
    label: '标记',
    kind: 'status',
    size: 'xs',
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
    key: 'inputTokens',
    label: '输入',
    kind: 'numeric',
    size: 'xs',
  },
  {
    key: 'reasoningTokens',
    label: '思考',
    kind: 'numeric',
    size: 'xs',
  },
  {
    key: 'answer',
    label: '回答',
    kind: 'text',
    size: 'xl',
  },
]

const expanded = ref(new Set<string>())
const rawExpanded = ref(new Set<string>())
const copiedId = ref<string | null>(null)
let copiedTimer: number | undefined

const expandedRowKeys = computed(() => [...expanded.value])

const metaById = computed(() => {
  const map = new Map<string, ProbeMeta>()
  for (const row of props.rows)
    map.set(row.id, extractProbeMeta(row.reply?.rawResponse ?? null))
  return map
})

onBeforeUnmount(() => {
  if (copiedTimer !== undefined)
    window.clearTimeout(copiedTimer)
})

function toggleSet(target: typeof expanded, id: string) {
  const next = new Set(target.value)
  if (!next.delete(id))
    next.add(id)
  target.value = next
}

function toggle(id: string) {
  toggleSet(expanded, id)
}

function toggleRaw(id: string) {
  toggleSet(rawExpanded, id)
}

function seconds(ms: number | null | undefined) {
  return ms == null
    ? '—'
    : `${(ms / 1000).toFixed(2)} 秒`
}

function count(value: number | null | undefined) {
  return value == null
    ? '—'
    : value.toLocaleString('en-US')
}

function meta(row: ProbeRow): ProbeMeta {
  return metaById.value.get(row.id) ?? extractProbeMeta(null)
}

function hasMeta(row: ProbeRow) {
  const m = meta(row)
  return m.inputTokens !== null
    || m.outputTokens !== null
    || m.reasoningTokens !== null
    || m.serviceTier !== null
    || m.errorCode !== null
    || m.retryAfter !== null
}

function formatRaw(raw: Record<string, unknown>) {
  return JSON.stringify(raw, null, 2)
}

async function copyRaw(id: string, raw: Record<string, unknown>) {
  await navigator.clipboard.writeText(formatRaw(raw))
  copiedId.value = id
  if (copiedTimer !== undefined)
    window.clearTimeout(copiedTimer)
  copiedTimer = window.setTimeout(() => {
    copiedId.value = null
  }, 1500)
}

function status(row: ProbeRow): { label: string, type: 'default' | 'primary' | 'success' | 'danger' } {
  if (row.reply) {
    return row.reply.error === null
      ? { label: '成功', type: 'success' }
      : { label: '失败', type: 'danger' }
  }
  if (row.started)
    return { label: '测试中', type: 'primary' }
  return {
    label: props.running ? '等待' : '未测',
    type: 'default',
  }
}

const markerTags = {
  present: { label: '有', type: 'success' },
  missing: { label: '没了', type: 'danger' },
  hidden: { label: '看不到', type: 'default' },
} as const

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
          :aria-label="expanded.has(row.id) ? '收起详情' : '展开详情'"
          :aria-expanded="expanded.has(row.id)"
          @click.stop="toggle(row.id)"
        >
          <ChevronDown class="size-3.5 transition-transform" :class="expanded.has(row.id) ? '' : '-rotate-90'" aria-hidden="true" />
        </ZIconButton>
      </template>
      <template #status="{ row }">
        <ZTag :type="status(row).type" size="small">
          {{ status(row).label }}
        </ZTag>
      </template>
      <template #marker="{ row }">
        <ZTag v-if="row.reply?.marker" :type="markerTags[row.reply.marker].type" size="small">
          {{ markerTags[row.reply.marker].label }}
        </ZTag>
        <template v-else>
          —
        </template>
      </template>
      <template #firstToken="{ row }">
        {{ seconds(row.reply?.firstTokenMs) }}
      </template>
      <template #total="{ row }">
        {{ row.reply ? seconds(row.reply.totalMs) : '—' }}
      </template>
      <template #inputTokens="{ row }">
        {{ count(meta(row).inputTokens) }}
      </template>
      <template #reasoningTokens="{ row }">
        {{ count(meta(row).reasoningTokens) }}
      </template>
      <template #answer="{ row }">
        <span :class="row.reply?.error ? 'text-z-error-text' : 'text-z-text-secondary'">{{ preview(row) }}</span>
      </template>
      <template #expanded="{ row }">
        <div class="grid gap-3 p-3 text-z-sm">
          <div v-if="hasMeta(row)" class="flex flex-wrap items-center gap-1.5">
            <ZTag v-if="meta(row).inputTokens !== null" size="small">
              输入 {{ count(meta(row).inputTokens) }}
            </ZTag>
            <ZTag v-if="meta(row).outputTokens !== null" size="small">
              输出 {{ count(meta(row).outputTokens) }}
            </ZTag>
            <ZTag v-if="meta(row).reasoningTokens !== null" size="small">
              思考 {{ count(meta(row).reasoningTokens) }}
            </ZTag>
            <ZTag v-if="meta(row).serviceTier" size="small">
              档位 {{ meta(row).serviceTier }}
            </ZTag>
            <ZTag v-if="meta(row).errorCode" type="danger" size="small">
              错误码 {{ meta(row).errorCode }}
            </ZTag>
            <ZTag v-if="meta(row).retryAfter" type="warning" size="small">
              retry-after {{ meta(row).retryAfter }}s
            </ZTag>
          </div>
          <p v-if="row.reply?.marker === 'hidden'" class="m-0 text-z-text-secondary">
            这次请求走了 HTTP，宿主不把响应头交给插件，所以看不到标记。用同一道题再测一次，可能会走 WebSocket，就能看到；只走 HTTP 的账号要等真实请求
          </p>
          <p v-if="row.reply?.error" class="m-0 whitespace-pre-wrap text-z-error-text">
            {{ row.reply.error }}
          </p>
          <pre
            v-if="row.reply?.output"
            class="m-0 font-sans whitespace-pre-wrap break-words text-z-text"
          >{{ row.reply.output }}</pre>
          <div
            v-if="row.reply?.rawResponse"
            class="overflow-hidden rounded-z border border-z-border-secondary bg-z-fill-quaternary"
          >
            <div class="flex items-center justify-between gap-2 px-3 py-1.5">
              <button
                type="button"
                class="flex cursor-pointer items-center gap-1.5 border-0 bg-transparent p-0 text-z-xs font-emphasis text-z-text-secondary hover:text-z-text"
                :aria-expanded="rawExpanded.has(row.id)"
                @click="toggleRaw(row.id)"
              >
                <ChevronDown
                  class="size-3.5 transition-transform"
                  :class="rawExpanded.has(row.id) ? '' : '-rotate-90'"
                  aria-hidden="true"
                />
                原始响应 JSON
              </button>
              <ZButton
                variant="link"
                size="small"
                @click="copyRaw(row.id, row.reply.rawResponse)"
              >
                <span class="inline-flex items-center gap-1">
                  <Check v-if="copiedId === row.id" class="size-3.5" aria-hidden="true" />
                  <Copy v-else class="size-3.5" aria-hidden="true" />
                  {{ copiedId === row.id ? '已复制' : '复制' }}
                </span>
              </ZButton>
            </div>
            <pre
              v-if="rawExpanded.has(row.id)"
              class="m-0 max-h-96 overflow-auto border-t border-z-border-secondary p-3 font-mono text-z-xs leading-5 whitespace-pre text-z-text"
            >{{ formatRaw(row.reply.rawResponse) }}</pre>
          </div>
        </div>
      </template>
    </ZTable>
  </ZCard>
</template>
