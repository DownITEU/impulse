/** A checkbox uses aria-checked: the kit fills a pressed button's glyph, including the check. */
export function checkbox(checked: boolean | 'mixed') {
    return {
        role: 'checkbox',
        'aria-checked': checked,
        tone: checked ? 'accent' : 'neutral',
        icon:
            checked === 'mixed'
                ? 'icon-[lucide--square-minus]'
                : checked
                  ? 'icon-[lucide--square-check]'
                  : 'icon-[lucide--square]',
    } as const;
}
