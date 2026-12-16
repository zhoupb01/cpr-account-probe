<script setup lang="ts">
import { ZConfigProvider } from '@codex-proxy/ui'
import { zhHans } from '@codex-proxy/ui/locale'
import { FlaskConical } from '@lucide/vue'
import { watch } from 'vue'
import HealthTable from './components/HealthTable.vue'
import ProbeForm from './components/ProbeForm.vue'
import ProbeResults from './components/ProbeResults.vue'
import { useHealth } from './composables/useHealth'
import { useProbe } from './composables/useProbe'

defineProps<{
  preview: boolean
}>()

const probe = useProbe()
const health = useHealth(probe.accounts)

watch(probe.running, (running) => {
  if (!running)
    void health.refresh()
})
</script>

<template>
  <ZConfigProvider :locale="zhHans">
    <main
      class="flex min-w-0 flex-col gap-4 font-sans text-z-text"
      :style="{ minHeight: preview ? '100dvh' : 'inherit' }"
    >
      <div
        v-if="preview"
        class="flex items-center gap-2 rounded-z bg-z-warning-container px-3 py-2 text-z-sm text-z-warning-on-container"
        role="note"
      >
        <FlaskConical class="size-4 shrink-0" aria-hidden="true" />
        独立模拟预览，不调用真实账号
      </div>

      <HealthTable
        :rows="health.rows.value"
        :loading="health.loading.value"
        :error="health.error.value"
        @refresh="health.refresh"
      />
      <ProbeForm
        v-model:client-key-id="probe.clientKeyId.value"
        v-model:model="probe.model.value"
        v-model:account-ids="probe.accountIds.value"
        v-model:reasoning-effort="probe.reasoningEffort.value"
        v-model:prompt="probe.prompt.value"
        v-model:repeat="probe.repeat.value"
        v-model:concurrency="probe.concurrency.value"
        :keys="probe.keys.value"
        :accounts="probe.accounts.value"
        :models="probe.models.value"
        :loading="probe.loading.value"
        :models-loading="probe.modelsLoading.value"
        :running="probe.running.value"
        :stopping="probe.stopping.value"
        :can-run="probe.canRun.value"
        :error="probe.loadError.value"
        @run="probe.run"
        @stop="probe.stop"
      />
      <ProbeResults :rows="probe.rows.value" :running="probe.running.value" />
    </main>
  </ZConfigProvider>
</template>
