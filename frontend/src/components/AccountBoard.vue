<script setup lang="ts">
import type { AccountCard as Card } from '@/composables/useAccounts'
import { ZButton, ZSegmented } from '@codex-proxy/ui'
import { CircleAlert } from '@lucide/vue'
import { computed, ref } from 'vue'
import { CACHE_PERIODS } from '@/constants'
import AccountCard from './AccountCard.vue'

const props = defineProps<{
  groups: { attention: Card[], fine: Card[], disabled: Card[] }
  loading: boolean
  selectable: boolean
  healthError: string
  cacheError: string
}>()

const emit = defineEmits<{
  refresh: []
}>()

const period = defineModel<string>('period', { required: true })
const accountIds = defineModel<string[]>('accountIds', { required: true })

const showDisabled = ref(false)

const sections = computed(() => [
  {
    key: 'attention',
    title: `先看这 ${props.groups.attention.length} 个`,
    note: '标记不对、命中率低，或者还没数据',
    cards: props.groups.attention,
  },
  {
    key: 'fine',
    title: `没问题的 ${props.groups.fine.length} 个`,
    note: '',
    cards: props.groups.fine,
  },
  {
    key: 'disabled',
    title: '已停用',
    note: '',
    cards: showDisabled.value
      ? props.groups.disabled
      : [],
  },
].filter(section => section.cards.length > 0))

const errors = computed(() => [
  props.healthError && `健康标记没读到：${props.healthError}`,
  props.cacheError && `缓存命中率没读到：${props.cacheError}`,
].filter(Boolean))

const noData = computed(() => {
  const marked = [
    ...props.groups.attention,
    ...props.groups.fine,
  ].filter(card => card.marked)
  return marked.length > 0 && marked.every(card => !card.health && card.lastUsedMs === null)
})

function select(id: string, selected: boolean) {
  accountIds.value = selected
    ? [...accountIds.value, id]
    : accountIds.value.filter(item => item !== id)
}
</script>

<template>
  <div class="flex min-w-0 flex-col gap-5">
    <header class="flex flex-wrap items-center justify-between gap-3">
      <p class="m-0 text-z-sm text-z-text-secondary">
        标记没了，说明 OpenAI 已经区别对待这个号，之后可能报「过载」
      </p>
      <div class="flex items-center gap-2">
        <ZSegmented v-model="period" :options="CACHE_PERIODS" aria-label="缓存命中率看多久" />
        <ZButton :disabled="loading" @click="emit('refresh')">
          刷新
        </ZButton>
      </div>
    </header>

    <p
      v-for="error in errors"
      :key="error"
      class="m-0 flex items-start gap-2 text-z-sm text-z-error-text"
      role="alert"
    >
      <CircleAlert class="mt-0.5 size-4 shrink-0" aria-hidden="true" />
      {{ error }}
    </p>
    <p v-if="noData && !healthError && !loading" class="m-0 text-z-sm text-z-text-secondary">
      还没收到标记。如果一直这样，检查插件设置里的「请求开始」「每次尝试」「上游 WebSocket 事件」「请求完成与用量」有没有都打开。
    </p>

    <section v-for="section in sections" :key="section.key" class="grid gap-2.5">
      <h2 class="m-0 text-z-lg font-emphasis text-z-text-heading">
        {{ section.title }}<span v-if="section.note" class="ml-2.5 text-z-sm font-normal text-z-text-secondary">{{ section.note }}</span>
      </h2>
      <div class="grid grid-cols-[repeat(auto-fill,minmax(15.5rem,1fr))] gap-3">
        <AccountCard
          v-for="card in section.cards"
          :key="card.id"
          :card="card"
          :selectable="selectable"
          :cache-failed="cacheError !== ''"
          :selected="accountIds.includes(card.id)"
          @update:selected="select(card.id, $event)"
        />
      </div>
    </section>

    <ZButton
      v-if="groups.disabled.length"
      variant="link"
      class="self-start px-0!"
      :aria-expanded="showDisabled"
      @click="showDisabled = !showDisabled"
    >
      {{ showDisabled ? '收起已停用的账号' : `还有 ${groups.disabled.length} 个已停用的账号，点开看` }}
    </ZButton>
  </div>
</template>
