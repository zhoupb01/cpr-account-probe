<script setup lang="ts">
import type { Account, ClientKey } from '@/api'
import { ZButton, ZCard, ZInputNumber, ZSelect, ZTextarea } from '@codex-proxy/ui'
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
const accountOptions = computed(() => props.accounts.map(account => ({
  label: account.name,
  value: account.id,
  description: [
    account.provider,
    account.email,
    account.enabled ? null : '已停用',
  ].filter(Boolean).join(' · '),
  disabled: !account.enabled,
})))
const editingDisabled = computed(() => props.loading || props.running)

function selectAllAccounts() {
  accountIds.value = props.accounts.filter(account => account.enabled).map(account => account.id)
}
</script>

<template>
  <ZCard padding="compact">
    <div class="grid min-w-0 gap-3 sm:grid-cols-2 lg:grid-cols-[minmax(10rem,1fr)_minmax(11rem,1fr)_8rem_9rem_9rem]">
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

    <div class="mt-3 grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
      <div class="flex items-center justify-between gap-2">
        <span id="probe-accounts-label">账号</span>
        <ZButton
          variant="link"
          size="small"
          :disabled="editingDisabled || accounts.length === 0"
          @click="selectAllAccounts"
        >
          全选可用账号
        </ZButton>
      </div>
      <ZSelect
        v-model="accountIds"
        :options="accountOptions"
        :disabled="editingDisabled || accountOptions.length === 0"
        multiple
        filterable
        collapse-tags
        collapse-tags-tooltip
        :max-collapse-tags="6"
        placeholder="选择要测试的账号"
        empty-text="暂无账号"
        aria-labelledby="probe-accounts-label"
      />
    </div>

    <div class="mt-3 grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
      <span>题目</span>
      <ZTextarea
        v-model="prompt"
        :rows="9"
        :disabled="editingDisabled"
        aria-label="题目"
      />
    </div>

    <div class="mt-3 flex flex-wrap items-center gap-3">
      <ZButton
        v-if="!running"
        type="primary"
        :disabled="loading || !canRun"
        @click="emit('run')"
      >
        开始测试
      </ZButton>
      <ZButton v-else :loading="stopping" :disabled="stopping" @click="emit('stop')">
        {{ stopping ? '等进行中的请求结束' : '停止' }}
      </ZButton>
      <p v-if="error" class="m-0 flex items-start gap-2 text-z-sm text-z-error-text" role="alert">
        <CircleAlert class="mt-0.5 size-4 shrink-0" aria-hidden="true" />
        {{ error }}
      </p>
    </div>
  </ZCard>
</template>
