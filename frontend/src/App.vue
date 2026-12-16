<script setup lang="ts">
import { ZCard, ZConfigProvider } from '@codex-proxy/ui'
import { zhHans } from '@codex-proxy/ui/locale'
import { FlaskConical } from '@lucide/vue'
import { computed, watch } from 'vue'
import AccountBoard from './components/AccountBoard.vue'
import ProbeForm from './components/ProbeForm.vue'
import ProbeResults from './components/ProbeResults.vue'
import { useAccounts } from './composables/useAccounts'
import { useProbe } from './composables/useProbe'

defineProps<{
  preview: boolean
}>()

const probe = useProbe()
const accounts = useAccounts(probe.accounts)
const finished = computed(() => probe.rows.value.filter(row => row.reply).length)

watch(probe.running, (running) => {
  if (!running)
    void accounts.refresh()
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

      <div class="flex flex-wrap items-start gap-5">
        <AccountBoard
          v-model:period="accounts.period.value"
          v-model:account-ids="probe.accountIds.value"
          class="flex-[999_1_34rem]"
          :groups="accounts.groups.value"
          :loading="accounts.loading.value"
          :selectable="!probe.running.value"
          :health-error="accounts.healthError.value"
          :cache-error="accounts.cacheError.value"
          @refresh="accounts.refresh"
        />
        <ZCard as="aside" padding="compact" class="min-w-0 flex-[1_1_21rem]" aria-label="测试台">
          <div class="grid gap-4">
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
              :finished="finished"
              :total="probe.rows.value.length"
              :error="probe.loadError.value"
              @run="probe.run"
              @stop="probe.stop"
            />
            <ProbeResults :rows="probe.rows.value" :running="probe.running.value" />
          </div>
        </ZCard>
      </div>
    </main>
  </ZConfigProvider>
</template>
