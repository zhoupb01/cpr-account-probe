import type { Account, ClientKey, ProbeReply } from '@/api'
import { computed, onMounted, ref, shallowRef, watch } from 'vue'
import { getOptions, listModels, runProbe } from '@/api'
import { DEFAULT_CONCURRENCY, DEFAULT_PROMPT, DEFAULT_REASONING_EFFORT, PREFERRED_KEY_PATTERN } from '@/constants'

export interface ProbeRow {
  id: string
  accountId: string
  accountName: string
  requestNumber: number
  started: boolean
  reply: ProbeReply | null
}

export interface ProbeMeta {
  inputTokens: number | null
  outputTokens: number | null
  reasoningTokens: number | null
  serviceTier: string | null
  errorCode: string | null
  retryAfter: string | null
}

function record(value: unknown) {
  return value !== null && typeof value === 'object'
    ? value as Record<string, unknown>
    : undefined
}

function numberValue(value: unknown) {
  return typeof value === 'number'
    ? value
    : null
}

function stringValue(value: unknown) {
  return typeof value === 'string'
    ? value
    : null
}

export function extractProbeMeta(raw: Record<string, unknown> | null): ProbeMeta {
  const response = record(raw?.response)
  const usage = record(response?.usage)
  const error = record(raw?.error)
  return {
    inputTokens: numberValue(usage?.input_tokens),
    outputTokens: numberValue(usage?.output_tokens),
    reasoningTokens: numberValue(record(usage?.output_tokens_details)?.reasoning_tokens),
    serviceTier: stringValue(response?.service_tier),
    errorCode: stringValue(error?.code) ?? stringValue(record(response?.error)?.code),
    retryAfter: stringValue(record(error?.headers)?.['retry-after']),
  }
}

function errorText(error: unknown) {
  return error instanceof Error
    ? error.message
    : String(error)
}

export function useProbe() {
  const keys = shallowRef<ClientKey[]>([])
  const accounts = shallowRef<Account[]>([])
  const models = shallowRef<string[]>([])
  const loading = ref(true)
  const modelsLoading = ref(false)
  const loadError = ref('')

  const clientKeyId = ref('')
  const model = ref('')
  const accountIds = ref<string[]>([])
  const reasoningEffort = ref(DEFAULT_REASONING_EFFORT)
  const prompt = ref(DEFAULT_PROMPT)
  const repeat = ref(1)
  const concurrency = ref(DEFAULT_CONCURRENCY)

  const rows = ref<ProbeRow[]>([])
  const running = ref(false)
  const stopping = ref(false)

  const canRun = computed(() => Boolean(
    clientKeyId.value && model.value && accountIds.value.length && prompt.value.trim(),
  ))

  async function loadOptions() {
    loading.value = true
    loadError.value = ''
    try {
      const options = await getOptions()
      keys.value = options.keys.sort((a, b) =>
        Number(PREFERRED_KEY_PATTERN.test(b.name)) - Number(PREFERRED_KEY_PATTERN.test(a.name)),
      )
      accounts.value = options.accounts
      if (!keys.value.some(key => key.id === clientKeyId.value && key.enabled))
        clientKeyId.value = keys.value.find(key => key.enabled)?.id ?? ''
    }
    catch (error) {
      loadError.value = errorText(error)
    }
    finally {
      loading.value = false
    }
  }

  watch(clientKeyId, async (id) => {
    models.value = []
    if (!id)
      return
    modelsLoading.value = true
    try {
      const list = await listModels(id)
      // 切换 Key 后旧请求的结果作废
      if (id !== clientKeyId.value)
        return
      models.value = list
      if (!list.includes(model.value))
        model.value = list[0] ?? ''
    }
    catch (error) {
      if (id === clientKeyId.value)
        loadError.value = errorText(error)
    }
    finally {
      if (id === clientKeyId.value)
        modelsLoading.value = false
    }
  })

  // 一次请求只测一个账号，最多 concurrency 个同时在途；停止只拦下还没发出的请求
  async function run() {
    if (!canRun.value || running.value)
      return
    const names = new Map(accounts.value.map(account => [account.id, account.name]))
    const input = {
      clientKeyId: clientKeyId.value,
      model: model.value,
      reasoningEffort: reasoningEffort.value,
      prompt: prompt.value,
    }
    rows.value = accountIds.value.flatMap(accountId => Array.from({ length: repeat.value }, (_, index) => ({
      id: `${accountId}#${index + 1}`,
      accountId,
      accountName: names.get(accountId) ?? accountId,
      requestNumber: index + 1,
      started: false,
      reply: null,
    })))
    running.value = true
    stopping.value = false
    let nextIndex = 0
    async function worker() {
      while (!stopping.value && nextIndex < rows.value.length) {
        const row = rows.value[nextIndex++]
        row.started = true
        try {
          row.reply = await runProbe({ ...input, accountId: row.accountId })
        }
        catch (error) {
          row.reply = {
            accountId: row.accountId,
            firstTokenMs: null,
            totalMs: 0,
            output: '',
            error: errorText(error),
            rawResponse: null,
            marker: null,
          }
        }
      }
    }
    try {
      const count = Math.min(concurrency.value, rows.value.length)
      await Promise.all(Array.from({ length: count }, worker))
    }
    finally {
      running.value = false
      stopping.value = false
    }
  }

  function stop() {
    stopping.value = true
  }

  onMounted(loadOptions)

  return {
    keys,
    accounts,
    models,
    loading,
    modelsLoading,
    loadError,
    clientKeyId,
    model,
    accountIds,
    reasoningEffort,
    prompt,
    repeat,
    concurrency,
    rows,
    running,
    stopping,
    canRun,
    loadOptions,
    run,
    stop,
  }
}
