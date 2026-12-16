<script setup lang="ts">
import { TwCollapsible, TwIcon } from '@tweak/ui';

import { useT } from '@/i18n/texts';

import type { Shown } from '../model/sections';

defineProps<{ shown: Shown; on: { toggles: number; on: number } }>();
const t = useT();
</script>

<template>
    <TwCollapsible :title="shown.section.name" :count="String(shown.cheats.length).padStart(2, '0')" as="section">
        <template v-if="shown.section.pinned" #leading>
            <TwIcon name="icon-[lucide--pin]" class="shrink-0 text-accent-ink" />
        </template>
        <template v-if="on.toggles" #aside>{{ t('panel-session-on', on) }}</template>
    </TwCollapsible>
</template>
