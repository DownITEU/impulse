<script setup lang="ts">
import { TwButton, TwChipRow, TwDot } from '@tweak/ui';

import { useT } from '@/i18n/texts';
import type { State } from '@/session/state';
import { send } from '@/session/store';
import { useWide } from '@/shared/wide';

defineProps<{ engines: NonNullable<State['engines']>; online: boolean }>();
const t = useT();
const wide = useWide();
</script>

<template>
    <TwChipRow :class="wide ? 'px-u-6! pb-u-4' : 'px-u-4! pt-u-3'">
        <TwButton
            v-for="(tab, at) in engines.tabs"
            :key="tab.engine"
            :tone="at === engines.chosen ? 'accent' : 'neutral'"
            :variant="at === engines.chosen ? 'soft' : 'outline'"
            :aria-pressed="at === engines.chosen"
            :aria-label="[tab.name, tab.badge, tab.live ? t('panel-run-live') : ''].join(' ').trim()"
            :disabled="!online"
            @click="send({ type: 'engine', sheet: engines.sheet, engine: tab.engine })">
            <TwDot v-if="tab.live" tone="accent" />
            {{ tab.name }}
            <span class="type-meta text-fg-3">{{ tab.badge }}</span>
        </TwButton>
    </TwChipRow>
</template>
