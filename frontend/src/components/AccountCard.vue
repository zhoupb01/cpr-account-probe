<script setup lang="ts">
import type { AccountCard } from '@/composables/useAccounts'
import { ZButton, ZCheckbox, ZTag } from '@codex-proxy/ui'
import { computed, ref } from 'vue'
import { isLow } from '@/composables/useAccounts'

const props = defineProps<{
  card: AccountCard
  selectable: boolean
  cacheFailed: boolean
}>()

const selected = defineModel<boolean>('selected', { required: true })

// 用得最多的几个模型，其余点开再看
const MAIN_MODELS = 3
const showAll = ref(false)

const models = computed(() => props.card.cache?.hitRate == null
  ? []
  : props.card.cache.models)
const shownModels = computed(() => showAll.value
  ? models.value
  : models.value.slice(0, MAIN_MODELS))

const status = computed<{ label: string, type: 'default' | 'success' | 'warning' | 'danger' }>(() => {
  switch (props.card.health?.status) {
    case 'ok':
      return { label: '正常', type: 'success' }
    case 'mixed':
      return { label: '时有时无', type: 'warning' }
    case 'missing':
      return { label: '没了', type: 'danger' }
    default:
      return { label: '还不知道', type: 'default' }
  }
})

const cacheNote = computed(() => {
  const cache = props.card.cache
  if (!cache) {
    return props.cacheFailed
      ? '命中率没读到'
      : '正在读命中率'
  }
  return cache.requests === 0
    ? '这段时间没有请求'
    : `只有 ${cache.requests} 次请求，太少，不算`
})

function percent(rate: number) {
  return `${(rate * 100).toFixed(1)}%`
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
</script>

<template>
  <article
    class="flex min-w-0 flex-col gap-3 rounded-z border bg-z-bg-container p-4 text-z-sm"
    :class="selected ? 'border-z-primary ring-1 ring-z-primary' : 'border-z-border-secondary'"
  >
    <div class="flex items-start justify-between gap-2">
      <ZCheckbox v-if="card.enabled" v-model="selected" :disabled="!selectable" class="min-w-0">
        <template #label>
          <span class="grid min-w-0 gap-0.5 leading-snug">
            <span class="truncate font-emphasis text-z-text">{{ card.name }}</span>
            <span v-if="card.email" class="truncate text-z-xs font-normal text-z-text-secondary">{{ card.email }}</span>
          </span>
        </template>
      </ZCheckbox>
      <div v-else class="grid min-w-0 gap-0.5 leading-snug">
        <span class="truncate font-emphasis text-z-text-secondary">{{ card.name }}</span>
        <span v-if="card.email" class="truncate text-z-xs font-normal text-z-text-secondary">{{ card.email }}</span>
      </div>
      <ZTag v-if="card.marked" :type="status.type" size="small" class="shrink-0">
        {{ status.label }}
      </ZTag>
      <ZTag v-else size="small" class="shrink-0">
        {{ card.provider }}
      </ZTag>
    </div>

    <div class="flex flex-1 flex-col gap-2">
      <template v-if="card.cache && card.cache.hitRate !== null">
        <div class="flex items-center gap-2.5">
          <span
            class="text-3xl font-emphasis tabular-nums"
            :class="isLow(card) ? 'text-z-error-text' : 'text-z-text'"
          >
            {{ percent(card.cache.hitRate) }}
          </span>
          <span class="grid text-z-xs text-z-text-secondary">
            <span>缓存命中率</span>
            <span>{{ card.cache.requests.toLocaleString('en-US') }} 次请求</span>
          </span>
        </div>
        <ul class="m-0 grid list-none gap-1 p-0 text-z-xs">
          <li
            v-for="item in shownModels"
            :key="item.model"
            class="grid grid-cols-[6.5rem_minmax(0,1fr)_2.75rem] items-center gap-2"
          >
            <span class="truncate text-z-text-secondary">{{ item.model }}</span>
            <span class="h-1.5 overflow-hidden rounded-full bg-z-fill-secondary" aria-hidden="true">
              <span class="block h-full rounded-full bg-z-primary" :style="{ width: percent(item.hitRate) }" />
            </span>
            <span class="text-right text-z-text tabular-nums">{{ percent(item.hitRate) }}</span>
          </li>
        </ul>
        <ZButton
          v-if="models.length > MAIN_MODELS"
          variant="link"
          size="small"
          class="self-start px-0!"
          :aria-expanded="showAll"
          @click="showAll = !showAll"
        >
          {{ showAll ? '收起' : `还有 ${models.length - MAIN_MODELS} 个模型` }}
        </ZButton>
      </template>
      <p v-else class="m-0 text-z-text-secondary">
        {{ cacheNote }}
      </p>
    </div>

    <dl class="m-0 grid gap-1 border-t border-z-border-secondary pt-2.5 text-z-xs [&_dd]:m-0 [&_dd]:text-z-text [&_dd]:tabular-nums [&_div]:flex [&_div]:justify-between [&_div]:gap-2 [&_dt]:text-z-text-secondary">
      <div>
        <dt>最后使用</dt>
        <dd>{{ clock(card.lastUsedMs) }}</dd>
      </div>
      <div v-if="card.marked">
        <dt>最后看到标记</dt>
        <dd>{{ clock(card.health?.lastPresentMs) }}</dd>
      </div>
      <div v-if="card.health && card.health.status !== 'ok'">
        <dt>第一次没看到</dt>
        <dd>{{ clock(card.health.missingSinceMs) }}</dd>
      </div>
    </dl>
  </article>
</template>
