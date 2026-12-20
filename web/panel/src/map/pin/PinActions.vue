<script setup lang="ts">
import { TwButton } from '@tweak/ui';
import { computed, watch } from 'vue';
import type { MapCard } from '@/api';
import { useT } from '@/i18n/texts';
import type { MapControls } from '@/session/map';
import ConfirmDialog from '@/shared/ConfirmDialog.vue';

const props = defineProps<{ control: MapControls; id: number; name: string; card?: MapCard; found: boolean }>();
const confirming = defineModel<boolean>('confirming', { required: true });
const { player, act, pending, result } = props.control;
const t = useT();
const run = computed(() => player.value?.run ?? null);
const tracked = computed(() => player.value?.target === props.id);
const teleport = computed(() => player.value?.teleports && props.card?.teleport);
const missingHeight = computed(() => teleport.value === 'needs_height' && !player.value?.height);
const busy = computed(() => !!pending.value || !player.value);
const waiting = computed(() => pending.value?.pin === props.id ? pending.value.action.type : undefined);
const hint = computed(() => {
    if (result.value?.pin === props.id) return result.value.ok ? t('panel-map-teleport-done') : t('panel-map-refused');
    if (run.value === null && (player.value?.tracks || teleport.value)) return t('panel-map-start');
    if (teleport.value && missingHeight.value) return t('panel-map-no-height');
    return '';
});
function track() {
    const live = player.value;
    if (!live || live.run === null) return;
    act(props.id, tracked.value ? { type: 'stop', run: live.run, route: live.route } : { type: 'track', run: live.run });
}
let confirmedRun: number | null = null;
function ask() {
    confirmedRun = run.value;
    confirming.value = true;
}
function confirm() {
    if (confirming.value && confirmedRun !== null && confirmedRun === run.value && teleport.value && !missingHeight.value)
        act(props.id, { type: 'teleport', run: confirmedRun });
}
watch([run, teleport, missingHeight], () => { confirming.value = false; });
</script>

<template>
    <footer class="shrink-0 border-t border-stroke-1 p-u-3">
        <p v-if="hint" class="type-hint mb-u-2 text-fg-2" role="status">{{ hint }}</p>
        <div class="flex gap-u-2 *:min-h-11 *:min-w-0 *:flex-1">
            <TwButton wrap :disabled="busy" :loading="waiting === 'found'" :variant="found ? 'soft' : 'outline'" :tone="found ? 'accent' : 'neutral'" :pressed="found" :solid="false" :icon="found ? 'icon-[lucide--circle-check]' : 'icon-[lucide--circle]'" :label="t('panel-map-found')" @click="act(id, { type: 'found', on: !found })" />
            <TwButton v-if="player?.tracks" wrap :disabled="busy || run === null" :loading="waiting === 'track' || waiting === 'stop'" :variant="tracked ? 'soft' : 'outline'" :tone="tracked ? 'accent' : 'neutral'" :aria-pressed="tracked" :label="tracked ? t('panel-map-stop') : t('panel-map-track')" @click="track" />
            <TwButton v-if="teleport" wrap :disabled="busy || run === null || missingHeight" :loading="waiting === 'teleport'" tone="accent" :label="t('panel-map-teleport')" @click="ask" />
        </div>
        <ConfirmDialog v-if="confirming" v-model:open="confirming" :title="t('panel-map-teleport-confirm', { name })" :description="''" :confirm="t('panel-map-teleport')" @confirm="confirm" />
    </footer>
</template>
