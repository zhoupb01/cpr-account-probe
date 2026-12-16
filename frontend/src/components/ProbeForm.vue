<script setup lang="ts">
import type { Account, ClientKey } from '@/api'
import { ZButton, ZInputNumber, ZSelect, ZTextarea } from '@codex-proxy/ui'
import { CircleAlert } from '@lucide/vue'
import { computed } from 'vue'
import { MAX_CONCURRENCY, MAX_REPEAT, REASONING_EFFORTS } from '@/constants'

const props = defineProps<{
  keys: ClientKey[]
  accounts: Account[]
  models: string[]
  loading: boolean
  modelsLoading: boolean
  running: boolean
  stopping: boolean
  canRun: boolean
  finished: number
  total: number
  error: string
}>()

const emit = defineEmits<{
  run: []
  stop: []
}>()

const clientKeyId = defineModel<string>('clientKeyId', { required: true })
const model = defineModel<string>('model', { required: true })
const accountIds = defineModel<string[]>('accountIds', { required: true })
const reasoningEffort = defineModel<string>('reasoningEffort', { required: true })
const prompt = defineModel<string>('prompt', { required: true })
const repeat = defineModel<number>('repeat', { required: true })
const concurrency = defineModel<number>('concurrency', { required: true })

const keyOptions = computed(() => props.keys.map(key => ({
  label: key.name,
  value: key.id,
  disabled: !key.enabled,
})))
const effortOptions = REASONING_EFFORTS.map(effort => ({ label: effort, value: effort }))
const modelOptions = computed(() => props.models.map(id => ({ label: id, value: id })))
const editingDisabled = computed(() => props.loading || props.running)

const usableIds = computed(() => props.accounts.filter(account => account.enabled).map(account => account.id))
const allSelected = computed(() => usableIds.value.length > 0 && accountIds.value.length === usableIds.value.length)

function toggleAll() {
  accountIds.value = allSelected.value
    ? []
    : usableIds.value
}
</script>

<template>
  <div class="grid gap-3">
    <div class="flex items-center justify-between gap-2">
      <h2 class="m-0 text-z-lg font-emphasis text-z-text-heading">
        测试台
      </h2>
      <div class="flex items-center gap-2 text-z-sm text-z-text-secondary">
        已选 {{ accountIds.length }} 个号
        <ZButton
          variant="link"
          size="small"
          :disabled="editingDisabled || usableIds.length === 0"
          @click="toggleAll"
        >
          {{ allSelected ? '清空' : '全选' }}
        </ZButton>
      </div>
    </div>
    <div class="grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
      <span>客户端 Key</span>
      <ZSelect
        v-model="clientKeyId"
        :options="keyOptions"
        :disabled="editingDisabled || keyOptions.length === 0"
        placeholder="暂无可用 Key"
        empty-text="暂无可用 Key"
        aria-label="客户端 Key"
      />
    </div>
    <div class="grid grid-cols-[minmax(0,1fr)_7rem] gap-3">
      <div class="grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
        <span>模型</span>
        <ZSelect
          v-model="model"
          :options="modelOptions"
          :disabled="editingDisabled || modelsLoading || modelOptions.length === 0"
          :placeholder="modelsLoading ? '正在读取模型' : '暂无可用模型'"
          empty-text="暂无可用模型"
          filterable
          aria-label="模型"
        />
      </div>
      <div class="grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
        <span>思考等级</span>
        <ZSelect
          v-model="reasoningEffort"
          :options="effortOptions"
          :disabled="editingDisabled"
          aria-label="思考等级"
        />
      </div>
    </div>
    <div class="grid grid-cols-2 gap-3">
      <div class="grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
        <span>每个账号测几次</span>
        <ZInputNumber
          v-model="repeat"
          :min="1"
          :max="MAX_REPEAT"
          :precision="0"
          :disabled="editingDisabled"
          class="w-full"
          aria-label="每个账号测几次"
        />
      </div>
      <div class="grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
        <span>同时测几个</span>
        <ZInputNumber
          v-model="concurrency"
          :min="1"
          :max="MAX_CONCURRENCY"
          :precision="0"
          :disabled="editingDisabled"
          class="w-full"
          aria-label="同时测几个"
        />
      </div>
    </div>
    <div class="grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
      <span>题目</span>
      <ZTextarea
        v-model="prompt"
        :rows="6"
        :disabled="editingDisabled"
        aria-label="题目"
      />
    </div>
    <ZButton
      v-if="!running"
      type="primary"
      class="w-full"
      :disabled="loading || !canRun"
      @click="emit('run')"
    >
      {{ accountIds.length ? '开始测试' : '先勾账号' }}
    </ZButton>
    <ZButton v-else class="w-full" :loading="stopping" :disabled="stopping" @click="emit('stop')">
      {{ stopping ? '等进行中的请求结束' : `停止（${finished} / ${total} 测完）` }}
    </ZButton>
    <p v-if="error" class="m-0 flex items-start gap-2 text-z-sm text-z-error-text" role="alert">
      <CircleAlert class="mt-0.5 size-4 shrink-0" aria-hidden="true" />
      {{ error }}
    </p>
  </div>
</template>
