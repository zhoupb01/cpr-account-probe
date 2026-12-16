import type { Ref } from 'vue'
import type { Account, AccountHealth, CacheReport, HealthReport, ModelUsage } from '@/api'
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { getCache, getHealth } from '@/api'
import { CACHE_PERIODS, LOW_CACHE_HIT_RATE, MIN_CACHE_REQUESTS, REFRESH_MS } from '@/constants'

export interface CacheUsage {
  requests: number
  // 请求太少时为 null
  hitRate: number | null
  models: { model: string, hitRate: number }[]
}

export interface AccountCard extends Account {
  // 健康标记只看 OpenAI
  marked: boolean
  health: AccountHealth | null
  lastUsedMs: number | null
  // 还没读到时为 null
  cache: CacheUsage | null
}

const STATUS_ORDER = { missing: 0, mixed: 1, ok: 2 }

function sum(models: ModelUsage[], key: 'requests' | 'inputTokens' | 'cachedInputTokens') {
  return models.reduce((total, model) => total + model[key], 0)
}

function summarize(models: ModelUsage[]): CacheUsage {
  const requests = sum(models, 'requests')
  return {
    requests,
    hitRate: requests < MIN_CACHE_REQUESTS
      ? null
      : sum(models, 'cachedInputTokens') / sum(models, 'inputTokens'),
    models: models
      .filter(model => model.inputTokens > 0)
      .map(model => ({ model: model.model, hitRate: model.cachedInputTokens / model.inputTokens })),
  }
}

export function isLow(card: AccountCard) {
  const rate = card.cache?.hitRate ?? null
  return rate !== null && rate < LOW_CACHE_HIT_RATE
}

function markerRank(card: AccountCard) {
  return card.health
    ? STATUS_ORDER[card.health.status]
    : 3
}

function errorText(cause: unknown) {
  return cause instanceof Error
    ? cause.message
    : String(cause)
}

export function useAccounts(accounts: Ref<Account[]>) {
  const health = shallowRef<HealthReport>({ accounts: [], lastUsedMs: {} })
  const cache = shallowRef<CacheReport | null>(null)
  const period = ref(CACHE_PERIODS[0]!.value)
  const loading = ref(false)
  const healthError = ref('')
  const cacheError = ref('')
  let timer: number | undefined

  const cards = computed<AccountCard[]>(() => {
    const byId = new Map(health.value.accounts.map(record => [record.accountId, record]))
    return accounts.value.map((account) => {
      const record = byId.get(account.id) ?? null
      const models = cache.value?.accounts[account.id]
      return {
        ...account,
        marked: account.provider === 'openai',
        health: record,
        // 查过标记也说明用过，没收到完成事件时用它
        lastUsedMs: health.value.lastUsedMs[account.id] ?? record?.lastCheckedMs ?? null,
        cache: models
          ? summarize(models)
          : null,
      }
    })
  })

  const groups = computed(() => {
    const enabled = cards.value.filter(card => card.enabled)
    const needsLook = (card: AccountCard) => isLow(card) || (card.marked && card.health?.status !== 'ok')
    return {
      attention: enabled.filter(needsLook).sort((a, b) => markerRank(a) - markerRank(b)),
      fine: enabled.filter(card => !needsLook(card)),
      disabled: cards.value.filter(card => !card.enabled),
    }
  })

  async function refreshHealth() {
    try {
      health.value = await getHealth()
      healthError.value = ''
    }
    catch (cause) {
      healthError.value = errorText(cause)
    }
  }

  async function refreshCache() {
    if (accounts.value.length === 0)
      return
    const days = period.value
    try {
      const report = await getCache(accounts.value.map(account => account.id), Number(days))
      // 切换时间段后旧请求的结果作废
      if (days !== period.value)
        return
      cache.value = report
      cacheError.value = ''
    }
    catch (cause) {
      if (days === period.value)
        cacheError.value = errorText(cause)
    }
  }

  // 依次读，宿主管理桥的在途请求留给测试
  async function refresh() {
    loading.value = true
    await refreshHealth()
    await refreshCache()
    loading.value = false
  }

  watch([period, accounts], () => {
    cache.value = null
    void refreshCache()
  })

  onMounted(() => {
    void refresh()
    timer = window.setInterval(() => void refresh(), REFRESH_MS)
  })
  onBeforeUnmount(() => window.clearInterval(timer))

  return {
    groups,
    period,
    loading,
    healthError,
    cacheError,
    refresh,
  }
}
