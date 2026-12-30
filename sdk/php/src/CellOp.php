<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * The line of a `cell` op, which the methods `cell` and `styleCell` send.
 *
 * @internal
 */
final class CellOp
{
    /** The keys of the op that the method sets from its own arguments, so a cell array must not have them. */
    private const ARGUMENTS = ['op', 'sheet', 'at'];

    /**
     * The line that writes `$value` to the cell `$at` of `$sheet`: the members
     * of the cell in their order, then `$replaceFormat` unless it is null, in
     * place of the one a cell array has.
     *
     * @throws \InvalidArgumentException for a cell array with a key the method sets, and as {@see OpLine::head()}
     *                                   and {@see CellJson::members()} do
     */
    public static function cell(string $sheet, string $at, mixed $value, ?string $style, ?bool $replaceFormat): string
    {
        $head = OpLine::head('cell', ['sheet' => $sheet, 'at' => $at]);
        $members = CellJson::members($value, $style);
        foreach (self::ARGUMENTS as $key) {
            isset($members[$key]) && throw OpJson::refused('/value', "has the key {$key}, which the method sets from its own argument: leave it out of the cell");
        }
        if ($replaceFormat !== null) {
            unset($members['replaceFormat']);
            $members += OpJson::members(['replaceFormat' => $replaceFormat], '');
        }

        return $head.','.implode(',', $members).'}';
    }

    /**
     * The line that writes the style named `$style` to the cell `$at` of
     * `$sheet`. It has no value, so the cell keeps its own.
     *
     * @throws \InvalidArgumentException as {@see OpLine::text()} does
     */
    public static function style(string $sheet, string $at, string $style, ?bool $replaceFormat): string
    {
        return OpLine::text('cell', ['sheet' => $sheet, 'at' => $at, 'style' => $style], ['replaceFormat' => $replaceFormat]);
    }
}
