// @env browser
import type { PluginHost } from '@/api'
import { applyTheme, createTheme } from '@codex-proxy/ui/theme'

// 本地 vite dev 用的模拟宿主，只用于看页面和交互，不调用真实账号
const encoder = new TextEncoder()

const accounts = [
  {
    id: 'acc-1',
    name: 'openai-plus-01',
    email: 'plus01@example.com',
    provider: 'openai',
    enabled: true,
  },
  {
    id: 'acc-2',
    name: 'openai-pro-02',
    email: null,
    provider: 'openai',
    enabled: true,
  },
  {
    id: 'acc-3',
    name: 'xai-03',
    email: 'xai03@example.com',
    provider: 'xai',
    enabled: true,
  },
  {
    id: 'acc-4',
    name: 'openai-paused',
    email: null,
    provider: 'openai',
    enabled: false,
  },
  {
    id: 'acc-5',
    name: 'openai-pro-05',
    email: 'pro05@example.com',
    provider: 'openai',
    enabled: true,
  },
  {
    id: 'acc-6',
    name: 'openai-new-06',
    email: 'new06@example.com',
    provider: 'openai',
    enabled: true,
  },
]

const minute = 60_000

// acc-6 模拟走了 HTTP 的测试
const markers: Record<string, string> = { 'acc-2': 'missing', 'acc-6': 'hidden' }

function health(accountId: string, status: string, presentAgo: number, missingAgo: number | null, sinceAgo: number | null) {
  const now = Date.now()
  return {
    accountId,
    status,
    missStreak: status === 'missing'
      ? 12
      : 0,
    lastPresentMs: now - presentAgo,
    lastMissingMs: missingAgo === null
      ? null
      : now - missingAgo,
    missingSinceMs: sinceAgo === null
      ? null
      : now - sinceAgo,
    lastModel: 'gpt-6.3-astra',
    lastCheckedMs: now,
  }
}

const lastUsedMs: Record<string, number> = {
  'acc-1': Date.now() - minute,
  'acc-2': Date.now() - minute,
  'acc-4': Date.now() - 25 * 60 * minute,
  'acc-5': Date.now() - minute,
}

// [模型, 请求数, 输入 Token, 命中率]，acc-3 没有记录，acc-6 请求太少
const usage: Record<string, [string, number, number, number][]> = {
  'acc-1': [
    [
      'gpt-6.3-astra',
      3000,
      300_000_000,
      0.97,
    ],
    [
      'codex-auto-review',
      400,
      40_000_000,
      0.91,
    ],
    ['gpt-6.2-sol', 200, 20_000_000, 0.9],
    ['gpt-6-luna', 150, 15_000_000, 0.05],
    ['gpt-6.1-terra', 100, 5_000_000, 0.88],
  ],
  'acc-2': [
    [
      'gpt-6.3-astra',
      1000,
      100_000_000,
      0.98,
    ],
  ],
  'acc-5': [
    [
      'gpt-6.3-astra',
      600,
      30_000_000,
      0.8,
    ],
    ['gpt-6-luna', 200, 9_000_000, 0.6],
  ],
  'acc-6': [
    ['gpt-6.3-astra', 3, 600, 0],
  ],
}

function json(value: unknown, status = 200) {
  return { status, contentType: 'application/json', body: encoder.encode(JSON.stringify(value)).buffer }
}

function delay(ms: number) {
  return new Promise(resolve => window.setTimeout(resolve, ms))
}

const request: PluginHost['request'] = async (input) => {
  await delay(120)
  const body = input.body
    ? JSON.parse(input.body) as Record<string, string>
    : {}
  if (input.method === 'GET' && input.path === 'api/options') {
    return json({
      keys: [
        { id: 'key-main', name: '主力 Key', enabled: true },
        { id: 'key-off', name: '已停用 Key', enabled: false },
        { id: 'key-probe', name: 'Test 专用', enabled: true },
      ],
      accounts,
    })
  }
  if (input.method === 'GET' && input.path === 'api/health') {
    return json({
      accounts: [
        health('acc-1', 'ok', minute, null, null),
        health('acc-2', 'missing', 42 * minute, minute, 47 * minute),
        health('acc-4', 'missing', 26 * 60 * minute, 25 * 60 * minute, 27 * 60 * minute),
        health('acc-5', 'mixed', minute, 5 * minute, 12 * minute),
      ],
      lastUsedMs,
    })
  }
  if (input.method === 'POST' && input.path === 'api/cache') {
    const { accountIds, days } = JSON.parse(input.body!) as { accountIds: string[], days: number }
    return json({
      accounts: Object.fromEntries(accountIds.map(id => [
        id,
        (usage[id] ?? []).map(([model, requests, inputTokens, rate]) => ({
          model,
          requests: requests * days,
          inputTokens: inputTokens * days,
          cachedInputTokens: Math.round(inputTokens * days * rate),
        })),
      ])),
    })
  }
  if (input.method === 'POST' && input.path === 'api/models') {
    return json({
      models: ['gpt-6.2-sol', 'gpt-6.1-sol', 'gpt-6.1-sol-mini'],
    })
  }
  if (input.method === 'POST' && input.path === 'api/probe') {
    const started = Date.now()
    await delay(900 + Math.random() * 900)
    if (body.accountId === 'acc-3') {
      const error = {
        message: 'Our servers are currently overloaded. Please try again later.',
        type: 'service_unavailable_error',
        param: null,
        code: 'server_is_overloaded',
        headers: { 'retry-after': '307', 'retry-after-ms': '307000' },
      }
      return json({
        accountId: body.accountId,
        firstTokenMs: null,
        totalMs: Date.now() - started,
        output: '',
        error: error.message,
        rawResponse: { type: 'error', sequence_number: 3, error },
        marker: null,
      })
    }
    lastUsedMs[body.accountId!] = Date.now()
    const usage = body.accountId === 'acc-1'
      ? {
          input_tokens: 202,
          output_tokens: 769,
          output_tokens_details: { reasoning_tokens: 516 },
          total_tokens: 971,
        }
      : {
          input_tokens: 250,
          output_tokens: 813,
          output_tokens_details: { reasoning_tokens: 486 },
          total_tokens: 1063,
        }
    return json({
      accountId: body.accountId,
      firstTokenMs: 420 + Math.round(Math.random() * 300),
      totalMs: Date.now() - started,
      output: '最坏情况下先摸出所有西瓜味（12 个）\n再摸出同一形状的全部苹果味和桃子味……\n\n答案：**21 个**',
      error: null,
      rawResponse: {
        type: 'response.completed',
        response: { model: body.model, service_tier: 'default', usage },
      },
      marker: markers[body.accountId!] ?? 'present',
    })
  }
  return json({ error: '未找到插件管理接口' }, 404)
}

export function installPreviewHost(): boolean {
  if (!import.meta.env.DEV)
    return false
  const theme = new URLSearchParams(window.location.search).get('theme') === 'dark'
    ? 'dark'
    : 'light'
  applyTheme(document.documentElement, createTheme({ scheme: theme }))
  const host: PluginHost = { version: 2, theme, request }
  Object.defineProperty(window, 'codexProxyPlugin', { configurable: true, value: host })
  return true
}
