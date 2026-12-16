<script setup lang="ts">
import type { ProbeReply } from '@/api'
import { ZButton, ZTag } from '@codex-proxy/ui'
import { Check, ChevronDown, Copy } from '@lucide/vue'
import { computed, onBeforeUnmount, ref } from 'vue'
import { extractProbeMeta } from '@/composables/useProbe'

const props = defineProps<{
  reply: ProbeReply
}>()

const rawExpanded = ref(false)
const copied = ref(false)
let copiedTimer: number | undefined

const meta = computed(() => extractProbeMeta(props.reply.rawResponse))
const hasMeta = computed(() => Object.values(meta.value).some(value => value !== null))

onBeforeUnmount(() => window.clearTimeout(copiedTimer))

function count(value: number | null) {
  return value?.toLocaleString('en-US')
}

function formatRaw(raw: Record<string, unknown>) {
  return JSON.stringify(raw, null, 2)
}

async function copyRaw(raw: Record<string, unknown>) {
  await navigator.clipboard.writeText(formatRaw(raw))
  copied.value = true
  window.clearTimeout(copiedTimer)
  copiedTimer = window.setTimeout(() => {
    copied.value = false
  }, 1500)
}
</script>

<template>
  <div class="grid min-w-0 gap-3 text-z-sm">
    <div v-if="hasMeta" class="flex flex-wrap items-center gap-1.5">
      <ZTag v-if="meta.inputTokens !== null" size="small">
        输入 {{ count(meta.inputTokens) }}
      </ZTag>
      <ZTag v-if="meta.outputTokens !== null" size="small">
        输出 {{ count(meta.outputTokens) }}
      </ZTag>
      <ZTag v-if="meta.reasoningTokens !== null" size="small">
        思考 {{ count(meta.reasoningTokens) }}
      </ZTag>
      <ZTag v-if="meta.serviceTier" size="small">
        档位 {{ meta.serviceTier }}
      </ZTag>
      <ZTag v-if="meta.errorCode" type="danger" size="small">
        错误码 {{ meta.errorCode }}
      </ZTag>
      <ZTag v-if="meta.retryAfter" type="warning" size="small">
        retry-after {{ meta.retryAfter }}s
      </ZTag>
    </div>
    <p v-if="reply.marker === 'hidden'" class="m-0 text-z-text-secondary">
      这次请求走了 HTTP，宿主不把响应头交给插件，所以看不到标记。用同一道题再测一次，可能会走 WebSocket，就能看到；只走 HTTP 的账号要等真实请求
    </p>
    <p v-if="reply.error" class="m-0 whitespace-pre-wrap text-z-error-text">
      {{ reply.error }}
    </p>
    <pre
      v-if="reply.output"
      class="m-0 font-sans whitespace-pre-wrap break-words text-z-text"
    >{{ reply.output }}</pre>
    <div
      v-if="reply.rawResponse"
      class="overflow-hidden rounded-z border border-z-border-secondary bg-z-fill-quaternary"
    >
      <div class="flex items-center justify-between gap-2 px-3 py-1.5">
        <button
          type="button"
          class="flex cursor-pointer items-center gap-1.5 border-0 bg-transparent p-0 text-z-xs font-emphasis text-z-text-secondary hover:text-z-text"
          :aria-expanded="rawExpanded"
          @click="rawExpanded = !rawExpanded"
        >
          <ChevronDown
            class="size-3.5 transition-transform"
            :class="rawExpanded ? '' : '-rotate-90'"
            aria-hidden="true"
          />
          原始响应 JSON
        </button>
        <ZButton
          variant="link"
          size="small"
          @click="copyRaw(reply.rawResponse)"
        >
          <span class="inline-flex items-center gap-1">
            <Check v-if="copied" class="size-3.5" aria-hidden="true" />
            <Copy v-else class="size-3.5" aria-hidden="true" />
            {{ copied ? '已复制' : '复制' }}
          </span>
        </ZButton>
      </div>
      <pre
        v-if="rawExpanded"
        class="m-0 max-h-96 overflow-auto border-t border-z-border-secondary p-3 font-mono text-z-xs leading-5 whitespace-pre text-z-text"
      >{{ formatRaw(reply.rawResponse) }}</pre>
    </div>
  </div>
</template>
