<script setup lang="ts">
import { TwIcon, TwListRow } from '@tweak/ui';
import type { MapScene } from '@/api';
import { useT } from '@/i18n/texts';
import WindowList from '@/shared/WindowList.vue';
import { useLegible } from '../renderer/legible';
import type { Listing } from './listing';

const props = defineProps<{ scene: MapScene; list: Listing; ids: number[]; selected?: number }>();
defineEmits<{ choose: [id: number] }>();
const t = useT();
const legible = useLegible();
const pin = (id: number) => props.scene.pins[id]!;
const canFocus = () => true;
</script>

<template>
    <WindowList v-slot="{ item }" :items="ids" :estimate="64" :can-focus="canFocus" recycle>
        <TwListRow as="button" :title="pin(item).name" :selected="item === selected" class="h-16" @click="$emit('choose', item)">
            <template #description>
                <p class="type-hint truncate text-fg-3">{{ list.groupOf(pin(item))?.name ?? (pin(item).mine ? t('panel-map-mine') : t('panel-map-pack-pins')) }}</p>
            </template>
            <template #leading>
                <TwIcon :name="list.found.value.has(item) ? 'icon-[lucide--circle-check]' : 'icon-[lucide--map-pin]'" class="size-5" :style="{color:legible(pin(item).color)}" />
            </template>
        </TwListRow>
    </WindowList>
</template>
