<script setup lang="ts">
import { TwButton } from '@tweak/ui';
import { computed, ref, watch } from 'vue';

import type { Game } from '@/api';
import { useT } from '@/i18n/texts';
import { isRunning, type Run } from '@/session/state';
import { send } from '@/session/store';
import ConfirmDialog from '@/shared/ConfirmDialog.vue';
import { hapticTap } from '@/shared/haptics';

const props = defineProps<{ game: Game; run: Run | null; online: boolean; square?: boolean; size?: 'lg' }>();
const t = useT();
const current = computed(() => props.run?.game === props.game.game ? props.run : null);
const stoppable = computed(() => isRunning(current.value, props.game));
const cancel = computed(() => current.value?.state === 'starting');
const confirming = ref(false);
let asked: number | undefined;
watch([current, () => props.online], () => { confirming.value = false; });

function act(): void {
    const run = current.value;
    if (!run || !props.online) return;
    hapticTap();
    if (stoppable.value && run.run !== null) send({ type: 'stop', run: run.run });
    else if (run.conflict) {
        asked = run.sheet;
        confirming.value = true;
    } else send({ type: 'start', sheet: run.sheet, acknowledged: false });
}

function confirm(): void {
    if (confirming.value && asked !== undefined && asked === current.value?.sheet && props.online)
        send({ type: 'start', sheet: asked, acknowledged: true });
}
</script>

<template>
    <TwButton
        v-if="current?.state === 'stopping'"
        variant="outline"
        :size :square loading
        :label="square ? undefined : t('panel-run-stopping')"
        :aria-label="t('panel-run-stopping')" />
    <TwButton
        v-else-if="stoppable"
        variant="outline"
        tone="danger"
        :size :square
        icon="icon-[lucide--square]"
        solid
        :label="square ? undefined : cancel ? t('panel-cancel') : t('panel-run-stop')"
        :aria-label="cancel ? t('panel-cancel') : t('panel-game-stop')"
        :disabled="!online"
        @click="act" />
    <TwButton
        v-else
        :variant="square ? 'outline' : 'solid'"
        :tone="square ? 'neutral' : 'accent'"
        :size :square
        icon="icon-[lucide--play]"
        solid
        :label="square ? undefined : game.live ? t('panel-run-attach') : t('panel-run-start')"
        :aria-label="game.live ? t('panel-run-attach') : t('panel-game-start')"
        :disabled="!online || !current || game.blocked !== null"
        @click="act" />
    <ConfirmDialog v-if="confirming && current?.conflict" v-model:open="confirming" :title="current.conflict.title"
        :description="current.conflict.body" :confirm="current.conflict.confirm" @confirm="confirm" />
</template>
