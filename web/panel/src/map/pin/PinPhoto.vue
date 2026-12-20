<script setup lang="ts">
import { TwButton, TwSpinner } from '@tweak/ui';
import { onBeforeUnmount, ref } from 'vue';
import { useT } from '@/i18n/texts';
import type { MapResources } from '@/session/map';

const props = defineProps<{ pin: number; item: number; resources: MapResources }>();
const t = useT();
const url = ref<string>();
const failed = ref(false);
const request = new AbortController();
function release() {
    if (url.value) URL.revokeObjectURL(url.value);
    url.value = undefined;
}
function fail() {
    release();
    failed.value = true;
}
async function load() {
    failed.value = false;
    try {
        const blob = await props.resources.picture(props.pin, props.item, request.signal);
        if (!request.signal.aborted) url.value = URL.createObjectURL(blob);
    } catch {
        if (!request.signal.aborted) fail();
    }
}
void load();
onBeforeUnmount(() => {
    request.abort();
    release();
});
</script>

<template>
    <div v-if="failed" class="flex flex-col items-center gap-u-2">
        <span class="type-hint text-fg-2">{{ t('panel-map-photo-failed') }}</span>
        <TwButton tone="accent" :label="t('panel-map-retry')" @click="load" />
    </div>
    <TwSpinner v-else-if="!url" />
    <img v-else :src="url" :alt="t('panel-map-photo')" class="size-full object-contain" @error="fail" />
</template>
