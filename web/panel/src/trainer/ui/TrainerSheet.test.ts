import { mount } from '@vue/test-utils';
import { expect, it, vi } from 'vitest';
import { nextTick } from 'vue';

import type { CheatRow, Line } from '@/api';
import type { Trainer, Values } from '@/session/state';
import { send } from '@/session/store';

import TrainerSheet from './TrainerSheet.vue';

vi.mock('@/session/store', async (original) => ({
    ...(await original<typeof import('@/session/store')>()),
    send: vi.fn(),
}));

it('retains an offscreen draft only for the same sheet and original value', async () => {
    const host = document.createElement('main');
    host.style.overflowY = 'auto';
    Object.defineProperty(host, 'clientHeight', { value: 400 });
    document.body.append(host);
    const cheats = Array.from(
        { length: 200 },
        (_, i): CheatRow => ({
            name: `Field ${i}`,
            description: null,
            instructions: null,
            keys: [],
            label: null,
            actions: [],
            parent: null,
            depth: 0,
            pinned: false,
            pinnable: true,
            control:
                i === 3
                    ? { kind: 'number', apply: true, once: false, min: 0, max: 100, step: 1 }
                    : { kind: 'toggle' },
        }),
    );
    const lines = cheats.map((_, cheat): Line => ({ line: 'row', cheat, level: 0 }));
    const trainer: Trainer = {
        type: 'trainer',
        game: 1,
        sheet: 42,
        trainer: {
            state: 'ready',
            cheats,
            collections: [],
            sections: [{ name: 'Group', key: 'group', pinned: false, lines }],
        },
    };
    const values: Values = {
        type: 'values',
        sheet: 42,
        values: cheats.map(() => 0),
        waits: [],
        sent: [],
        refused: [],
    };
    const view = mount(TrainerSheet, {
        attachTo: host,
        props: { trainer, values, live: true, online: true },
    });
    const jump = async (index: number) => {
        host.scrollTop = index * 64;
        host.dispatchEvent(new Event('scroll'));
        await nextTick();
    };
    const input = '[data-row="4"] input:not([type="hidden"])';
    const stage = async () => {
        await view.get(input).trigger('keydown', { key: 'ArrowUp' });
        (view.get(input).element as HTMLInputElement).blur();
        await jump(100);
        expect(view.find(input).exists()).toBe(false);
    };
    await nextTick();
    await stage();
    await view.setProps({ values: { ...values, values: [0, 0, 1, 0] } });
    await jump(0);
    expect((view.get(input).element as HTMLInputElement).value).toBe('1');
    await jump(100);
    await view.setProps({ values: { ...values, values: [0, 0, 1, 7] } });
    await jump(0);
    expect((view.get(input).element as HTMLInputElement).value).toBe('7');
    await stage();
    await view.setProps({ trainer: { ...trainer, sheet: 43 }, values: { ...values, sheet: 43 } });
    await jump(0);
    expect((view.get(input).element as HTMLInputElement).value).toBe('0');
    expect(send).not.toHaveBeenCalled();
    await view.get(input).trigger('keydown', { key: 'ArrowUp' });
    await view
        .findAll('button')
        .find((button) => button.text() === 'Apply')!
        .trigger('click');
    expect(send).toHaveBeenCalledExactlyOnceWith({ type: 'set', sheet: 43, cheat: 3, value: 1 });
    cheats[3]!.control = { kind: 'number', once: true, apply: false, min: 0, max: 100, step: 1 };
    await view.setProps({ trainer: { ...trainer, sheet: 44 }, values: { ...values, sheet: 44 } });
    await view.get(input).setValue('30');
    await view.get(input).trigger('change');
    await view.get(input).trigger('blur');
    expect((view.get(input).element as HTMLInputElement).value).toBe('30');
    await jump(100);
    await view.setProps({ live: false });
    await view.setProps({ live: true });
    await jump(0);
    expect((view.get(input).element as HTMLInputElement).value).toBe('');
    view.unmount();
    host.remove();
});
