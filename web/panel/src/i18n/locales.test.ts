import { readFileSync } from 'node:fs';
import projected from 'virtual:panel-locales';
import { describe, expect, it } from 'vitest';

import { project } from '../../locales.ts';

describe('the panel projection', () => {
    it('restores shared message ids in every shipped language', () => {
        for (const [tag, text] of Object.entries(projected)) {
            const source = readFileSync(`../../locales/${tag}.ftl`, 'utf8');
            expect(text).toBe(project(source));
        }
    });

    it('keeps only panel messages, a select whole', () => {
        const source = [
            '## Page',
            'page-title = Impulse',
            'panel-count = { $count ->',
            '    [one] { $count } game',
            '   *[other] { $count } games',
            '}',
            '# A comment',
            'wand-folder = Folder',
            'panel-brand = Impulse · Remote',
            '',
        ].join('\r\n');
        expect(project(source)).toBe(
            'panel-count = { $count ->\n    [one] { $count } game\n   *[other] { $count } games\n}\npanel-brand = Impulse · Remote\n\n',
        );
    });
});
