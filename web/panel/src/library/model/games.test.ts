import { expect, test } from 'vitest';

import type { Game } from '@/api';

import { arranged } from './games';

const game = (name: string, more: Partial<Game> = {}): Game => ({
    game: 0,
    name,
    favorite: false,
    hidden: false,
    open: false,
    live: false,
    blocked: null,
    art: false,
    ...more,
});
const names = (games: Game[]) => games.map((game) => game.name);

test('a hidden game shows only while it plays or once a search finds it', () => {
    const games = [
        game('Ark'),
        game('Cube', { hidden: true, favorite: true }),
        game('Zeta', { hidden: true, live: true }),
    ];
    const idle = arranged(games, '');
    expect([names(idle.playing), names(idle.favorites), names(idle.all)]).toEqual([
        ['Zeta'],
        [],
        ['Ark'],
    ]);
    const found = arranged(games, 'cu');
    expect([names(found.favorites), names(found.all)]).toEqual([['Cube'], ['Cube']]);
});
