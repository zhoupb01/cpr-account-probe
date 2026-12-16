// @env browser
import type { CacheReport, HealthReport, PluginHost, ProbeInput, ProbeOptions, ProbeReply } from './types'

export type * from './types'

function getHost(): PluginHost {
  const host = window.codexProxyPlugin
  if (!host || host.version !== 2)
    throw new Error('请从网关的插件管理页面打开')
  return host
}

// 路径是插件注册的相对路由，实例定位由宿主负责
async function request<T>(method: 'GET' | 'POST', path: string, data?: unknown): Promise<T> {
  const reply = await getHost().request({
    method,
    path,
    ...(data === undefined
      ? {}
      : {
          contentType: 'application/json',
          body: JSON.stringify(data),
        }),
  })
  const value = JSON.parse(new TextDecoder().decode(reply.body)) as T & { error?: string }
  if (reply.status < 200 || reply.status >= 300)
    throw new Error(value.error ?? `插件请求失败（HTTP ${reply.status}）`)
  return value
}

export function getOptions(): Promise<ProbeOptions> {
  return request('GET', 'api/options')
}

export async function listModels(clientKeyId: string): Promise<string[]> {
  const reply = await request<{ models: string[] }>('POST', 'api/models', { clientKeyId })
  return reply.models
}

export function getHealth(): Promise<HealthReport> {
  return request('GET', 'api/health')
}

export function getCache(accountIds: string[], days: number): Promise<CacheReport> {
  return request('POST', 'api/cache', { accountIds, days })
}

export function runProbe(input: ProbeInput): Promise<ProbeReply> {
  return request('POST', 'api/probe', input)
}
