export interface ManagementReply {
  status: number
  contentType: string
  body: ArrayBuffer
}

// 只声明本插件用到的宿主桥方法
export interface PluginHost {
  readonly version: 2
  readonly theme: 'light' | 'dark'
  request: (input: {
    method: 'GET' | 'POST'
    path: string
    contentType?: string
    body?: string
  }) => Promise<ManagementReply>
}

export interface ClientKey {
  id: string
  name: string
  enabled: boolean
}

export interface Account {
  id: string
  name: string
  email: string | null
  provider: string
  enabled: boolean
}

export interface ProbeOptions {
  keys: ClientKey[]
  accounts: Account[]
}

export interface ProbeInput {
  clientKeyId: string
  accountId: string
  model: string
  reasoningEffort: string
  prompt: string
}

export interface AccountHealth {
  accountId: string
  status: 'ok' | 'mixed' | 'missing'
  missStreak: number
  lastPresentMs: number | null
  lastMissingMs: number | null
  missingSinceMs: number | null
  lastModel: string
  lastCheckedMs: number
}

export interface HealthReport {
  accounts: AccountHealth[]
  // 账号 ID 到最后使用时间，包含所有模型
  lastUsedMs: Record<string, number>
}

export interface ModelUsage {
  model: string
  requests: number
  inputTokens: number
  cachedInputTokens: number
}

export interface CacheReport {
  // 账号 ID 到各模型用量，输入最多的排最前
  accounts: Record<string, ModelUsage[]>
}

export interface ProbeReply {
  accountId: string
  firstTokenMs: number | null
  totalMs: number
  output: string
  error: string | null
  rawResponse: Record<string, unknown> | null
  // hidden 表示请求走了 HTTP，插件拿不到响应头
  marker: 'present' | 'missing' | 'hidden' | null
}
