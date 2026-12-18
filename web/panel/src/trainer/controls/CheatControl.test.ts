import { mount } from '@vue/test-utils';
import { expect, it } from 'vitest';

import type { CheatRow } from '@/api';

import CheatControl from './CheatControl.vue';

const row = (control: CheatRow['control']): CheatRow => ({
    name: 'Weather',
    description: null,
    instructions: null,
    pinned: false,
    pinnable: false,
    keys: [],
    control,
    parent: null,
    depth: 0,
    actions: [],
    label: null,
});

const readout = (reported: number | undefined, options = ['Clear', 'Rain']) =>
    mount(CheatControl, {
        props: {
            row: row({ kind: 'readout', options }),
            value: undefined,
            reported,
            disabled: true,
        },
    });

it('reads the reported option and offers nothing to press', () => {
    const one = readout(1);
    expect(one.text()).toBe('Rain');
    expect(one.find('button, input, [role]').exists()).toBe(false);
});

it('shows a placeholder when nothing or no option is reported, and a number without options', () => {
    expect(readout(undefined).text()).toBe('–');
    expect(readout(5).text()).toBe('–');
    expect(readout(3, []).text()).toBe('3');
});
