<script setup lang="ts">
import { TwButton, TwNumberField } from '@tweak/ui';
import { computed } from 'vue';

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
const emit = defineEmits<{ set: [value: number] }>();
const draft = defineModel<number | null>('draft', { default: null });

const t = useT();
const tag = useLanguage();
const { shown, show } = useDraft(() => props.value);

const field = computed<number | undefined>({
    get: () => draft.value ?? (props.control.once ? undefined : (shown.value ?? 0)),
    set: (next) => {
        if (props.control.once) draft.value = next ?? null;
        else if (next === undefined) return;
        else if (props.control.apply) draft.value = next;
        else {
            show(next);
            emit('set', next);
        }
    },
});

function submit(): void {
    if (draft.value === null) return;
    hapticTap();
    if (!props.control.once) show(draft.value);
    emit('set', draft.value);
    draft.value = null;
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
            :staged="!control.once && draft !== null"
            :snap="!control.once"
            :format-options="control.once ? { maximumFractionDigits: 20 } : undefined"
            :locale="tag"
            :disabled
            class="flex-1" />
        <TwButton
            v-if="control.once || control.apply"
            tone="accent"
            size="lg"
            :label="control.once ? t('panel-control-send') : t('panel-control-apply')"
            :disabled="disabled || draft === null"
            @click="submit" />
    </div>
</template>
