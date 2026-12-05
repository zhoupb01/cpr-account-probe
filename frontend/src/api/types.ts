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

export interface ProbeReply {
  accountId: string
  firstTokenMs: number | null
  totalMs: number
  output: string
  error: string | null
  rawResponse: Record<string, unknown> | null
}
