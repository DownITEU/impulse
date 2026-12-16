<script setup lang="ts">
import { TwBadge, TwButton } from '@tweak/ui';

import type { CheatRow } from '@/api';
import { useT } from '@/i18n/texts';
import { hapticTap } from '@/shared/haptics';

import NumberControl from './NumberControl.vue';
import SelectionControl from './SelectionControl.vue';
import SliderControl from './SliderControl.vue';
import ToggleControl from './ToggleControl.vue';

/** The row sends `set` and `press`. A draft waits for Apply or Send. */
defineProps<{ row: CheatRow; value: number | undefined; disabled: boolean }>();
const emit = defineEmits<{ set: [value: number]; press: [] }>();
const draft = defineModel<number | null>('draft');

const t = useT();

function press(): void {
    hapticTap();
    emit('press');
}
</script>

<template>
    <ToggleControl v-if="row.control.kind === 'toggle'" :name="row.name" :value :disabled @set="emit('set', $event)" />
    <TwButton
        v-else-if="row.control.kind === 'button'"
        variant="outline"
        tone="accent"
        icon="icon-[lucide--zap]"
        :label="t('panel-control-press')"
        :disabled
        @click="press" />
    <NumberControl
        v-else-if="row.control.kind === 'number'"
        :name="row.name"
        :control="row.control"
        :value
        :disabled
        @set="emit('set', $event)"
        v-model:draft="draft" />
    <SliderControl
        v-else-if="row.control.kind === 'slider'"
        :name="row.name"
        :control="row.control"
        :value
        :disabled
        @set="emit('set', $event)" />
    <SelectionControl
        v-else-if="row.control.kind === 'selection'"
        :name="row.name"
        :options="row.control.options"
        :value
        :disabled
        @set="emit('set', $event)" />
    <!-- No run can set it: listed so the user sees what the trainer holds. -->
    <TwBadge v-else :label="t('panel-cheat-unsupported')" />
</template>
