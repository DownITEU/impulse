<script setup lang="ts">
import { TwButton, TwEyebrow, TwSwitch } from '@tweak/ui';
import { useT } from '@/i18n/texts';
import type { Listing } from './listing';

const props = defineProps<{ list: Listing }>();
const { current, scene, send, labels, regions, clusters } = props.list;
const t = useT();
</script>

<template>
    <div class="flex flex-col gap-u-2">
        <template v-if="scene.sets.length > 1">
            <TwEyebrow>{{ t('panel-map-style') }}</TwEyebrow>
            <TwButton v-for="(layer, i) in scene.sets" :key="i" :tone="i === current.set ? 'accent' : 'neutral'" :variant="i === current.set ? 'soft' : 'outline'"
                :label="layer.name || String(i + 1)" :aria-pressed="i === current.set" class="min-h-11" wrap @click="send({ type: 'style', set: i })" />
        </template>
        <TwSwitch v-if="scene.labels.length" class="min-h-11" :label="t('panel-map-labels')" v-model="labels" />
        <TwSwitch v-if="scene.regions.length" class="min-h-11" :label="t('panel-map-regions')" v-model="regions" />
        <TwSwitch class="min-h-11" :label="t('panel-map-clusters')" v-model="clusters" />
    </div>
</template>
