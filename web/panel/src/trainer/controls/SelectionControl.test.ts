import { TwSelect } from '@tweak/ui';
import { mount } from '@vue/test-utils';
import { expect, it } from 'vitest';
import { nextTick } from 'vue';

import type { Control } from '@/api';

import SelectionControl from './SelectionControl.vue';

type List = Extract<Control, { kind: 'selection' }>;
const staged: List = {
    kind: 'selection',
    options: ['Slow', 'Normal', 'Fast'],
    presets: [0.5, 1, 2],
    apply: true,
    add: false,
};

const props = { name: 'Speed', control: staged, value: 1, disabled: false };

it('shows the option of the preset the game holds and none for -1', () => {
    const one = mount(SelectionControl, { props });
    expect(one.get('[role="combobox"]').text()).toContain('Normal');
    expect(
        one
            .findAll('button')
            .find((b) => b.text() === 'Apply')
            ?.attributes('disabled'),
    ).toBeDefined();
    const none = mount(SelectionControl, { props: { ...props, value: -1 } });
    expect(none.get('[role="combobox"]').text()).toContain('Choose');
});

it('sends the staged preset on each press without clearing the stage', async () => {
    const one = mount(SelectionControl, { props: { ...props, draft: 0 } });
    const apply = one.findAll('button').find((button) => button.text() === 'Apply')!;
    await apply.trigger('click');
    await apply.trigger('click');
    await nextTick();
    expect(one.emitted('set')).toEqual([[0.5], [0.5]]);
    expect(one.emitted('update:draft')).toBeUndefined();
});

it('labels the button Add for an add list', () => {
    const one = mount(SelectionControl, {
        props: { ...props, control: { ...staged, add: true }, draft: 0 },
    });
    expect(one.findAll('button').some((button) => button.text() === 'Add')).toBe(true);
});

it('sends an immediate list as its index when it has no presets', async () => {
    const control: List = { ...staged, presets: [], apply: false };
    const one = mount(SelectionControl, { props: { ...props, control, value: 0 } });
    expect(one.findAll('button').some((button) => button.text() === 'Apply')).toBe(false);
    expect(one.get('[role="combobox"]').text()).toContain('Slow');
    one.getComponent(TwSelect).vm.$emit('update:modelValue', 2);
    expect(one.emitted('set')).toEqual([[2]]);
});

it('sends the exact preset on a change and stages action picks without sending', () => {
    const control = { ...staged, apply: false, presets: [1, 0.75, 0.1] };
    const one = mount(SelectionControl, { props: { ...props, control } });
    const menu = one.getComponent(TwSelect);
    menu.vm.$emit('update:modelValue', 2);
    menu.vm.$emit('update:modelValue', 2);
    expect(one.emitted('set')).toEqual([[0.1]]);
    const action = mount(SelectionControl, { props: { ...props, value: -1 } });
    action.getComponent(TwSelect).vm.$emit('update:modelValue', 0);
    expect(action.emitted('set')).toBeUndefined();
    expect(action.emitted('update:draft')).toEqual([[0]]);
});
