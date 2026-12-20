<script setup lang="ts">
import { TwButton, TwInput } from '@tweak/ui';
import { computed } from 'vue';

import type { Control } from '@/api';
import { useT } from '@/i18n/texts';
import { hapticTap } from '@/shared/haptics';

/** A text, or hex bytes, typed and then sent; the app checks its size exactly. A sent draft stays: a refused one can be fixed. */
const props = defineProps<{ name: string; control: Extract<Control, { kind: 'text' }>; disabled: boolean }>();
const emit = defineEmits<{ write: [text: string] }>();
const draft = defineModel<string | null>('draft', { default: null });

const t = useT();
const field = computed({ get: () => draft.value ?? '', set: (next: string | number) => (draft.value = String(next) || null) });

function submit(): void {
    if (draft.value === null || props.disabled) return;
    hapticTap();
    emit('write', draft.value);
}
</script>

<template>
    <div class="flex items-center gap-u-2">
        <TwInput
            v-model="field"
            :placeholder="control.bytes ? t('panel-control-bytes-placeholder') : t('panel-control-text-placeholder')"
            :maxlength="control.bytes ? undefined : (control.size ?? undefined)"
            :aria-label="name"
            :disabled
            size="lg"
            class="flex-1"
            @submit="submit" />
        <TwButton tone="accent" size="lg" :label="t('panel-control-send')" :disabled="disabled || draft === null" @click="submit" />
    </div>
</template>
