import type { Ref } from 'vue'
import type { Account, AccountHealth } from '@/api'
import { computed, onBeforeUnmount, onMounted, ref, shallowRef } from 'vue'
import { getHealth } from '@/api'
import { HEALTH_REFRESH_MS } from '@/constants'

export interface HealthRow {
  id: string
  name: string
  email: string | null
  enabled: boolean
  health: AccountHealth | null
}

// 出问题的排最前，停用的排最后
const STATUS_ORDER = { missing: 0, mixed: 1, ok: 2 }

function rank(row: HealthRow) {
  if (!row.enabled)
    return 4
  return row.health
    ? STATUS_ORDER[row.health.status]
    : 3
}

export function useHealth(accounts: Ref<Account[]>) {
  const records = shallowRef<AccountHealth[]>([])
  const loading = ref(false)
  const error = ref('')
  let timer: number | undefined

  const rows = computed<HealthRow[]>(() => {
    const byId = new Map(records.value.map(record => [record.accountId, record]))
    return accounts.value
      .filter(account => account.provider === 'openai' && (account.enabled || byId.has(account.id)))
      .map(account => ({
        id: account.id,
        name: account.name,
        email: account.email,
        enabled: account.enabled,
        health: byId.get(account.id) ?? null,
      }))
      .sort((a, b) => rank(a) - rank(b))
  })

  async function refresh() {
    loading.value = true
    try {
      records.value = await getHealth()
      error.value = ''
    }
    catch (cause) {
      error.value = cause instanceof Error
        ? cause.message
        : String(cause)
    }
    finally {
      loading.value = false
    }
  }

  onMounted(() => {
    void refresh()
    timer = window.setInterval(() => void refresh(), HEALTH_REFRESH_MS)
  })
  onBeforeUnmount(() => window.clearInterval(timer))

  return {
    rows,
    loading,
    error,
    refresh,
  }
}
