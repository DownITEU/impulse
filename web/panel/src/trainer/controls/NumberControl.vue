<script setup lang="ts">
import { TwButton, TwNumberField } from '@tweak/ui';
import { computed, onBeforeUnmount, ref, watch } from 'vue';

import type { Control } from '@/api';
import { useLanguage, useT } from '@/i18n/texts';
import { hapticTap } from '@/shared/haptics';

import { useDraft } from './use-draft';

const props = defineProps<{
    name: string;
    control: Extract<Control, { kind: 'number' }>;
    value: number | undefined;
    disabled: boolean;
}>();
const emit = defineEmits<{ set: [value: number]; staged: [waiting: boolean] }>();

const t = useT();
const tag = useLanguage();
const { shown, show } = useDraft(() => props.value);
// With `apply` the number waits here until Apply sends it; it belongs to the value it was made over.
const waiting = ref<number | null>(null);
watch([() => props.value, () => props.disabled], () => (waiting.value = null));
watch(
    () => waiting.value !== null,
    (staged) => emit('staged', staged),
);
// The draft goes with the control, as when the row moves it at the layout's breakpoint.
onBeforeUnmount(() => emit('staged', false));

const current = computed({
    get: () => waiting.value ?? shown.value ?? 0,
    set: (next: number) => {
        if (props.control.apply) waiting.value = next;
        else {
            show(next);
            emit('set', next);
        }
    },
});

// A one-time write: typed fresh each time, sent at once, the field emptied without waiting for an answer.
const typed = ref<number | undefined>();
// A draft is for a control that takes it: one that goes off drops it.
watch(
    () => props.disabled,
    (off) => {
        if (off) typed.value = undefined;
    },
);
// What the field edits: the typed draft of a once write, else the value.
const field = computed<number | undefined>({
    get: () => (props.control.once ? typed.value : current.value),
    set: (next) => {
        if (props.control.once) typed.value = next;
        else if (next !== undefined) current.value = next;
    },
});
function send(): void {
    if (typed.value === undefined) return;
    hapticTap();
    emit('set', typed.value);
    typed.value = undefined;
}

function apply(): void {
    if (waiting.value === null) return;
    hapticTap();
    show(waiting.value);
    emit('set', waiting.value);
    waiting.value = null;
}
</script>

<template>
    <div class="flex items-center gap-u-2">
        <TwNumberField
            v-model="field"
            :min="control.min ?? undefined"
            :max="control.max ?? undefined"
            :step="control.step"
            :placeholder="control.once ? t('panel-control-value-placeholder') : undefined"
            :aria-label="name"
            :decrement-label="t('panel-control-decrease', { name })"
            :increment-label="t('panel-control-increase', { name })"
            :staged="!control.once && waiting !== null"
            :snap="!control.once"
            :format-options="control.once ? { maximumFractionDigits: 20 } : undefined"
            :locale="tag"
            :disabled
            class="flex-1" />
        <TwButton
            v-if="control.once"
            tone="accent"
            size="lg"
            :label="t('panel-control-send')"
            :disabled="disabled || typed === undefined"
            @click="send" />
        <TwButton
            v-else-if="control.apply"
            tone="accent"
            size="lg"
            :label="t('panel-control-apply')"
            :disabled="disabled || waiting === null"
            @click="apply" />
    </div>
</template>
