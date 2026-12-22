<script setup lang="ts">
import { TwEmpty, TwEyebrow, TwInput } from '@tweak/ui';
import { computed, ref } from 'vue';

import type { Game } from '@/api';
import { useT } from '@/i18n/texts';
import type { Run } from '@/session/state';
import { send } from '@/session/store';
import WindowList from '@/shared/WindowList.vue';

import { arranged } from '../model/games';
import GameRow from './GameRow.vue';

/** The library's search and groups: the game playing, the favorites, then all; `opened` after one is opened.
 *  `compact`: a sidebar's rows. */
const props = defineProps<{ games: Game[]; run: Run | null; online: boolean; compact?: boolean }>();
const emit = defineEmits<{ opened: [] }>();

const t = useT();
const query = ref('');
const trimmed = computed(() => query.value.trim());
type Item = { key: string; game: Game } | { key: string; title: string };
const items = computed(() => {
    const { playing, favorites, all } = arranged(props.games, trimmed.value);
    const rows: Item[] = [];
    function group(id: string, title: string, games: Game[]) {
        if (!games.length) return;
        rows.push({ key: id, title });
        for (const game of games) rows.push({ key: `${id}:${game.game}`, game });
    }
    group('playing', t('panel-library-playing'), playing);
    group('favorites', t('panel-library-favorites'), favorites);
    group('all', t('panel-library-all'), all);
    return rows;
});
const canFocus = (item: Item) => props.online && 'game' in item;

function open(game: Game): void {
    send({ type: 'open', game: game.game });
    emit('opened');
}
</script>

<template>
    <div class="px-u-4">
        <TwInput
            v-model="query"
            type="search"
            :placeholder="t('panel-library-search')"
            clear
            size="lg"
            :aria-label="t('panel-library-search')">
            <template #leading><span class="font-bold text-accent-ink" aria-hidden="true">/</span></template>
        </TwInput>
    </div>
    <TwEmpty v-if="items.length === 0 && !trimmed" :title="t('panel-library-empty')" />
    <TwEmpty v-else-if="items.length === 0" :title="t('panel-library-no-match', { query: trimmed })" />
    <WindowList v-else v-slot="{ item }" :items :estimate="compact ? 44 : 66" :can-focus="canFocus" recycle>
        <TwEyebrow v-if="'title' in item" class="block px-u-4 pt-u-4 pb-u-1.5">{{ item.title }}</TwEyebrow>
        <GameRow
            v-else
            :game="item.game"
            :run
            :query="trimmed"
            :online
            :compact
            :class="!compact && 'border-t border-stroke-1'"
            @open="open(item.game)" />
    </WindowList>
</template>
