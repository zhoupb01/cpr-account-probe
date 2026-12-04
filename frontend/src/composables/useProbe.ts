import type { Account, ClientKey, ProbeReply } from '@/api'
import { computed, onMounted, ref, shallowRef, watch } from 'vue'
import { getOptions, listModels, runProbe } from '@/api'
import { DEFAULT_PROMPT } from '@/constants'

export interface ProbeRow {
  id: string
  accountId: string
  accountName: string
  requestNumber: number
  reply: ProbeReply | null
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
  const reasoningEffort = ref('')
  const prompt = ref(DEFAULT_PROMPT)
  const repeat = ref(1)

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
      keys.value = options.keys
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

  // 一次请求只测一个账号，按账号和次数依次发出；停止只拦下后续请求
  async function run() {
    if (!canRun.value || running.value)
      return
    const names = new Map(accounts.value.map(account => [account.id, account.name]))
    const input = {
      clientKeyId: clientKeyId.value,
      model: model.value,
      ...(reasoningEffort.value
        ? { reasoningEffort: reasoningEffort.value }
        : {}),
      prompt: prompt.value,
    }
    rows.value = accountIds.value.flatMap(accountId => Array.from({ length: repeat.value }, (_, index) => ({
      id: `${accountId}#${index + 1}`,
      accountId,
      accountName: names.get(accountId) ?? accountId,
      requestNumber: index + 1,
      reply: null,
    })))
    running.value = true
    stopping.value = false
    try {
      for (const row of rows.value) {
        if (stopping.value)
          break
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
          }
        }
      }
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
    rows,
    running,
    stopping,
    canRun,
    loadOptions,
    run,
    stop,
  }
}
